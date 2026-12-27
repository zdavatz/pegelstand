<?php
/*
 * QR-Code-Erzeugung (Byte-Modus, Fehlerkorrektur M) für die Swiss-QR-Rechnung.
 *
 * Eigene Umsetzung nach dem Verfahren von Project Nayuki, «QR Code generator
 * library» (MIT-Lizenz, https://www.nayuki.io/page/qr-code-generator-library).
 *
 * Copyright (C) 2026 Zeno Davatz
 * Lizenz: GPL-3.0-or-later
 */

if ( ! defined( 'ABSPATH' ) && ! defined( 'PTBOOK_QR_TEST' ) ) {
	exit;
}

final class PTBook_QR {

	/** Fehlerkorrektur-Codewörter je Block, Stufe M, Version 0..40. */
	private const ECC_PRO_BLOCK = array( -1, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28 );

	/** Anzahl Blöcke, Stufe M, Version 0..40. */
	private const BLOECKE = array( -1, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49 );

	/** Formatbits der Stufe M. */
	private const STUFE_M = 0;

	public int $version;
	public int $groesse;
	/** @var array<int, array<int, bool>> [y][x] */
	public array $module = array();
	/** @var array<int, array<int, bool>> */
	private array $funktion = array();

	/**
	 * Erzeugt den Code für eine UTF-8-Zeichenkette.
	 */
	public static function erzeugen( string $text ): self {
		$daten = array_values( unpack( 'C*', $text ) ?: array() );
		$len   = count( $daten );
		for ( $ver = 1; $ver <= 40; $ver++ ) {
			$kapazitaet = self::daten_codewoerter( $ver ) * 8;
			$noetig     = 4 + ( $ver <= 9 ? 8 : 16 ) + $len * 8;
			if ( $noetig <= $kapazitaet ) {
				break;
			}
		}
		if ( $ver > 40 ) {
			throw new RuntimeException( 'Text zu lang für einen QR-Code.' );
		}

		// Bitstrom: Modus 0100 (Byte), Zeichenzahl, Daten.
		$bits = array();
		self::bits_anhaengen( $bits, 4, 4 );
		self::bits_anhaengen( $bits, $len, $ver <= 9 ? 8 : 16 );
		foreach ( $daten as $b ) {
			self::bits_anhaengen( $bits, $b, 8 );
		}
		$kapazitaet = self::daten_codewoerter( $ver ) * 8;
		self::bits_anhaengen( $bits, 0, min( 4, $kapazitaet - count( $bits ) ) );
		self::bits_anhaengen( $bits, 0, ( 8 - count( $bits ) % 8 ) % 8 );
		for ( $pad = 0xEC; count( $bits ) < $kapazitaet; $pad ^= 0xEC ^ 0x11 ) {
			self::bits_anhaengen( $bits, $pad, 8 );
		}
		$codewoerter = array_fill( 0, intdiv( count( $bits ), 8 ), 0 );
		foreach ( $bits as $i => $bit ) {
			$codewoerter[ $i >> 3 ] |= $bit << ( 7 - ( $i & 7 ) );
		}

		$qr = new self( $ver );
		$qr->codewoerter_zeichnen( $qr->ecc_und_verschraenken( $codewoerter ) );
		$qr->beste_maske_anwenden();
		return $qr;
	}

	private function __construct( int $ver ) {
		$this->version = $ver;
		$this->groesse = $ver * 4 + 17;
		$zeile         = array_fill( 0, $this->groesse, false );
		$this->module  = array_fill( 0, $this->groesse, $zeile );
		$this->funktion = array_fill( 0, $this->groesse, $zeile );
		$this->funktionsmuster_zeichnen();
	}

	/* ---------- Kapazität ---------- */

	private static function rohe_module( int $ver ): int {
		$r = ( 16 * $ver + 128 ) * $ver + 64;
		if ( $ver >= 2 ) {
			$n  = intdiv( $ver, 7 ) + 2;
			$r -= ( 25 * $n - 10 ) * $n - 55;
			if ( $ver >= 7 ) {
				$r -= 36;
			}
		}
		return $r;
	}

	private static function daten_codewoerter( int $ver ): int {
		return intdiv( self::rohe_module( $ver ), 8 ) - self::ECC_PRO_BLOCK[ $ver ] * self::BLOECKE[ $ver ];
	}

	private static function bits_anhaengen( array &$bits, int $wert, int $anzahl ): void {
		for ( $i = $anzahl - 1; $i >= 0; $i-- ) {
			$bits[] = ( $wert >> $i ) & 1;
		}
	}

	/* ---------- Reed-Solomon ---------- */

	private static function gf_mal( int $x, int $y ): int {
		$z = 0;
		for ( $i = 7; $i >= 0; $i-- ) {
			$z  = ( $z << 1 ) ^ ( ( $z >> 7 ) * 0x11D );
			$z ^= ( ( $y >> $i ) & 1 ) * $x;
		}
		return $z & 0xFF;
	}

	private static function rs_divisor( int $grad ): array {
		$r = array_fill( 0, $grad, 0 );
		$r[ $grad - 1 ] = 1;
		$wurzel = 1;
		for ( $i = 0; $i < $grad; $i++ ) {
			for ( $j = 0; $j < $grad; $j++ ) {
				$r[ $j ] = self::gf_mal( $r[ $j ], $wurzel );
				if ( $j + 1 < $grad ) {
					$r[ $j ] ^= $r[ $j + 1 ];
				}
			}
			$wurzel = self::gf_mal( $wurzel, 0x02 );
		}
		return $r;
	}

	private static function rs_rest( array $daten, array $divisor ): array {
		$r = array_fill( 0, count( $divisor ), 0 );
		foreach ( $daten as $b ) {
			$faktor = $b ^ array_shift( $r );
			$r[]    = 0;
			foreach ( $divisor as $i => $d ) {
				$r[ $i ] ^= self::gf_mal( $d, $faktor );
			}
		}
		return $r;
	}

	private function ecc_und_verschraenken( array $daten ): array {
		$ver        = $this->version;
		$bloecke    = self::BLOECKE[ $ver ];
		$ecc_len    = self::ECC_PRO_BLOCK[ $ver ];
		$roh        = intdiv( self::rohe_module( $ver ), 8 );
		$kurze      = $bloecke - $roh % $bloecke;
		$kurz_len   = intdiv( $roh, $bloecke );
		$divisor    = self::rs_divisor( $ecc_len );
		$alle       = array();
		$k          = 0;
		for ( $i = 0; $i < $bloecke; $i++ ) {
			$n   = $kurz_len - $ecc_len + ( $i < $kurze ? 0 : 1 );
			$dat = array_slice( $daten, $k, $n );
			$k  += $n;
			$ecc = self::rs_rest( $dat, $divisor );
			if ( $i < $kurze ) {
				$dat[] = 0;
			}
			$alle[] = array_merge( $dat, $ecc );
		}
		$ergebnis = array();
		$laenge   = count( $alle[0] );
		for ( $i = 0; $i < $laenge; $i++ ) {
			foreach ( $alle as $j => $block ) {
				if ( $i !== $kurz_len - $ecc_len || $j >= $kurze ) {
					$ergebnis[] = $block[ $i ];
				}
			}
		}
		return $ergebnis;
	}

	/* ---------- Funktionsmuster ---------- */

	private function setzen( int $x, int $y, bool $dunkel ): void {
		$this->module[ $y ][ $x ]   = $dunkel;
		$this->funktion[ $y ][ $x ] = true;
	}

	private function funktionsmuster_zeichnen(): void {
		$g = $this->groesse;
		for ( $i = 0; $i < $g; $i++ ) {
			$this->setzen( 6, $i, 0 === $i % 2 );
			$this->setzen( $i, 6, 0 === $i % 2 );
		}
		$this->suchmuster( 3, 3 );
		$this->suchmuster( $g - 4, 3 );
		$this->suchmuster( 3, $g - 4 );

		$pos = $this->ausrichtungspositionen();
		$n   = count( $pos );
		for ( $i = 0; $i < $n; $i++ ) {
			for ( $j = 0; $j < $n; $j++ ) {
				if ( ( 0 === $i && 0 === $j ) || ( 0 === $i && $n - 1 === $j ) || ( $n - 1 === $i && 0 === $j ) ) {
					continue;
				}
				for ( $dy = -2; $dy <= 2; $dy++ ) {
					for ( $dx = -2; $dx <= 2; $dx++ ) {
						$this->setzen( $pos[ $i ] + $dx, $pos[ $j ] + $dy, 1 !== max( abs( $dx ), abs( $dy ) ) );
					}
				}
			}
		}
		$this->formatbits( 0 );
		$this->versionsbits();
	}

	private function suchmuster( int $x, int $y ): void {
		for ( $dy = -4; $dy <= 4; $dy++ ) {
			for ( $dx = -4; $dx <= 4; $dx++ ) {
				$d  = max( abs( $dx ), abs( $dy ) );
				$xx = $x + $dx;
				$yy = $y + $dy;
				if ( $xx >= 0 && $xx < $this->groesse && $yy >= 0 && $yy < $this->groesse ) {
					$this->setzen( $xx, $yy, 2 !== $d && 4 !== $d );
				}
			}
		}
	}

	private function ausrichtungspositionen(): array {
		$ver = $this->version;
		if ( 1 === $ver ) {
			return array();
		}
		$n      = intdiv( $ver, 7 ) + 2;
		$schritt = ( 32 === $ver ) ? 26 : (int) ceil( ( $ver * 4 + 4 ) / ( $n * 2 - 2 ) ) * 2;
		$r      = array( 6 );
		for ( $p = $this->groesse - 7; count( $r ) < $n; $p -= $schritt ) {
			array_splice( $r, 1, 0, array( $p ) );
		}
		return $r;
	}

	private function formatbits( int $maske ): void {
		$daten = ( self::STUFE_M << 3 ) | $maske;
		$rest  = $daten;
		for ( $i = 0; $i < 10; $i++ ) {
			$rest = ( $rest << 1 ) ^ ( ( $rest >> 9 ) * 0x537 );
		}
		$bits = ( ( $daten << 10 ) | ( $rest & 0x3FF ) ) ^ 0x5412;
		$bit  = static fn( int $i ): bool => 1 === ( ( $bits >> $i ) & 1 );
		$g    = $this->groesse;
		for ( $i = 0; $i <= 5; $i++ ) {
			$this->setzen( 8, $i, $bit( $i ) );
		}
		$this->setzen( 8, 7, $bit( 6 ) );
		$this->setzen( 8, 8, $bit( 7 ) );
		$this->setzen( 7, 8, $bit( 8 ) );
		for ( $i = 9; $i < 15; $i++ ) {
			$this->setzen( 14 - $i, 8, $bit( $i ) );
		}
		for ( $i = 0; $i < 8; $i++ ) {
			$this->setzen( $g - 1 - $i, 8, $bit( $i ) );
		}
		for ( $i = 8; $i < 15; $i++ ) {
			$this->setzen( 8, $g - 15 + $i, $bit( $i ) );
		}
		$this->setzen( 8, $g - 8, true );
	}

	private function versionsbits(): void {
		$ver = $this->version;
		if ( $ver < 7 ) {
			return;
		}
		$rest = $ver;
		for ( $i = 0; $i < 12; $i++ ) {
			$rest = ( $rest << 1 ) ^ ( ( $rest >> 11 ) * 0x1F25 );
		}
		$bits = ( $ver << 12 ) | ( $rest & 0xFFF );
		for ( $i = 0; $i < 18; $i++ ) {
			$b = 1 === ( ( $bits >> $i ) & 1 );
			$a = $this->groesse - 11 + $i % 3;
			$c = intdiv( $i, 3 );
			$this->setzen( $a, $c, $b );
			$this->setzen( $c, $a, $b );
		}
	}

	/* ---------- Daten und Maske ---------- */

	private function codewoerter_zeichnen( array $daten ): void {
		$g     = $this->groesse;
		$i     = 0;
		$total = count( $daten ) * 8;
		for ( $rechts = $g - 1; $rechts >= 1; $rechts -= 2 ) {
			if ( 6 === $rechts ) {
				$rechts = 5;
			}
			for ( $v = 0; $v < $g; $v++ ) {
				for ( $j = 0; $j < 2; $j++ ) {
					$x    = $rechts - $j;
					$auf  = 0 === ( ( $rechts + 1 ) & 2 );
					$y    = $auf ? $g - 1 - $v : $v;
					if ( ! $this->funktion[ $y ][ $x ] && $i < $total ) {
						$this->module[ $y ][ $x ] = 1 === ( ( $daten[ $i >> 3 ] >> ( 7 - ( $i & 7 ) ) ) & 1 );
						$i++;
					}
				}
			}
		}
	}

	private function maske_anwenden( int $m ): void {
		$g = $this->groesse;
		for ( $y = 0; $y < $g; $y++ ) {
			for ( $x = 0; $x < $g; $x++ ) {
				switch ( $m ) {
					case 0: $inv = 0 === ( $x + $y ) % 2; break;
					case 1: $inv = 0 === $y % 2; break;
					case 2: $inv = 0 === $x % 3; break;
					case 3: $inv = 0 === ( $x + $y ) % 3; break;
					case 4: $inv = 0 === ( intdiv( $x, 3 ) + intdiv( $y, 2 ) ) % 2; break;
					case 5: $inv = 0 === $x * $y % 2 + $x * $y % 3; break;
					case 6: $inv = 0 === ( $x * $y % 2 + $x * $y % 3 ) % 2; break;
					default: $inv = 0 === ( ( $x + $y ) % 2 + $x * $y % 3 ) % 2;
				}
				if ( $inv && ! $this->funktion[ $y ][ $x ] ) {
					$this->module[ $y ][ $x ] = ! $this->module[ $y ][ $x ];
				}
			}
		}
	}

	private function beste_maske_anwenden(): void {
		$beste  = 0;
		$minimum = PHP_INT_MAX;
		for ( $m = 0; $m < 8; $m++ ) {
			$this->maske_anwenden( $m );
			$this->formatbits( $m );
			$p = $this->strafpunkte();
			if ( $p < $minimum ) {
				$minimum = $p;
				$beste   = $m;
			}
			$this->maske_anwenden( $m ); // XOR: wieder entfernen
		}
		$this->maske_anwenden( $beste );
		$this->formatbits( $beste );
	}

	private function strafpunkte(): int {
		$g = $this->groesse;
		$p = 0;
		// Regel 1 und 3 je Zeile und Spalte.
		for ( $richtung = 0; $richtung < 2; $richtung++ ) {
			for ( $a = 0; $a < $g; $a++ ) {
				$lauf  = 0;
				$farbe = null;
				$zeile = '';
				for ( $b = 0; $b < $g; $b++ ) {
					$m      = $richtung ? $this->module[ $b ][ $a ] : $this->module[ $a ][ $b ];
					$zeile .= $m ? '1' : '0';
					if ( $m === $farbe ) {
						$lauf++;
						if ( 5 === $lauf ) {
							$p += 3;
						} elseif ( $lauf > 5 ) {
							$p++;
						}
					} else {
						$farbe = $m;
						$lauf  = 1;
					}
				}
				$zeile = '0000' . $zeile . '0000';
				$p    += 40 * ( substr_count( $zeile, '00001011101' ) + substr_count( $zeile, '10111010000' ) );
			}
		}
		// Regel 2: 2×2-Blöcke.
		$dunkel = 0;
		for ( $y = 0; $y < $g; $y++ ) {
			for ( $x = 0; $x < $g; $x++ ) {
				if ( $this->module[ $y ][ $x ] ) {
					$dunkel++;
				}
				if ( $x < $g - 1 && $y < $g - 1 ) {
					$c = $this->module[ $y ][ $x ];
					if ( $c === $this->module[ $y ][ $x + 1 ] && $c === $this->module[ $y + 1 ][ $x ] && $c === $this->module[ $y + 1 ][ $x + 1 ] ) {
						$p += 3;
					}
				}
			}
		}
		// Regel 4: Anteil dunkler Module.
		$total = $g * $g;
		$k     = (int) ceil( abs( $dunkel * 20 - $total * 10 ) / $total ) - 1;
		$p    += max( 0, $k ) * 10;
		return $p;
	}

	/* ---------- Ausgabe ---------- */

	/**
	 * SVG mit Schweizerkreuz in der Mitte (Swiss-QR-Code), Kantenlänge in mm.
	 */
	public function svg( float $mm = 46.0, bool $kreuz = true ): string {
		$rand = 0; // Swiss QR: Ruhezone liegt ausserhalb der 46 mm.
		$n    = $this->groesse + 2 * $rand;
		$pfad = '';
		for ( $y = 0; $y < $this->groesse; $y++ ) {
			for ( $x = 0; $x < $this->groesse; $x++ ) {
				if ( $this->module[ $y ][ $x ] ) {
					$pfad .= 'M' . ( $x + $rand ) . ',' . ( $y + $rand ) . 'h1v1h-1z';
				}
			}
		}
		$svg  = '<svg xmlns="http://www.w3.org/2000/svg" width="' . $mm . 'mm" height="' . $mm . 'mm" viewBox="0 0 ' . $n . ' ' . $n . '" shape-rendering="crispEdges">';
		$svg .= '<rect width="' . $n . '" height="' . $n . '" fill="#fff"/><path d="' . $pfad . '" fill="#000"/>';
		if ( $kreuz ) {
			// Kreuz 7 mm bei 46 mm Code.
			$k  = $n * 7 / 46;
			$o  = ( $n - $k ) / 2;
			$w  = $k * 0.88; // roter Grund innerhalb des weissen Rands
			$ow = ( $n - $w ) / 2;
			$b  = $w * 6 / 32; // Balkenbreite
			$l  = $w * 20 / 32; // Balkenlänge
			$svg .= '<rect x="' . $o . '" y="' . $o . '" width="' . $k . '" height="' . $k . '" fill="#fff"/>';
			$svg .= '<rect x="' . $ow . '" y="' . $ow . '" width="' . $w . '" height="' . $w . '" fill="#000"/>';
			$c    = $n / 2;
			$svg .= '<rect x="' . ( $c - $b / 2 ) . '" y="' . ( $c - $l / 2 ) . '" width="' . $b . '" height="' . $l . '" fill="#fff"/>';
			$svg .= '<rect x="' . ( $c - $l / 2 ) . '" y="' . ( $c - $b / 2 ) . '" width="' . $l . '" height="' . $b . '" fill="#fff"/>';
		}
		return $svg . '</svg>';
	}

	/**
	 * PNG (über GD) mit Schweizerkreuz, für den Mailanhang. Null ohne GD.
	 */
	public function png( int $pixel_je_modul = 8 ): ?string {
		if ( ! function_exists( 'imagecreatetruecolor' ) ) {
			return null;
		}
		$rand = 4;
		$n    = ( $this->groesse + 2 * $rand ) * $pixel_je_modul;
		$im   = imagecreatetruecolor( $n, $n );
		$weiss = imagecolorallocate( $im, 255, 255, 255 );
		$schwarz = imagecolorallocate( $im, 0, 0, 0 );
		imagefill( $im, 0, 0, $weiss );
		for ( $y = 0; $y < $this->groesse; $y++ ) {
			for ( $x = 0; $x < $this->groesse; $x++ ) {
				if ( $this->module[ $y ][ $x ] ) {
					$px = ( $x + $rand ) * $pixel_je_modul;
					$py = ( $y + $rand ) * $pixel_je_modul;
					imagefilledrectangle( $im, $px, $py, $px + $pixel_je_modul - 1, $py + $pixel_je_modul - 1, $schwarz );
				}
			}
		}
		$code = $this->groesse * $pixel_je_modul;
		$off  = $rand * $pixel_je_modul;
		$k    = (int) round( $code * 7 / 46 );
		$o    = $off + (int) round( ( $code - $k ) / 2 );
		imagefilledrectangle( $im, $o, $o, $o + $k, $o + $k, $weiss );
		$w  = (int) round( $k * 0.88 );
		$ow = $off + (int) round( ( $code - $w ) / 2 );
		imagefilledrectangle( $im, $ow, $ow, $ow + $w, $ow + $w, $schwarz );
		$c = $off + $code / 2;
		$b = $w * 6 / 32;
		$l = $w * 20 / 32;
		imagefilledrectangle( $im, (int) ( $c - $b / 2 ), (int) ( $c - $l / 2 ), (int) ( $c + $b / 2 ), (int) ( $c + $l / 2 ), $weiss );
		imagefilledrectangle( $im, (int) ( $c - $l / 2 ), (int) ( $c - $b / 2 ), (int) ( $c + $l / 2 ), (int) ( $c + $b / 2 ), $weiss );
		ob_start();
		imagepng( $im );
		return (string) ob_get_clean();
	}
}
