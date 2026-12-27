<?php
/*
 * Datenhaltung: Tabellen, Einstellungen, Angebote und Termine, Preise,
 * Buchungen, Rechnung und Mails.
 *
 * Copyright (C) 2026 Zeno Davatz
 * Lizenz: GPL-3.0-or-later
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

final class PTBook_Daten {

	public const STATUS = array(
		'anfrage'    => 'Anfrage (Privatlektion, noch nicht bestätigt)',
		'reserviert' => 'Reserviert (Rechnung offen)',
		'bezahlt'    => 'Bezahlt',
		'storniert'  => 'Storniert',
	);

	public const GESCHLECHT = array(
		'w' => 'weiblich',
		'm' => 'männlich',
		'd' => 'divers',
	);

	/** Angebote, bei denen Alter, Grösse, Gewicht und Geschlecht Pflicht sind. */
	public const KOERPERDATEN = array( 'indoor', 'see', 'privat' );

	public const ANGEBOTE = array(
		'indoor'   => 'Indoor im Pool',
		'see'      => 'Lektion auf dem See',
		'workshop' => 'Builder Workshop',
		'privat'   => 'Privatlektion',
		'cap'      => 'Power-Pumper Cap',
	);

	/* ---------- Tabellen ---------- */

	public static function tabelle( string $name ): string {
		global $wpdb;
		return $wpdb->prefix . 'ptbook_' . $name;
	}

	public static function tabellen_anlegen(): void {
		global $wpdb;
		require_once ABSPATH . 'wp-admin/includes/upgrade.php';
		$cs = $wpdb->get_charset_collate();
		dbDelta(
			'CREATE TABLE ' . self::tabelle( 'buchungen' ) . " (
			id bigint(20) unsigned NOT NULL AUTO_INCREMENT,
			nummer varchar(20) NOT NULL DEFAULT '',
			user_id bigint(20) unsigned NOT NULL DEFAULT 0,
			angebot varchar(20) NOT NULL,
			datum date NOT NULL,
			von varchar(5) NOT NULL DEFAULT '',
			bis varchar(5) NOT NULL DEFAULT '',
			titel varchar(190) NOT NULL DEFAULT '',
			ort varchar(190) NOT NULL DEFAULT '',
			personen smallint(5) unsigned NOT NULL DEFAULT 1,
			betrag decimal(10,2) NOT NULL DEFAULT 0,
			vorname varchar(100) NOT NULL,
			nachname varchar(100) NOT NULL,
			geschlecht varchar(10) NOT NULL DEFAULT '',
			email varchar(190) NOT NULL,
			mobile varchar(40) NOT NULL DEFAULT '',
			strasse varchar(120) NOT NULL DEFAULT '',
			plz varchar(16) NOT NULL DEFAULT '',
			ort_kunde varchar(80) NOT NULL DEFAULT '',
			referenztyp varchar(4) NOT NULL DEFAULT '',
			referenz varchar(40) NOT NULL DEFAULT '',
			status varchar(20) NOT NULL DEFAULT 'reserviert',
			bemerkung text NULL,
			extra text NULL,
			token varchar(40) NOT NULL DEFAULT '',
			erstellt datetime NOT NULL,
			PRIMARY KEY  (id),
			KEY termin (angebot, datum),
			KEY email (email),
			KEY user_id (user_id)
			) $cs;"
		);
		dbDelta(
			'CREATE TABLE ' . self::tabelle( 'teilnehmer' ) . " (
			id bigint(20) unsigned NOT NULL AUTO_INCREMENT,
			buchung_id bigint(20) unsigned NOT NULL,
			vorname varchar(100) NOT NULL,
			nachname varchar(100) NOT NULL,
			alter_jahre smallint(5) unsigned NOT NULL DEFAULT 0,
			groesse_cm smallint(5) unsigned NOT NULL DEFAULT 0,
			gewicht_kg smallint(5) unsigned NOT NULL DEFAULT 0,
			geschlecht varchar(10) NOT NULL DEFAULT '',
			eigenes_material tinyint(1) NOT NULL DEFAULT 0,
			wetsuit tinyint(1) NOT NULL DEFAULT 0,
			betrag decimal(10,2) NOT NULL DEFAULT 0,
			PRIMARY KEY  (id),
			KEY buchung_id (buchung_id)
			) $cs;"
		);
		update_option( 'ptbook_db', PTBOOK_DB );
	}

	public static function tabellen_pruefen(): void {
		if ( (int) get_option( 'ptbook_db' ) !== PTBOOK_DB ) {
			self::tabellen_anlegen();
		}
	}

	/* ---------- Einstellungen ---------- */

	public static function vorgaben(): array {
		return array(
			// Indoor: SSA Riedtli, Freitag über Mittag, ausser in den Zürcher Schulferien.
			'indoor_start'       => '2026-10-23',
			'indoor_ende'        => '2027-04-23',
			'indoor_tage'        => '5',
			'indoor_von'         => '12:15',
			'indoor_bis'         => '13:15',
			'indoor_ort'         => 'SSA Riedtli, Riedtlistrasse 41, 8006 Zürich',
			'indoor_plaetze'     => 6,
			'indoor_preis'       => 50,
			'indoor_preis_eigen' => 40,
			// See: Donnerstag bis Sonntag, nach den Frühlings- bis zu den Herbstferien.
			'see_start'          => '2027-05-13',
			'see_ende'           => '2027-10-10',
			'see_tage'           => '4,5,6,0',
			'see_von'            => '07:00',
			'see_bis'            => '09:00',
			'see_ort'            => 'Pump Tiefenbrunnen, Zürichsee, Zürich',
			'see_plaetze'        => 6,
			'see_preis'          => 65,
			'see_wetsuit'        => 10,
			'see_eigenes_board'  => 15,
			'see_ferien'         => 0, // 1 = auch auf dem See keine Lektionen in den Schulferien
			// Zürcher Schulferien: von|bis|Name, eine Zeile je Ferien.
			'ferien'             => "2026-10-05|2026-10-16|Herbstferien\n2026-12-21|2027-01-01|Weihnachtsferien\n2027-02-15|2027-02-26|Sportferien\n2027-03-25|2027-03-29|Ostern\n2027-04-26|2027-05-07|Frühlingsferien\n2027-07-19|2027-08-20|Sommerferien\n2027-10-11|2027-10-22|Herbstferien",
			// Workshops: Datum|von|bis|Titel|Preis|Plätze|Ort|Link, eine Zeile je Workshop.
			'workshops'          => "2027-01-09|12:00|15:00|ONIX Foil Repair Workshop|100|12|Spielbaracke, Zürich|https://pump.zuerich/2026/11/23/foil-repair-workshop-zuerich-9-1-2027/|https://maps.app.goo.gl/T16tvRYZPU5q9TKo9\n2027-06-26|||Builder Workshop|300|12||",
			// Privatlektion: auf Anfrage, wird im Backend bestätigt.
			'privat_preis'       => 150,
			'privat_weitere'     => 40,
			'privat_material'    => 40,
			'privat_wetsuit'     => 10,
			'privat_max'         => 4,
			'cap_preis'          => 10,
			'cap_farben'         => 'Pink,Blue,Orange,Green,Yellow',
			'privat_zeiten'      => '07:00,08:00,09:00,10:00,11:00,12:00,13:00,14:00,15:00,16:00,17:00,18:00,19:00',
			// Allgemein.
			'vorlauf_stunden'    => 12,
			'zahlungsfrist'      => 10,
			'g_name'             => '',
			'g_strasse'          => '',
			'g_nr'               => '',
			'g_plz'              => '',
			'g_ort'              => '',
			'g_land'             => 'CH',
			'iban'               => '',
			'twint'              => '',
			'karte_indoor'       => '',
			'info_indoor'        => 'https://pump.zuerich/2025/01/15/pool-pump-zurich-every-friday-for-lunch/',
			'info_see'           => 'https://pump.zuerich/2025/06/11/friday-saturday-sunday-morning-pumpfoil/',
			'karte_see'          => 'https://maps.app.goo.gl/gCBLZUbzhEigRo3i7',
			'wa_indoor'          => '',
			'wa_see'             => '',
			'wa_workshop'        => '',
			'admin_email'        => self::ABSENDER,
			'datenschutz_url'    => '',
		);
	}

	public static function einstellungen(): array {
		return array_merge( self::vorgaben(), (array) get_option( 'ptbook_einstellungen', array() ) );
	}

	public static function rechnung_bereit(): bool {
		$e = self::einstellungen();
		return '' !== $e['g_name'] && '' !== $e['g_plz'] && '' !== $e['g_ort'] && PTBook_QR_Rechnung::iban_gueltig( $e['iban'] );
	}

	/* ---------- Termine ---------- */

	/** Ferien als [[von, bis, name], …]. */
	public static function ferien(): array {
		$r = array();
		foreach ( preg_split( '/\R/', (string) self::einstellungen()['ferien'] ) as $z ) {
			$t = array_map( 'trim', explode( '|', $z ) );
			if ( count( $t ) >= 2 && self::datum_gueltig( $t[0] ) && self::datum_gueltig( $t[1] ) ) {
				$r[] = array( $t[0], $t[1], $t[2] ?? 'Ferien' );
			}
		}
		return $r;
	}

	public static function in_ferien( string $datum ): ?string {
		foreach ( self::ferien() as $f ) {
			if ( $datum >= $f[0] && $datum <= $f[1] ) {
				return $f[2];
			}
		}
		return null;
	}

	/** Workshops als Liste von Terminen (ohne Belegung). */
	public static function workshops(): array {
		$r = array();
		foreach ( preg_split( '/\R/', (string) self::einstellungen()['workshops'] ) as $z ) {
			$t = array_map( 'trim', explode( '|', $z ) );
			if ( ! self::datum_gueltig( $t[0] ?? '' ) ) {
				continue;
			}
			$r[] = array(
				'angebot' => 'workshop',
				'datum'   => $t[0],
				'von'     => $t[1] ?? '',
				'bis'     => $t[2] ?? '',
				'titel'   => ( $t[3] ?? '' ) ?: 'Builder Workshop',
				'preis'   => (float) ( $t[4] ?? 0 ),
				'plaetze' => (int) ( $t[5] ?? 0 ),
				'ort'     => $t[6] ?? '',
				'link'    => $t[7] ?? '',
				'karte'   => $t[8] ?? '',
			);
		}
		return $r;
	}

	/** Regelmässige Termine (indoor, see) zwischen Start und Ende an den gewählten Wochentagen. */
	private static function serie( string $angebot ): array {
		$e     = self::einstellungen();
		$p     = $angebot . '_';
		$tage  = array_map( 'intval', array_filter( array_map( 'trim', explode( ',', (string) $e[ $p . 'tage' ] ) ), 'strlen' ) );
		$ferie = 'indoor' === $angebot || ! empty( $e['see_ferien'] );
		$r     = array();
		if ( ! self::datum_gueltig( $e[ $p . 'start' ] ) || ! self::datum_gueltig( $e[ $p . 'ende' ] ) ) {
			return $r;
		}
		$d    = new DateTime( $e[ $p . 'start' ] );
		$ende = new DateTime( $e[ $p . 'ende' ] );
		for ( $i = 0; $d <= $ende && $i < 800; $i++, $d->modify( '+1 day' ) ) {
			$iso = $d->format( 'Y-m-d' );
			if ( ! in_array( (int) $d->format( 'w' ), $tage, true ) || ( $ferie && self::in_ferien( $iso ) ) ) {
				continue;
			}
			$r[] = array(
				'angebot' => $angebot,
				'datum'   => $iso,
				'von'     => $e[ $p . 'von' ],
				'bis'     => $e[ $p . 'bis' ],
				'titel'   => self::ANGEBOTE[ $angebot ],
				'preis'   => (float) $e[ $p . 'preis' ],
				'plaetze' => (int) $e[ $p . 'plaetze' ],
				'ort'     => $e[ $p . 'ort' ],
				'link'    => '',
			);
		}
		return $r;
	}

	/** Gebuchte Plätze je angebot|datum (ohne Stornos und offene Anfragen). */
	public static function belegt(): array {
		global $wpdb;
		$zeilen = $wpdb->get_results(
			$wpdb->prepare(
				'SELECT angebot, datum, SUM(personen) AS n FROM ' . self::tabelle( 'buchungen' ) . " WHERE status IN ('reserviert','bezahlt') AND datum >= %s GROUP BY angebot, datum",
				current_time( 'Y-m-d' )
			)
		);
		$r = array();
		foreach ( (array) $zeilen as $z ) {
			$r[ $z->angebot . '|' . $z->datum ] = (int) $z->n;
		}
		return $r;
	}

	/** Ist der Termin noch buchbar (Vorlauf)? */
	public static function noch_buchbar( string $datum, string $von ): bool {
		$e     = self::einstellungen();
		$start = strtotime( $datum . ' ' . ( $von ?: '08:00' ) . ':00 ' . wp_timezone_string() );
		return $start - (int) $e['vorlauf_stunden'] * HOUR_IN_SECONDS > time();
	}

	/** Buchbare Termine eines Angebots ab heute, mit freien Plätzen. */
	public static function termine( string $angebot ): array {
		if ( 'workshop' === $angebot ) {
			$liste = self::workshops();
		} elseif ( 'indoor' === $angebot || 'see' === $angebot ) {
			$liste = self::serie( $angebot );
		} else {
			return array();
		}
		$belegt = self::belegt();
		$r      = array();
		foreach ( $liste as $t ) {
			if ( ! self::noch_buchbar( $t['datum'], $t['von'] ) || $t['plaetze'] <= 0 || $t['preis'] <= 0 ) {
				continue;
			}
			$t['frei'] = max( 0, $t['plaetze'] - ( $belegt[ $angebot . '|' . $t['datum'] ] ?? 0 ) );
			$r[]       = $t;
		}
		return $r;
	}

	public static function termin( string $angebot, string $datum ): ?array {
		foreach ( self::termine( $angebot ) as $t ) {
			if ( $t['datum'] === $datum ) {
				return $t;
			}
		}
		return null;
	}

	/* ---------- Preise ---------- */

	/**
	 * Preis je Teilnehmer und Total.
	 *
	 * @param array $teilnehmer [[eigenes_material => bool, wetsuit => bool], …]
	 * @return array{0: float[], 1: float} Einzelpreise, Total
	 */
	public static function preise( string $angebot, ?array $termin, array $teilnehmer ): array {
		$e      = self::einstellungen();
		$einzel = array();
		foreach ( array_values( $teilnehmer ) as $i => $t ) {
			$eigen = ! empty( $t['eigenes_material'] );
			$suit  = ! empty( $t['wetsuit'] );
			switch ( $angebot ) {
				case 'indoor':
					$einzel[] = (float) ( $eigen ? $e['indoor_preis_eigen'] : $e['indoor_preis'] );
					break;
				case 'see':
					$einzel[] = (float) $e['see_preis'] + ( $suit ? (float) $e['see_wetsuit'] : 0 ) - ( $eigen ? (float) $e['see_eigenes_board'] : 0 );
					break;
				case 'workshop':
					$einzel[] = (float) ( $termin['preis'] ?? 0 );
					break;
				case 'cap':
					$einzel[] = (float) $e['cap_preis'];
					break;
				case 'privat':
					// Erste Person im Grundpreis, jede weitere + privat_weitere.
					$einzel[] = ( $i > 0 ? (float) $e['privat_weitere'] : 0 ) + ( $eigen ? 0 : (float) $e['privat_material'] ) + ( $suit ? (float) $e['privat_wetsuit'] : 0 );
					break;
			}
		}
		$total = array_sum( $einzel ) + ( 'privat' === $angebot ? (float) $e['privat_preis'] : 0 );
		return array( $einzel, $total );
	}

	/* ---------- Buchungen ---------- */

	public static function datum_gueltig( string $d ): bool {
		$t = DateTime::createFromFormat( '!Y-m-d', $d );
		return $t && $t->format( 'Y-m-d' ) === $d;
	}

	public static function buchung( int $id ): ?object {
		global $wpdb;
		$b = $wpdb->get_row( $wpdb->prepare( 'SELECT * FROM ' . self::tabelle( 'buchungen' ) . ' WHERE id = %d', $id ) );
		return $b ?: null;
	}

	public static function teilnehmer( int $buchung_id ): array {
		global $wpdb;
		return (array) $wpdb->get_results(
			$wpdb->prepare( 'SELECT * FROM ' . self::tabelle( 'teilnehmer' ) . ' WHERE buchung_id = %d ORDER BY id', $buchung_id )
		);
	}

	/**
	 * Legt eine Buchung an. Feste Termine nur, solange Plätze frei sind (unter Sperre).
	 *
	 * @param array $k          Kontakt: vorname, nachname, email, mobile, strasse, plz, ort, bemerkung
	 * @param array $teilnehmer [[vorname, nachname, eigenes_material, wetsuit], …]
	 * @param array $termin     angebot, datum, von, bis, titel, ort
	 * @return int|WP_Error Buchungs-ID
	 */
	public static function buchung_anlegen( array $termin, array $k, array $teilnehmer ) {
		global $wpdb;
		$angebot = $termin['angebot'];
		list( $einzel, $total ) = self::preise( $angebot, $termin, $teilnehmer );
		$status = 'privat' === $angebot ? 'anfrage' : 'reserviert';

		$sperre = 'ptbook_' . $angebot . '_' . $termin['datum'];
		if ( ! $wpdb->get_var( $wpdb->prepare( 'SELECT GET_LOCK(%s, 10)', $sperre ) ) ) {
			return new WP_Error( 'sperre', 'Der Kalender ist gerade belegt. Bitte in einem Moment nochmals senden.' );
		}
		try {
			if ( ! in_array( $angebot, array( 'privat', 'cap' ), true ) ) {
				$frisch = self::termin( $angebot, $termin['datum'] );
				if ( ! $frisch || $frisch['frei'] < count( $teilnehmer ) ) {
					return new WP_Error( 'voll', 'Für diesen Termin sind inzwischen nicht mehr genug Plätze frei. Bitte wähle einen anderen Termin.' );
				}
			}
			$ok = $wpdb->insert(
				self::tabelle( 'buchungen' ),
				array(
					'user_id'   => (int) ( $k['user_id'] ?? 0 ),
					'angebot'   => $angebot,
					'datum'     => $termin['datum'],
					'von'       => $termin['von'],
					'bis'       => $termin['bis'],
					'titel'     => $termin['titel'],
					'ort'       => $termin['ort'],
					'personen'  => count( $teilnehmer ),
					'betrag'    => $total,
					'vorname'   => $k['vorname'],
					'nachname'  => $k['nachname'],
					'geschlecht' => (string) ( $k['geschlecht'] ?? '' ),
					'email'     => $k['email'],
					'mobile'    => $k['mobile'],
					'strasse'   => $k['strasse'],
					'plz'       => $k['plz'],
					'ort_kunde' => $k['ort'],
					'status'    => $status,
					'bemerkung' => $k['bemerkung'],
					'extra'     => empty( $k['extra'] ) ? null : wp_json_encode( $k['extra'] ),
					'token'     => wp_generate_password( 24, false ),
					'erstellt'  => current_time( 'mysql' ),
				)
			);
			if ( ! $ok ) {
				return new WP_Error( 'db', 'Die Buchung konnte nicht gespeichert werden.' );
			}
			$id = (int) $wpdb->insert_id;
		} finally {
			$wpdb->query( $wpdb->prepare( 'SELECT RELEASE_LOCK(%s)', $sperre ) );
		}

		foreach ( $teilnehmer as $i => $t ) {
			$wpdb->insert(
				self::tabelle( 'teilnehmer' ),
				array(
					'buchung_id'       => $id,
					'vorname'          => $t['vorname'],
					'nachname'         => $t['nachname'],
					'alter_jahre'      => (int) ( $t['alter'] ?? 0 ),
					'groesse_cm'       => (int) ( $t['groesse'] ?? 0 ),
					'gewicht_kg'       => (int) ( $t['gewicht'] ?? 0 ),
					'geschlecht'       => (string) ( $t['geschlecht'] ?? '' ),
					'eigenes_material' => empty( $t['eigenes_material'] ) ? 0 : 1,
					'wetsuit'          => empty( $t['wetsuit'] ) ? 0 : 1,
					'betrag'           => $einzel[ $i ] ?? 0,
				)
			);
		}

		$jahr   = substr( $termin['datum'], 0, 4 );
		$felder = array( 'nummer' => $jahr . '-' . str_pad( (string) $id, 4, '0', STR_PAD_LEFT ) ) + self::referenz_felder( $id, $jahr );
		$wpdb->update( self::tabelle( 'buchungen' ), $felder, array( 'id' => $id ) );
		return $id;
	}

	/** QR-/RF-Referenz für eine Buchung (leer, solange die QR-Rechnung nicht eingerichtet ist). */
	private static function referenz_felder( int $id, string $jahr ): array {
		if ( ! self::rechnung_bereit() ) {
			return array();
		}
		$e         = self::einstellungen();
		$grundlage = $jahr . str_pad( (string) $id, 6, '0', STR_PAD_LEFT );
		return PTBook_QR_Rechnung::ist_qr_iban( $e['iban'] )
			? array( 'referenztyp' => 'QRR', 'referenz' => PTBook_QR_Rechnung::qr_referenz( $grundlage ) )
			: array( 'referenztyp' => 'SCOR', 'referenz' => PTBook_QR_Rechnung::rf_referenz( $grundlage ) );
	}

	public static function status_setzen( int $id, string $status ): void {
		global $wpdb;
		if ( isset( self::STATUS[ $status ] ) ) {
			$wpdb->update( self::tabelle( 'buchungen' ), array( 'status' => $status ), array( 'id' => $id ) );
		}
	}

	/* ---------- Anzeige ---------- */

	public static function datum( string $iso ): string {
		return $iso ? wp_date( 'd.m.Y', strtotime( $iso . ' 12:00:00' ) ) : '';
	}

	public static function wochentag( string $iso ): string {
		return array( 'So', 'Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa' )[ (int) gmdate( 'w', strtotime( $iso . ' 12:00:00' ) ) ];
	}

	public static function zeit( object $b ): string {
		if ( '' === $b->von ) {
			return 'Zeit folgt';
		}
		return $b->von . ( $b->bis ? '–' . $b->bis : '' ) . ' Uhr';
	}

	/** Zusatzangaben (Cap: ausruestung, farbe, video, nummer). */
	public static function extra( object $b ): array {
		$x = json_decode( (string) ( $b->extra ?? '' ), true );
		return is_array( $x ) ? $x : array();
	}

	public static function termin_text( object $b ): string {
		if ( 'cap' === $b->angebot ) {
			$x = self::extra( $b );
			return $b->titel . ( ! empty( $x['farbe'] ) ? ' (' . $x['farbe'] . ')' : '' ) . ', bestellt am ' . self::datum( $b->datum );
		}
		return $b->titel . ', ' . self::wochentag( $b->datum ) . ' ' . self::datum( $b->datum ) . ', ' . self::zeit( $b );
	}

	public static function chf( float $betrag ): string {
		return number_format( $betrag, 2, '.', "'" );
	}

	public static function zahlbar_bis( object $b ): string {
		$e     = self::einstellungen();
		$heute = substr( $b->erstellt, 0, 10 );
		$frist = strtotime( $heute . ' +' . (int) $e['zahlungsfrist'] . ' days' );
		if ( 'cap' !== $b->angebot ) {
			$frist = min( $frist, strtotime( $b->datum ) );
		}
		return gmdate( 'd.m.Y', max( $frist, strtotime( $heute ) ) );
	}

	public static function teilnehmer_text( object $b, object $t ): string {
		$opt = array();
		if ( $t->eigenes_material ) {
			$opt[] = 'see' === $b->angebot ? 'eigenes Board' : 'eigenes Material';
		} elseif ( 'privat' === $b->angebot ) {
			$opt[] = 'Material';
		}
		if ( $t->wetsuit ) {
			$opt[] = 'Neoprenanzug';
		}
		$koerper = '';
		if ( ! empty( $t->alter_jahre ) ) {
			$koerper = ', ' . (int) $t->alter_jahre . ' J., ' . (int) $t->groesse_cm . ' cm, ' . (int) $t->gewicht_kg . ' kg, ' . ( self::GESCHLECHT[ $t->geschlecht ] ?? $t->geschlecht );
		}
		return trim( $t->vorname . ' ' . $t->nachname ) . $koerper . ( $opt ? ' (' . implode( ', ', $opt ) . ')' : '' );
	}

	/* ---------- Rechnung ---------- */

	public static function rechnung_pdf( object $b ): ?string {
		// Buchungen von vor der QR-Einrichtung bekommen die Referenz nachträglich.
		if ( '' === $b->referenz && 'anfrage' !== $b->status && self::rechnung_bereit() ) {
			global $wpdb;
			$felder = self::referenz_felder( (int) $b->id, substr( $b->datum, 0, 4 ) );
			$wpdb->update( self::tabelle( 'buchungen' ), $felder, array( 'id' => (int) $b->id ) );
			foreach ( $felder as $k => $v ) {
				$b->$k = $v;
			}
		}
		if ( ! self::rechnung_bereit() || '' === $b->referenz || 'anfrage' === $b->status ) {
			return null;
		}
		$e      = self::einstellungen();
		$posten = array();
		if ( 'privat' === $b->angebot ) {
			$posten[] = array( 'Privatlektion, 1 Stunde, ' . self::datum( $b->datum ) . ', ' . self::zeit( $b ), (float) $e['privat_preis'] );
		}
		foreach ( self::teilnehmer( (int) $b->id ) as $t ) {
			if ( 'privat' === $b->angebot && (float) $t->betrag <= 0 ) {
				continue;
			}
			$text     = 'privat' === $b->angebot ? 'Weitere Person/Material/Neopren: ' : self::wochentag( $b->datum ) . ' ' . self::datum( $b->datum ) . ' ' . $b->titel . ': ';
			$posten[] = array( $text . self::teilnehmer_text( $b, $t ), (float) $t->betrag );
		}
		$schuldner = null;
		if ( '' !== $b->plz && '' !== $b->ort_kunde ) {
			$schuldner = array(
				'name'    => trim( $b->vorname . ' ' . $b->nachname ),
				'strasse' => $b->strasse,
				'nr'      => '',
				'plz'     => $b->plz,
				'ort'     => $b->ort_kunde,
				'land'    => 'CH',
			);
		}
		$zusatz = array(
			'Gebucht von: ' . trim( $b->vorname . ' ' . $b->nachname ) . ', ' . $b->email,
			'Ort: ' . ( $b->ort ?: 'nach Absprache' ),
			'',
			'Bitte überweise den Betrag mit dem QR-Code unten bis zum ' . self::zahlbar_bis( $b ) . '.',
		);
		if ( '' !== $e['twint'] ) {
			$zusatz[] = 'Oder per TWINT an ' . $e['twint'] . ' (Mitteilung: ' . $b->nummer . ').';
		}
		$zusatz[] = '**Danke und bis bald auf dem Wasser!';

		return PTBook_QR_Rechnung::pdf(
			array(
				'iban'               => $e['iban'],
				'glaeubiger'         => array(
					'name'    => $e['g_name'],
					'strasse' => $e['g_strasse'],
					'nr'      => $e['g_nr'],
					'plz'     => $e['g_plz'],
					'ort'     => $e['g_ort'],
					'land'    => $e['g_land'],
				),
				'betrag'             => (float) $b->betrag,
				'waehrung'           => 'CHF',
				'schuldner'          => $schuldner,
				'referenz_grundlage' => 'QRR' === $b->referenztyp ? substr( $b->referenz, 0, 26 ) : substr( $b->referenz, 4 ),
				'mitteilung'         => 'Buchung ' . $b->nummer . ', ' . $b->titel . ', ' . self::datum( $b->datum ),
				'rechnung_nr'        => $b->nummer,
				'datum'              => self::datum( substr( $b->erstellt, 0, 10 ) ),
				'zahlbar_bis'        => self::zahlbar_bis( $b ),
				'posten'             => $posten,
				'zusatz'             => $zusatz,
			)
		);
	}

	/* ---------- Mails ---------- */

	/** Kartenlink zum Ort: Einstellung je Angebot, beim Workshop 9. Feld der Workshop-Zeile. */
	public static function karte( object $b ): string {
		if ( 'workshop' === $b->angebot ) {
			foreach ( self::workshops() as $w ) {
				if ( $w['datum'] === $b->datum && '' !== $w['karte'] ) {
					return $w['karte'];
				}
			}
			return '';
		}
		return (string) ( self::einstellungen()[ 'karte_' . $b->angebot ] ?? '' );
	}

	/** «Lieber Zeno» / «Liebe Erika»; ohne Angabe «Hallo». */
	public static function anrede( object $b ): string {
		$g = (string) ( $b->geschlecht ?? '' );
		// Fallback: Geschlecht der gleichnamigen Teilnehmerperson bzw. aus dem Konto.
		if ( '' === $g && ! empty( $b->id ) ) {
			foreach ( self::teilnehmer( (int) $b->id ) as $t ) {
				if ( 0 === strcasecmp( trim( $t->vorname ), trim( $b->vorname ) ) && in_array( $t->geschlecht, array( 'm', 'w' ), true ) ) {
					$g = $t->geschlecht;
					break;
				}
			}
		}
		if ( '' === $g && ! empty( $b->user_id ) ) {
			$g = (string) get_user_meta( (int) $b->user_id, 'ptbook_geschlecht', true );
		}
		if ( 'm' === $g ) {
			return 'Lieber ' . $b->vorname;
		}
		if ( 'w' === $g ) {
			return 'Liebe ' . $b->vorname;
		}
		return 'Hallo ' . $b->vorname;
	}

	/** Absender und Reply-To aller Mails. */
	public const ABSENDER = 'zdavatz@gmail.com';

	private static function senden( string $an, string $betreff, string $text, array $kopf = array(), array $anhang = array() ): void {
		$name = static fn(): string => 'Zeno Davatz – Pump Tsüri';
		$von  = static fn(): string => self::ABSENDER;
		// Reply-To immer zdavatz@gmail.com (eigene Reply-To-Köpfe ersetzen).
		$kopf   = array_filter( $kopf, static fn( $h ) => 0 !== stripos( $h, 'Reply-To:' ) );
		$kopf[] = 'Reply-To: Zeno Davatz <' . self::ABSENDER . '>';
		add_filter( 'wp_mail_from_name', $name, 99 );
		add_filter( 'wp_mail_from', $von, 99 );
		add_action( 'phpmailer_init', array( self::class, 'smtp' ), 99 );
		wp_mail( $an, $betreff, $text, $kopf, $anhang );
		remove_action( 'phpmailer_init', array( self::class, 'smtp' ), 99 );
		remove_filter( 'wp_mail_from', $von, 99 );
		remove_filter( 'wp_mail_from_name', $name, 99 );
	}

	/** Versand über Gmail-SMTP (App-Passwort in Option ptbook_smtp_pass), sonst normal über WordPress. */
	public static function smtp( $m ): void {
		$pass = (string) get_option( 'ptbook_smtp_pass' );
		if ( '' === $pass ) {
			return;
		}
		$m->isSMTP();
		$m->Host       = 'smtp.gmail.com';
		$m->Port       = 465;
		$m->SMTPSecure = 'ssl';
		$m->SMTPAuth   = true;
		$m->Username   = self::ABSENDER;
		$m->Password   = $pass;
		$m->Timeout    = 20;
	}

	/** Testmail an den Absender; gibt '' oder die Fehlermeldung zurück. */
	public static function testmail(): string {
		$fehler = '';
		$f      = static function ( $e ) use ( &$fehler ) {
			$fehler = $e->get_error_message();
		};
		add_action( 'wp_mail_failed', $f );
		self::senden( self::ABSENDER, 'Pump Tsüri Book – Testmail', "Testmail vom Buchungs-Plugin.\n\nVersand: " . ( get_option( 'ptbook_smtp_pass' ) ? 'Gmail-SMTP' : 'WordPress' ) . "\n" );
		remove_action( 'wp_mail_failed', $f );
		return $fehler;
	}

	public static function seite_url(): string {
		$id = (int) get_option( 'ptbook_seite' );
		return $id ? (string) get_permalink( $id ) : home_url( '/book/' );
	}

	/** Bestätigung an den Kunden (bei Privatlektion: Eingang der Anfrage) und Meldung an den Admin. */
	public static function mails_senden( int $id, bool $admin = true ): void {
		$b = self::buchung( $id );
		if ( ! $b ) {
			return;
		}
		$e      = self::einstellungen();
		$liste  = '';
		foreach ( self::teilnehmer( $id ) as $t ) {
			$liste .= '- ' . self::teilnehmer_text( $b, $t ) . ( 'privat' === $b->angebot ? '' : ': CHF ' . self::chf( (float) $t->betrag ) ) . "\n";
		}
		$anhang = array();
		$pdf    = self::rechnung_pdf( $b );
		if ( $pdf ) {
			$datei = trailingslashit( get_temp_dir() ) . 'Rechnung_PumpTsueri_' . $b->nummer . '.pdf';
			file_put_contents( $datei, $pdf );
			$anhang[] = $datei;
		}
		$anfrage = 'anfrage' === $b->status;

		$text  = self::anrede( $b ) . "\n\n";
		$text .= $anfrage ? "Danke für deine Anfrage für eine Privatlektion. Wir melden uns so bald wie möglich und bestätigen dir den Termin.\n\n" : "Danke für deine Buchung bei Pump Tsüri!\n\n";
		$text .= 'Buchung: ' . $b->nummer . "\n";
		$text .= 'Termin: ' . self::termin_text( $b ) . "\n";
		if ( 'cap' === $b->angebot ) {
			$x     = self::extra( $b );
			$text .= 'Versand an: ' . trim( $b->vorname . ' ' . $b->nachname ) . ', ' . $b->strasse . ', ' . trim( $b->plz . ' ' . $b->ort_kunde ) . "\n";
			$text .= 'Video: ' . ( $x['video'] ?? '' ) . "\n";
		} else {
			$text .= 'Ort: ' . ( $b->ort ?: 'nach Absprache' ) . "\n";
		}
		$karte = self::karte( $b );
		if ( '' !== $karte ) {
			$text .= 'Karte: ' . $karte . "\n";
		}
		$text .= "Teilnehmer:\n" . $liste;
		$text .= 'Total: CHF ' . self::chf( (float) $b->betrag ) . ( $anfrage ? '' : ', zahlbar bis ' . self::zahlbar_bis( $b ) ) . "\n\n";
		if ( 'indoor' === $b->angebot ) {
			$text .= "Bring Badehose und Handtuch mit. Die Lektion dauert eine Stunde inklusive Umziehen und Duschen; das Wasser ist 30 °C warm.\n\n";
		} elseif ( 'cap' === $b->angebot ) {
			$text .= "Herzliche Gratulation zur erreichten Minute! Sobald die Rechnung bezahlt ist, lege ich dir die Cap auf die Post.\n\n";
		} elseif ( 'see' === $b->angebot ) {
			$text .= "Die Lektion auf dem See dauert 2 Stunden. Bei Sturm oder Gewitter verschieben wir – du hörst rechtzeitig von uns.\n\n";
		}
		if ( ! $anfrage ) {
			$text .= $pdf ? "Die Rechnung mit QR-Code liegt bei.\n\n" : "Die Rechnung senden wir dir separat.\n\n";
		}
		$wa = (string) ( $e[ 'wa_' . $b->angebot ] ?? '' );
		if ( ! $anfrage && '' !== $wa ) {
			$text .= 'workshop' === $b->angebot ? "Bitte tritt noch der WhatsApp-Gruppe bei:\n" : "Bitte tritt noch unserer WhatsApp-Gruppe bei – dort laufen alle Infos zu den Lektionen:\n";
			$text .= $wa . "\n\n";
		}
		$text .= 'Deine Buchungen siehst du unter ' . self::seite_url() . " (Anmeldung mit deiner E-Mail-Adresse).\n\n";
		$text .= "Gruss\nZeno\nPump Tsüri – " . home_url( '/' ) . "\n";
		$betreff = ( $anfrage ? 'Deine Anfrage ' : 'Deine Buchung ' ) . $b->nummer . ' – ' . $b->titel . ' ' . self::datum( $b->datum );
		$kopf    = $e['admin_email'] ? array( 'Reply-To: Pump Tsüri <' . $e['admin_email'] . '>' ) : array();
		self::senden( $b->email, $betreff, $text, $kopf, $anhang );

		if ( $admin && $e['admin_email'] ) {
			$adm  = ( $anfrage ? 'Neue Anfrage ' : 'Neue Buchung ' ) . $b->nummer . "\n\n";
			$adm .= self::termin_text( $b ) . ', CHF ' . self::chf( (float) $b->betrag ) . "\n";
			$adm .= 'Gebucht von: ' . $b->vorname . ' ' . $b->nachname . ', ' . $b->email . ', ' . $b->mobile . "\n";
			foreach ( self::extra( $b ) as $xk => $xv ) {
				$adm .= ucfirst( $xk ) . ': ' . $xv . "\n";
			}
			if ( $b->plz ) {
				$adm .= trim( $b->strasse ) . ', ' . trim( $b->plz . ' ' . $b->ort_kunde ) . "\n";
			}
			$adm .= "\nTeilnehmer:\n" . $liste;
			if ( $b->bemerkung ) {
				$adm .= "\nBemerkung: " . $b->bemerkung . "\n";
			}
			$adm .= "\n" . admin_url( 'admin.php?page=ptbook-buchungen' ) . "\n";
			self::senden( $e['admin_email'], ( $anfrage ? 'Anfrage ' : 'Buchung ' ) . $b->nummer . ' – ' . $b->titel . ' ' . self::datum( $b->datum ), $adm, array( 'Reply-To: ' . $b->email ), $anhang );
		}
		foreach ( $anhang as $datei ) {
			wp_delete_file( $datei );
		}
	}
}
