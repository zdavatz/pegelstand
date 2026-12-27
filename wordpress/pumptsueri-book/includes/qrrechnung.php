<?php
/*
 * Swiss-QR-Rechnung: Datensatz nach SIX «Implementation Guidelines QR-Rechnung»
 * Version 2.3 (Adresstyp S), Referenzen QRR/SCOR, und ein schlankes A4-PDF mit
 * Rechnung oben und Zahlteil samt Empfangsschein unten (ohne Fremdbibliothek).
 *
 * Copyright (C) 2026 Zeno Davatz
 * Lizenz: GPL-3.0-or-later
 */

if ( ! defined( 'ABSPATH' ) && ! defined( 'PTBOOK_QR_TEST' ) ) {
	exit;
}

final class PTBook_QR_Rechnung {

	/* ---------- Prüfungen und Referenzen ---------- */

	public static function iban_normalisieren( string $iban ): string {
		return strtoupper( preg_replace( '/\s+/', '', $iban ) );
	}

	public static function iban_gueltig( string $iban ): bool {
		$iban = self::iban_normalisieren( $iban );
		if ( ! preg_match( '/^(CH|LI)\d{7}[0-9A-Z]{12}$/', $iban ) ) {
			return false;
		}
		return 1 === self::mod97( substr( $iban, 4 ) . substr( $iban, 0, 4 ) );
	}

	/** QR-IBAN: Institutsidentifikation 30000–31999. */
	public static function ist_qr_iban( string $iban ): bool {
		$iid = (int) substr( self::iban_normalisieren( $iban ), 4, 5 );
		return $iid >= 30000 && $iid <= 31999;
	}

	private static function mod97( string $s ): int {
		$ziffern = '';
		foreach ( str_split( $s ) as $c ) {
			$ziffern .= ctype_alpha( $c ) ? (string) ( ord( $c ) - 55 ) : $c;
		}
		$rest = 0;
		foreach ( str_split( $ziffern, 7 ) as $teil ) {
			$rest = (int) ( $rest . $teil ) % 97;
		}
		return $rest;
	}

	/** Strukturierte Gläubigerreferenz ISO 11649 (RF…), für normale IBAN. */
	public static function rf_referenz( string $grundlage ): string {
		$grundlage = strtoupper( preg_replace( '/[^0-9A-Za-z]/', '', $grundlage ) );
		$pruef     = 98 - self::mod97( $grundlage . 'RF00' );
		return 'RF' . str_pad( (string) $pruef, 2, '0', STR_PAD_LEFT ) . $grundlage;
	}

	/** QR-Referenz (27 Ziffern, Modulo 10 rekursiv), nur mit QR-IBAN. */
	public static function qr_referenz( string $ziffern ): string {
		$ziffern = str_pad( preg_replace( '/\D/', '', $ziffern ), 26, '0', STR_PAD_LEFT );
		$tabelle = array( 0, 9, 4, 6, 8, 2, 7, 1, 3, 5 );
		$uebertrag = 0;
		foreach ( str_split( $ziffern ) as $z ) {
			$uebertrag = $tabelle[ ( $uebertrag + (int) $z ) % 10 ];
		}
		return $ziffern . ( ( 10 - $uebertrag ) % 10 );
	}

	/* ---------- Datensatz ---------- */

	/**
	 * @param array $r Schlüssel: iban, glaeubiger[name,strasse,nr,plz,ort,land],
	 *                 betrag (float), waehrung, schuldner[...] (optional),
	 *                 referenz_grundlage (Buchungsnummer), mitteilung.
	 * @return array{text:string, referenztyp:string, referenz:string}
	 */
	public static function datensatz( array $r ): array {
		$iban = self::iban_normalisieren( $r['iban'] );
		if ( self::ist_qr_iban( $iban ) ) {
			$typ = 'QRR';
			$ref = self::qr_referenz( $r['referenz_grundlage'] );
		} else {
			$typ = 'SCOR';
			$ref = self::rf_referenz( $r['referenz_grundlage'] );
		}
		$adresse = static function ( ?array $a ): array {
			if ( empty( $a ) || empty( $a['name'] ) ) {
				return array_fill( 0, 7, '' );
			}
			return array(
				'S',
				self::kuerzen( $a['name'], 70 ),
				self::kuerzen( $a['strasse'] ?? '', 70 ),
				self::kuerzen( $a['nr'] ?? '', 16 ),
				self::kuerzen( $a['plz'] ?? '', 16 ),
				self::kuerzen( $a['ort'] ?? '', 35 ),
				strtoupper( $a['land'] ?? 'CH' ),
			);
		};
		$zeilen = array_merge(
			array( 'SPC', '0200', '1', $iban ),
			$adresse( $r['glaeubiger'] ),
			array_fill( 0, 7, '' ), // endgültiger Zahlungsempfänger: leer
			array( number_format( (float) $r['betrag'], 2, '.', '' ), $r['waehrung'] ?? 'CHF' ),
			$adresse( $r['schuldner'] ?? null ),
			array( $typ, $ref, self::kuerzen( $r['mitteilung'] ?? '', 140 ), 'EPD' )
		);
		$zeilen = array_map( array( self::class, 'zeichensatz' ), $zeilen );
		return array(
			'text'        => implode( "\r\n", $zeilen ),
			'referenztyp' => $typ,
			'referenz'    => $ref,
		);
	}

	private static function kuerzen( string $s, int $max ): string {
		$s = trim( preg_replace( '/\s+/u', ' ', $s ) );
		return function_exists( 'mb_substr' ) ? mb_substr( $s, 0, $max ) : substr( $s, 0, $max );
	}

	/** Nur der von SIX erlaubte Zeichensatz (Latin-1-Teilmenge plus wenige). */
	private static function zeichensatz( string $s ): string {
		$s = strtr( $s, array( '–' => '-', '—' => '-', '’' => "'", '‘' => "'", '“' => '"', '”' => '"', '«' => '"', '»' => '"' ) );
		return (string) preg_replace( '/[^\x20-\x7E\x{A0}-\x{FF}\x{152}\x{153}\x{160}\x{161}\x{178}\x{17D}\x{17E}\x{20AC}]/u', ' ', $s );
	}

	/** Referenz in Blöcken zur Anzeige. */
	public static function referenz_anzeige( string $typ, string $ref ): string {
		if ( 'QRR' === $typ ) {
			return substr( $ref, 0, 2 ) . ' ' . trim( chunk_split( substr( $ref, 2 ), 5, ' ' ) );
		}
		return trim( chunk_split( $ref, 4, ' ' ) );
	}

	public static function iban_anzeige( string $iban ): string {
		return trim( chunk_split( self::iban_normalisieren( $iban ), 4, ' ' ) );
	}

	/* ---------- PDF ---------- */

	/**
	 * Setzt das PDF.
	 *
	 * @param array $r     wie datensatz(), dazu: rechnung_nr, datum, zahlbar_bis,
	 *                     posten [[text, betrag]], zusatz [Zeilen].
	 */
	public static function pdf( array $r ): string {
		$daten = self::datensatz( $r );
		$qr    = PTBook_QR::erzeugen( $daten['text'] );
		$p     = new PTBook_PDF_Seite();

		$g = $r['glaeubiger'];
		$s = $r['schuldner'] ?? null;

		// Kopf: Absender links, Empfänger rechts.
		$y = 20;
		$p->text( 20, $y, 11, true, $g['name'] );
		$p->text( 20, $y + 5, 9, false, trim( $g['strasse'] . ' ' . $g['nr'] ) );
		$p->text( 20, $y + 9.5, 9, false, trim( $g['plz'] . ' ' . $g['ort'] ) );
		if ( $s ) {
			$p->text( 120, $y + 25, 10, false, $s['name'] );
			$p->text( 120, $y + 30, 10, false, trim( ( $s['strasse'] ?? '' ) . ' ' . ( $s['nr'] ?? '' ) ) );
			$p->text( 120, $y + 35, 10, false, trim( ( $s['plz'] ?? '' ) . ' ' . ( $s['ort'] ?? '' ) ) );
			if ( ! empty( $s['land'] ) && 'CH' !== strtoupper( $s['land'] ) ) {
				$p->text( 120, $y + 40, 10, false, strtoupper( $s['land'] ) );
			}
		}
		$y = 72;
		$p->text( 20, $y, 16, true, 'Rechnung ' . $r['rechnung_nr'] );
		$p->text( 20, $y + 7, 9, false, 'Datum: ' . $r['datum'] . '     Zahlbar bis: ' . $r['zahlbar_bis'] );
		$y += 18;
		foreach ( $r['posten'] as $posten ) {
			$p->text( 20, $y, 10, false, $posten[0] );
			$p->text_rechts( 190, $y, 10, false, number_format( (float) $posten[1], 2, '.', "'" ) );
			$y += 5.5;
		}
		$p->linie( 20, $y - 3, 190, $y - 3, 0.3 );
		$p->text( 20, $y + 2, 10, true, 'Total ' . ( $r['waehrung'] ?? 'CHF' ) );
		$p->text_rechts( 190, $y + 2, 10, true, number_format( (float) $r['betrag'], 2, '.', "'" ) );
		$y += 12;
		foreach ( $r['zusatz'] ?? array() as $zeile ) {
			if ( $y > 180 ) {
				break; // Platz über dem Zahlteil
			}
			$fett = 0 === strpos( $zeile, '**' );
			$p->text( 20, $y, 9, $fett, $fett ? substr( $zeile, 2 ) : $zeile );
			$y += 4.5;
		}

		self::zahlteil( $p, $r, $daten, $qr );
		return $p->ausgeben();
	}

	private static function zahlteil( PTBook_PDF_Seite $p, array $r, array $daten, PTBook_QR $qr ): void {
		$o = 297 - 105; // Oberkante des Zahlteils in mm von oben
		$p->linie( 0, $o, 210, $o, 0.2, true );
		$p->linie( 62, $o, 62, 297, 0.2, true );
		$p->text( 105, $o - 1.5, 7, false, 'Vor der Einzahlung abzutrennen', 'mitte' );

		$g       = $r['glaeubiger'];
		$s       = $r['schuldner'] ?? null;
		$konto   = array(
			self::iban_anzeige( $r['iban'] ),
			$g['name'],
			trim( $g['strasse'] . ' ' . $g['nr'] ),
			trim( $g['plz'] . ' ' . $g['ort'] ),
		);
		$ref     = self::referenz_anzeige( $daten['referenztyp'], $daten['referenz'] );
		$schuldner = $s ? array( $s['name'], trim( ( $s['strasse'] ?? '' ) . ' ' . ( $s['nr'] ?? '' ) ), trim( ( $s['plz'] ?? '' ) . ' ' . ( $s['ort'] ?? '' ) ) ) : array();
		$betrag  = number_format( (float) $r['betrag'], 2, '.', ' ' );
		$waehrung = $r['waehrung'] ?? 'CHF';

		// Empfangsschein (links, 62 mm).
		$x = 5;
		$y = $o + 5 + 4;
		$p->text( $x, $y, 11, true, 'Empfangsschein' );
		$y += 7;
		$y = self::block( $p, $x, $y, 6, 8, 'Konto / Zahlbar an', $konto );
		$y = self::block( $p, $x, $y, 6, 8, 'Referenz', array( $ref ) );
		$y = self::block( $p, $x, $y, 6, 8, 'Zahlbar durch', $schuldner );
		$p->text( $x, $o + 68, 6, true, 'Währung' );
		$p->text( $x + 13, $o + 68, 6, true, 'Betrag' );
		$p->text( $x, $o + 72, 8, false, $waehrung );
		$p->text( $x + 13, $o + 72, 8, false, $betrag );
		$p->text_rechts( 57, $o + 82, 6, true, 'Annahmestelle' );

		// Zahlteil (rechts).
		$x = 67;
		$p->text( $x, $o + 9, 11, true, 'Zahlteil' );
		$p->qr( $x, $o + 17, 46, $qr );
		$p->text( $x, $o + 68, 8, true, 'Währung' );
		$p->text( $x + 13, $o + 68, 8, true, 'Betrag' );
		$p->text( $x, $o + 73, 10, false, $waehrung );
		$p->text( $x + 13, $o + 73, 10, false, $betrag );

		$x = 118;
		$y = $o + 9;
		$y = self::block( $p, $x, $y, 8, 10, 'Konto / Zahlbar an', $konto );
		$y = self::block( $p, $x, $y, 8, 10, 'Referenz', array( $ref ) );
		if ( ! empty( $r['mitteilung'] ) ) {
			$y = self::block( $p, $x, $y, 8, 10, 'Zusätzliche Informationen', self::umbrechen( $r['mitteilung'], 42 ) );
		}
		self::block( $p, $x, $y, 8, 10, 'Zahlbar durch', $schuldner );
	}

	private static function block( PTBook_PDF_Seite $p, float $x, float $y, int $kopf, int $wert, string $titel, array $zeilen ): float {
		if ( empty( array_filter( $zeilen ) ) ) {
			return $y;
		}
		$p->text( $x, $y, $kopf, true, $titel );
		$y += $kopf * 0.3528 + 1;
		foreach ( $zeilen as $z ) {
			if ( '' === $z ) {
				continue;
			}
			$y += $wert * 0.3528 * 1.1;
			$p->text( $x, $y, $wert, false, $z );
		}
		return $y + $wert * 0.3528 + 1.5;
	}

	private static function umbrechen( string $s, int $breite ): array {
		return explode( "\n", wordwrap( $s, $breite, "\n", true ) );
	}
}

/**
 * Eine A4-Seite als PDF mit Helvetica (WinAnsi, nicht eingebettet), Linien und
 * QR-Code als Vektor. Koordinaten in mm von oben links.
 */
final class PTBook_PDF_Seite {
	private string $strom = '';

	private static function pt( float $mm ): string {
		return number_format( $mm * 72 / 25.4, 2, '.', '' );
	}

	private static function y( float $mm ): string {
		return self::pt( 297 - $mm );
	}

	private static function kodieren( string $s ): string {
		if ( function_exists( 'mb_convert_encoding' ) ) {
			$s = mb_convert_encoding( $s, 'Windows-1252', 'UTF-8' );
		} elseif ( function_exists( 'iconv' ) ) {
			$s = (string) iconv( 'UTF-8', 'Windows-1252//TRANSLIT', $s );
		}
		return strtr( $s, array( '\\' => '\\\\', '(' => '\\(', ')' => '\\)', "\r" => '', "\n" => ' ' ) );
	}

	/** Grobe Breite in mm (Helvetica-Mittelwert), nur für Rechtsbündigkeit. */
	private static function breite( string $s, int $grad, bool $fett ): float {
		static $schmal = '.,:;il|!\'1 ';
		$em = 0.0;
		$len = function_exists( 'mb_strlen' ) ? mb_strlen( $s ) : strlen( $s );
		for ( $i = 0; $i < $len; $i++ ) {
			$c   = function_exists( 'mb_substr' ) ? mb_substr( $s, $i, 1 ) : $s[ $i ];
			$em += ( false !== strpos( $schmal, $c ) ) ? 0.278 : ( ctype_digit( $c ) ? 0.556 : ( ctype_upper( $c ) ? 0.667 : 0.54 ) );
		}
		return $em * $grad * ( $fett ? 1.05 : 1.0 ) * 0.3528;
	}

	public function text( float $x, float $y, int $grad, bool $fett, string $s, string $ausrichtung = 'links' ): void {
		if ( '' === $s ) {
			return;
		}
		if ( 'mitte' === $ausrichtung ) {
			$x -= self::breite( $s, $grad, $fett ) / 2;
		}
		$this->strom .= 'BT /' . ( $fett ? 'F2' : 'F1' ) . ' ' . $grad . ' Tf ' . self::pt( $x ) . ' ' . self::y( $y ) . ' Td (' . self::kodieren( $s ) . ") Tj ET\n";
	}

	public function text_rechts( float $x, float $y, int $grad, bool $fett, string $s ): void {
		$this->text( $x - self::breite( $s, $grad, $fett ), $y, $grad, $fett, $s );
	}

	public function linie( float $x1, float $y1, float $x2, float $y2, float $staerke, bool $gestrichelt = false ): void {
		$this->strom .= 'q ' . self::pt( $staerke ) . ' w ' . ( $gestrichelt ? '[3 2] 0 d ' : '' )
			. self::pt( $x1 ) . ' ' . self::y( $y1 ) . ' m ' . self::pt( $x2 ) . ' ' . self::y( $y2 ) . " l S Q\n";
	}

	private function rechteck( float $x, float $y, float $b, float $h ): string {
		return self::pt( $x ) . ' ' . self::y( $y + $h ) . ' ' . self::pt( $b ) . ' ' . self::pt( $h ) . " re\n";
	}

	public function qr( float $x, float $y, float $mm, PTBook_QR $qr ): void {
		$m = $mm / $qr->groesse;
		$s = "q 0 g\n";
		for ( $r = 0; $r < $qr->groesse; $r++ ) {
			for ( $c = 0; $c < $qr->groesse; $c++ ) {
				if ( $qr->module[ $r ][ $c ] ) {
					// Läufe zusammenfassen hält das PDF klein.
					$start = $c;
					while ( $c + 1 < $qr->groesse && $qr->module[ $r ][ $c + 1 ] ) {
						$c++;
					}
					$s .= $this->rechteck( $x + $start * $m, $y + $r * $m, ( $c - $start + 1 ) * $m, $m );
				}
			}
		}
		$s .= "f\n";
		// Schweizerkreuz 7 × 7 mm, mit weissem Rand.
		$mx = $x + $mm / 2;
		$my = $y + $mm / 2;
		$s .= '1 g ' . $this->rechteck( $mx - 3.5, $my - 3.5, 7, 7 ) . "f\n";
		$s .= '0 g ' . $this->rechteck( $mx - 3.08, $my - 3.08, 6.16, 6.16 ) . "f\n";
		$s .= '1 g ' . $this->rechteck( $mx - 0.58, $my - 1.93, 1.16, 3.86 ) . $this->rechteck( $mx - 1.93, $my - 0.58, 3.86, 1.16 ) . "f\nQ\n";
		$this->strom .= $s;
	}

	public function ausgeben(): string {
		$objekte = array(
			'<< /Type /Catalog /Pages 2 0 R >>',
			'<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
			'<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595.28 841.89] /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> /Contents 4 0 R >>',
			'<< /Length ' . strlen( $this->strom ) . " >>\nstream\n" . $this->strom . "endstream",
			'<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>',
			'<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>',
		);
		$pdf    = "%PDF-1.4\n%\xE2\xE3\xCF\xD3\n";
		$lagen  = array();
		foreach ( $objekte as $i => $obj ) {
			$lagen[] = strlen( $pdf );
			$pdf    .= ( $i + 1 ) . " 0 obj\n" . $obj . "\nendobj\n";
		}
		$xref = strlen( $pdf );
		$pdf .= 'xref' . "\n0 " . ( count( $objekte ) + 1 ) . "\n0000000000 65535 f \n";
		foreach ( $lagen as $l ) {
			$pdf .= sprintf( "%010d 00000 n \n", $l );
		}
		$pdf .= 'trailer' . "\n<< /Size " . ( count( $objekte ) + 1 ) . " /Root 1 0 R >>\nstartxref\n" . $xref . "\n%%EOF\n";
		return $pdf;
	}
}
