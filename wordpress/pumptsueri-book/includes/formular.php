<?php
/*
 * Buchungsformular (Kurzcode [pumptsueri_book]): Angebot, Termin, Teilnehmer
 * mit Optionen, Kontakt, Bestätigung und Rechnungs-PDF.
 *
 * Copyright (C) 2026 Zeno Davatz
 * Lizenz: GPL-3.0-or-later
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

final class PTBook_Formular {

	private static array $fehler = array();

	public static function init(): void {
		add_shortcode( 'pumptsueri_book', array( self::class, 'anzeigen' ) );
		add_action( 'template_redirect', array( self::class, 'verarbeiten' ) );
		add_action( 'init', array( self::class, 'skripte_registrieren' ) ); // Block-Themes rendern den Kurzcode vor wp_enqueue_scripts
		add_filter( 'show_admin_bar', static fn( $zeigen ) => $zeigen && current_user_can( 'edit_posts' ) );
	}

	public const PROFILFELDER = array( 'geschlecht', 'mobile', 'strasse', 'plz', 'ort' );

	public static function profil( int $user_id ): array {
		$u = get_userdata( $user_id );
		$p = array(
			'vorname'  => $u ? $u->first_name : '',
			'nachname' => $u ? $u->last_name : '',
			'email'    => $u ? $u->user_email : '',
		);
		foreach ( self::PROFILFELDER as $f ) {
			$p[ $f ] = (string) get_user_meta( $user_id, 'ptbook_' . $f, true );
		}
		return $p;
	}

	private static function profil_speichern( int $user_id, array $k ): void {
		wp_update_user(
			array(
				'ID'           => $user_id,
				'first_name'   => $k['vorname'],
				'last_name'    => $k['nachname'],
				'display_name' => trim( $k['vorname'] . ' ' . $k['nachname'] ),
			)
		);
		foreach ( self::PROFILFELDER as $f ) {
			update_user_meta( $user_id, 'ptbook_' . $f, $k[ $f ] );
		}
	}

	private static function anmelden(): void {
		if ( ! wp_verify_nonce( $_POST['_ptbook'] ?? '', 'ptbook_anmelden' ) ) {
			self::$fehler[] = 'Die Seite war zu lange offen. Bitte nochmals versuchen.';
			return;
		}
		$user = wp_signon(
			array(
				'user_login'    => self::feld( 'login_email' ),
				'user_password' => (string) wp_unslash( $_POST['login_passwort'] ?? '' ),
				'remember'      => true,
			),
			is_ssl()
		);
		if ( is_wp_error( $user ) ) {
			self::$fehler[] = 'E-Mail-Adresse oder Passwort stimmen nicht.';
			return;
		}
		wp_safe_redirect( PTBook_Daten::seite_url() );
		exit;
	}

	public static function skripte_registrieren(): void {
		wp_register_style( 'ptbook', PTBOOK_URL . 'assets/book.css', array(), PTBOOK_VERSION );
		wp_register_script( 'ptbook', PTBOOK_URL . 'assets/book.js', array(), PTBOOK_VERSION, true );
	}

	/* ---------- Verarbeitung (vor jeder Ausgabe) ---------- */

	public static function verarbeiten(): void {
		if ( isset( $_GET['ptbook_pdf'] ) ) {
			self::pdf_ausliefern( absint( $_GET['ptbook_pdf'] ), sanitize_text_field( wp_unslash( $_GET['t'] ?? '' ) ) );
		}
		if ( ! is_singular() ) {
			return;
		}
		$post = get_post();
		if ( ! $post || ! has_shortcode( $post->post_content, 'pumptsueri_book' ) ) {
			return;
		}
		// Seite nie zwischenspeichern (freie Plätze, Nonces).
		if ( ! defined( 'DONOTCACHEPAGE' ) ) {
			define( 'DONOTCACHEPAGE', true );
		}
		nocache_headers();
		if ( (int) get_option( 'ptbook_seite' ) !== $post->ID ) {
			update_option( 'ptbook_seite', $post->ID );
		}
		$aktion = 'POST' === ( $_SERVER['REQUEST_METHOD'] ?? '' ) ? sanitize_key( wp_unslash( $_POST['ptbook_aktion'] ?? '' ) ) : '';
		if ( 'buchen' === $aktion ) {
			self::buchen();
		} elseif ( 'anmelden' === $aktion ) {
			self::anmelden();
		}
	}

	private static function feld( string $name ): string {
		return isset( $_POST[ $name ] ) ? trim( sanitize_text_field( wp_unslash( $_POST[ $name ] ) ) ) : '';
	}

	private static function buchen(): void {
		$f = &self::$fehler;
		if ( ! wp_verify_nonce( $_POST['_ptbook'] ?? '', 'ptbook_buchen' ) ) {
			$f[] = 'Die Seite war zu lange offen. Bitte nochmals senden.';
			return;
		}
		if ( '' !== self::feld( 'ptbook_website' ) ) {
			$f[] = 'Die Buchung konnte nicht verarbeitet werden.';
			return;
		}
		$e       = PTBook_Daten::einstellungen();
		$angebot = sanitize_key( self::feld( 'angebot' ) );
		if ( ! isset( PTBook_Daten::ANGEBOTE[ $angebot ] ) ) {
			$f[] = 'Bitte wähle ein Angebot.';
			return;
		}

		// Termin.
		$termin = null;
		if ( 'privat' === $angebot ) {
			$datum  = self::feld( 'privat_datum' );
			$von    = self::feld( 'privat_zeit' );
			$zeiten = array_map( 'trim', explode( ',', (string) $e['privat_zeiten'] ) );
			if ( ! PTBook_Daten::datum_gueltig( $datum ) || ! in_array( $von, $zeiten, true ) || ! PTBook_Daten::noch_buchbar( $datum, $von ) ) {
				$f[] = 'Bitte wähle für die Privatlektion ein Datum in der Zukunft und eine Zeit.';
			} else {
				$termin = array(
					'angebot' => 'privat',
					'datum'   => $datum,
					'von'     => $von,
					'bis'     => gmdate( 'H:i', strtotime( '2000-01-01 ' . $von . ':00 +1 hour' ) ),
					'titel'   => PTBook_Daten::ANGEBOTE['privat'],
					'ort'     => self::feld( 'privat_ort' ) === 'indoor' ? $e['indoor_ort'] : ( self::feld( 'privat_ort' ) === 'see' ? $e['see_ort'] : '' ),
					'frei'    => (int) $e['privat_max'],
				);
			}
		} elseif ( 'cap' === $angebot ) {
			$termin = array(
				'angebot' => 'cap',
				'datum'   => current_time( 'Y-m-d' ),
				'von'     => '',
				'bis'     => '',
				'titel'   => PTBook_Daten::ANGEBOTE['cap'],
				'ort'     => '',
				'frei'    => 1,
			);
		} else {
			$termin = PTBook_Daten::termin( $angebot, self::feld( 'datum_' . $angebot ) );
			if ( ! $termin ) {
				$f[] = 'Bitte wähle einen Termin.';
			}
		}

		// Teilnehmer.
		$teilnehmer = array();
		$roh        = isset( $_POST['tn'] ) && is_array( $_POST['tn'] ) ? wp_unslash( $_POST['tn'] ) : array(); // phpcs:ignore WordPress.Security.ValidatedSanitizedInput
		if ( 'cap' === $angebot ) {
			$roh = array( array( 'vorname' => self::feld( 'vorname' ), 'nachname' => self::feld( 'nachname' ) ) ); // Cap: nur die bestellende Person
		}
		foreach ( array_slice( array_values( $roh ), 0, 20 ) as $t ) {
			$vn = trim( sanitize_text_field( $t['vorname'] ?? '' ) );
			$nn = trim( sanitize_text_field( $t['nachname'] ?? '' ) );
			if ( '' === $vn && '' === $nn ) {
				continue;
			}
			if ( '' === $vn || '' === $nn ) {
				$f[] = 'Bitte Vor- und Nachnamen aller Teilnehmer angeben.';
				continue;
			}
			$koerper = array();
			if ( in_array( $angebot, PTBook_Daten::KOERPERDATEN, true ) ) {
				$koerper = array(
					'alter'      => absint( $t['alter'] ?? 0 ),
					'groesse'    => absint( $t['groesse'] ?? 0 ),
					'gewicht'    => absint( $t['gewicht'] ?? 0 ),
					'geschlecht' => sanitize_key( $t['geschlecht'] ?? '' ),
				);
				if ( $koerper['alter'] < 4 || $koerper['alter'] > 99 ) {
					$f[] = $vn . ': bitte das Alter angeben (Jahre).';
				}
				if ( $koerper['groesse'] < 80 || $koerper['groesse'] > 230 ) {
					$f[] = $vn . ': bitte die Grösse in cm angeben.';
				}
				if ( $koerper['gewicht'] < 15 || $koerper['gewicht'] > 200 ) {
					$f[] = $vn . ': bitte das Gewicht in kg angeben.';
				}
				if ( ! isset( PTBook_Daten::GESCHLECHT[ $koerper['geschlecht'] ] ) ) {
					$f[] = $vn . ': bitte das Geschlecht angeben.';
				}
			}
			$teilnehmer[] = $koerper + array(
				'vorname'          => $vn,
				'nachname'         => $nn,
				'eigenes_material' => in_array( $angebot, array( 'indoor', 'see', 'privat' ), true ) && ! empty( $t['eigen'] ),
				'wetsuit'          => in_array( $angebot, array( 'see', 'privat' ), true ) && ! empty( $t['wetsuit'] ),
			);
		}
		if ( ! $teilnehmer ) {
			$f[] = 'Bitte mindestens eine teilnehmende Person angeben.';
		}
		if ( $termin && count( $teilnehmer ) > (int) $termin['frei'] ) {
			$f[] = 'privat' === $angebot
				? 'Eine Privatlektion ist für höchstens ' . (int) $termin['frei'] . ' Personen.'
				: 'Für diesen Termin sind nur noch ' . (int) $termin['frei'] . ' Plätze frei.';
		}

		// Kontakt.
		$k = array( 'bemerkung' => sanitize_textarea_field( wp_unslash( $_POST['bemerkung'] ?? '' ) ) );
		foreach ( array( 'vorname', 'nachname', 'mobile', 'strasse', 'plz', 'ort' ) as $n ) {
			$k[ $n ] = self::feld( $n );
		}
		$k['geschlecht'] = sanitize_key( self::feld( 'geschlecht' ) );
		if ( ! in_array( $k['geschlecht'], array( 'w', 'm' ), true ) ) {
			$f[] = 'Bitte die Anrede wählen.';
		}
		$eingeloggt = is_user_logged_in();
		$k['email'] = $eingeloggt ? wp_get_current_user()->user_email : sanitize_email( self::feld( 'email' ) );
		$passwort   = (string) wp_unslash( $_POST['passwort'] ?? '' );
		if ( ! $eingeloggt ) {
			if ( strlen( $passwort ) < 8 ) {
				$f[] = 'Bitte ein Passwort mit mindestens 8 Zeichen wählen (für dein Konto).';
			}
			if ( is_email( $k['email'] ) && email_exists( $k['email'] ) ) {
				$f[] = 'Zu dieser E-Mail-Adresse gibt es schon ein Konto. Bitte melde dich oben an (oder «Passwort vergessen»).';
			}
		}
		foreach ( array( 'vorname' => 'Vorname', 'nachname' => 'Nachname', 'mobile' => 'Mobile' ) as $n => $label ) {
			if ( '' === $k[ $n ] ) {
				$f[] = $label . ' fehlt.';
			}
		}
		if ( ! is_email( $k['email'] ) ) {
			$f[] = 'Bitte eine gültige E-Mail-Adresse angeben.';
		}
		if ( '' !== $k['mobile'] && ! preg_match( '/^\+?[0-9 ()\/.-]{7,20}$/', $k['mobile'] ) ) {
			$f[] = 'Die Mobilnummer ist ungültig.';
		}
		if ( 'cap' === $angebot ) {
			$farben     = array_map( 'trim', explode( ',', (string) $e['cap_farben'] ) );
			$k['extra'] = array(
				'ausruestung' => self::feld( 'cap_ausruestung' ),
				'farbe'       => self::feld( 'cap_farbe' ),
				'video'       => esc_url_raw( self::feld( 'cap_video' ) ),
				'nummer'      => self::feld( 'cap_nummer' ),
			);
			if ( '' === $k['strasse'] || '' === $k['plz'] || '' === $k['ort'] ) {
				$f[] = 'Für den Versand der Cap brauchen wir Strasse, PLZ und Ort.';
			}
			if ( '' === $k['extra']['ausruestung'] ) {
				$f[] = 'Bitte die Ausrüstung angeben (Board, Mast, Frontflügel, Stabilizer, Winkel).';
			}
			if ( ! in_array( $k['extra']['farbe'], $farben, true ) ) {
				$f[] = 'Bitte die Farbe der Cap wählen.';
			}
			if ( ! preg_match( '#^https?://#', $k['extra']['video'] ) ) {
				$f[] = 'Bitte den Link zum Video (mindestens 1 Minute pumpen) angeben.';
			}
			if ( empty( $_POST['cap_zustimmung'] ) ) {
				$f[] = 'Bitte bestätige, dass Wake Thief deinen Clip und Namen verwenden darf.';
			}
		}
		if ( ( '' === $k['plz'] ) !== ( '' === $k['ort'] ) ) {
			$f[] = 'Bitte PLZ und Ort zusammen angeben (oder beides leer lassen).';
		}
		if ( empty( $_POST['bedingungen'] ) ) {
			$f[] = 'Bitte bestätige die Bedingungen.';
		}
		if ( $f ) {
			return;
		}

		// Konto anlegen (E-Mail = Benutzername) bzw. Angaben im Konto nachführen.
		if ( $eingeloggt ) {
			$user_id = get_current_user_id();
		} else {
			$user_id = wp_insert_user(
				array(
					'user_login' => $k['email'],
					'user_email' => $k['email'],
					'user_pass'  => $passwort,
					'role'       => get_option( 'default_role' ) ?: 'subscriber',
				)
			);
			if ( is_wp_error( $user_id ) ) {
				$f[] = 'Das Konto konnte nicht angelegt werden: ' . $user_id->get_error_message();
				return;
			}
			wp_set_current_user( $user_id );
			wp_set_auth_cookie( $user_id, true, is_ssl() );
		}
		self::profil_speichern( (int) $user_id, $k );
		$k['user_id'] = (int) $user_id;

		$id = PTBook_Daten::buchung_anlegen( $termin, $k, $teilnehmer );
		if ( is_wp_error( $id ) ) {
			$f[] = $id->get_error_message();
			return;
		}
		PTBook_Daten::mails_senden( $id );
		$b = PTBook_Daten::buchung( $id );
		wp_safe_redirect( add_query_arg( array( 'ptbook_buchung' => $id, 't' => $b->token ), PTBook_Daten::seite_url() ) );
		exit;
	}

	private static function pdf_ausliefern( int $id, string $token ): void {
		$b = PTBook_Daten::buchung( $id );
		if ( ! $b || ( ! hash_equals( $b->token, $token ) && ( ! $b->user_id || (int) $b->user_id !== get_current_user_id() ) && ! current_user_can( 'manage_options' ) ) ) {
			wp_die( 'Keine Berechtigung.', '', array( 'response' => 403 ) );
		}
		$pdf = PTBook_Daten::rechnung_pdf( $b );
		if ( ! $pdf ) {
			wp_die( 'Für diese Buchung gibt es keine Rechnung.', '', array( 'response' => 404 ) );
		}
		nocache_headers();
		header( 'Content-Type: application/pdf' );
		header( 'Content-Disposition: inline; filename="Rechnung_PumpTsueri_' . $b->nummer . '.pdf"' );
		header( 'Content-Length: ' . strlen( $pdf ) );
		echo $pdf; // phpcs:ignore WordPress.Security.EscapeOutput
		exit;
	}

	public static function pdf_url( object $b ): string {
		return add_query_arg( array( 'ptbook_pdf' => $b->id, 't' => $b->token ), home_url( '/' ) );
	}

	/* ---------- Ausgabe ---------- */

	private static function alt( string $name, string $vorgabe = '' ): string {
		return isset( $_POST[ $name ] ) ? sanitize_text_field( wp_unslash( $_POST[ $name ] ) ) : $vorgabe;
	}

	public static function anzeigen(): string {
		wp_enqueue_style( 'ptbook' );
		wp_enqueue_script( 'ptbook' );
		ob_start();
		echo '<div class="ptbook">';

		// Bestätigung nach dem Senden.
		if ( isset( $_GET['ptbook_buchung'] ) ) {
			$b = PTBook_Daten::buchung( absint( $_GET['ptbook_buchung'] ) );
			if ( $b && hash_equals( $b->token, sanitize_text_field( wp_unslash( $_GET['t'] ?? '' ) ) ) ) {
				self::bestaetigung( $b );
				echo '<p><a href="' . esc_url( PTBook_Daten::seite_url() ) . '">Weitere Buchung</a></p></div>';
				return (string) ob_get_clean();
			}
		}

		if ( self::$fehler ) {
			echo '<div class="ptbook-fehler"><strong>Bitte prüfen:</strong><ul>';
			foreach ( array_unique( self::$fehler ) as $m ) {
				echo '<li>' . esc_html( $m ) . '</li>';
			}
			echo '</ul></div>';
		}
		if ( is_user_logged_in() ) {
			$u = wp_get_current_user();
			echo '<p class="ptbook-konto">Angemeldet als <strong>' . esc_html( $u->user_email ) . '</strong> · <a href="#ptbook-meine">Meine Buchungen</a> · <a href="' . esc_url( wp_logout_url( PTBook_Daten::seite_url() ) ) . '">Abmelden</a></p>';
		} else {
			self::anmeldeformular();
		}
		self::formular();
		if ( is_user_logged_in() ) {
			self::meine_buchungen();
		}
		echo '</div>';
		return (string) ob_get_clean();
	}

	private static function anmeldeformular(): void {
		$offen = 'anmelden' === sanitize_key( wp_unslash( $_POST['ptbook_aktion'] ?? '' ) );
		echo '<details class="ptbook-anmelden"' . ( $offen ? ' open' : '' ) . '><summary>Schon gebucht? Hier anmelden</summary><form method="post">';
		wp_nonce_field( 'ptbook_anmelden', '_ptbook' );
		echo '<input type="hidden" name="ptbook_aktion" value="anmelden">';
		echo '<p><label>E-Mail<input type="email" name="login_email" autocomplete="username" value="' . esc_attr( self::alt( 'login_email' ) ) . '"></label></p>';
		echo '<p><label>Passwort<input type="password" name="login_passwort" autocomplete="current-password"></label></p>';
		echo '<p><button type="submit">Anmelden</button> <a class="ptbook-klein" href="' . esc_url( wp_lostpassword_url( PTBook_Daten::seite_url() ) ) . '">Passwort vergessen?</a></p></form>';
		echo '<p class="ptbook-klein">Neu hier? Einfach unten buchen – dabei legst du dein Konto an.</p></details>';
	}

	private static function meine_buchungen(): void {
		global $wpdb;
		$liste = $wpdb->get_results(
			$wpdb->prepare( 'SELECT * FROM ' . PTBook_Daten::tabelle( 'buchungen' ) . ' WHERE user_id = %d ORDER BY datum DESC, von DESC LIMIT 50', get_current_user_id() )
		);
		echo '<h3 id="ptbook-meine">Meine Buchungen</h3>';
		if ( ! $liste ) {
			echo '<p class="ptbook-klein">Noch keine Buchungen.</p>';
			return;
		}
		echo '<table class="ptbook-tabelle"><thead><tr><th>Nr.</th><th>Termin</th><th>Teilnehmer</th><th>Betrag</th><th>Status</th><th></th></tr></thead><tbody>';
		foreach ( (array) $liste as $b ) {
			$namen = array_map( static fn( $t ) => trim( $t->vorname . ' ' . $t->nachname ), PTBook_Daten::teilnehmer( (int) $b->id ) );
			echo '<tr><td>' . esc_html( $b->nummer ) . '</td><td>' . esc_html( PTBook_Daten::termin_text( $b ) ) . '</td><td>' . esc_html( implode( ', ', $namen ) ) . '</td>';
			echo '<td>CHF ' . esc_html( PTBook_Daten::chf( (float) $b->betrag ) ) . '</td><td>' . esc_html( PTBook_Daten::STATUS[ $b->status ] ?? $b->status ) . '</td><td>';
			if ( '' !== $b->referenz && ! in_array( $b->status, array( 'storniert', 'anfrage' ), true ) && PTBook_Daten::rechnung_bereit() ) {
				echo '<a href="' . esc_url( self::pdf_url( $b ) ) . '" target="_blank">Rechnung</a>';
			}
			echo '</td></tr>';
		}
		echo '</tbody></table>';
	}

	private static function termin_label( array $t ): string {
		$zeit = $t['von'] ? $t['von'] . ( $t['bis'] ? '–' . $t['bis'] : '' ) : 'Zeit folgt';
		$frei = $t['frei'] > 0 ? $t['frei'] . ( 1 === $t['frei'] ? ' Platz frei' : ' Plätze frei' ) : 'ausgebucht';
		$titel = 'workshop' === $t['angebot'] ? $t['titel'] . ', CHF ' . PTBook_Daten::chf( $t['preis'] ) . ' – ' : '';
		return $titel . PTBook_Daten::wochentag( $t['datum'] ) . ' ' . PTBook_Daten::datum( $t['datum'] ) . ', ' . $zeit . ' (' . $frei . ')';
	}

	private static function formular(): void {
		$e   = PTBook_Daten::einstellungen();
		$vor = sanitize_key( $_GET['angebot'] ?? '' ); // ?angebot=indoor|see|workshop|privat wählt vor
		$gew = self::alt( 'angebot', isset( PTBook_Daten::ANGEBOTE[ $vor ] ) ? $vor : '' );

		$termine = array();
		foreach ( array( 'indoor', 'see', 'workshop' ) as $a ) {
			$termine[ $a ] = PTBook_Daten::termine( $a );
		}
		$beschreibung = array(
			'indoor'   => 'Im warmen Pool der SSA Riedtli, Zürich – freitags ' . $e['indoor_von'] . '–' . $e['indoor_bis'] . ' Uhr, eine Stunde inklusive Umziehen und Duschen, Wasser 30 °C. CHF ' . (int) $e['indoor_preis'] . ' mit unserem Material, CHF ' . (int) $e['indoor_preis_eigen'] . ' mit eigenem Material. Keine Lektionen in den Zürcher Schulferien.',
			'see'      => 'Auf dem Zürichsee (' . $e['see_ort'] . '), Donnerstag bis Sonntag ' . $e['see_von'] . '–' . $e['see_bis'] . ' Uhr, 2 Stunden, höchstens ' . (int) $e['see_plaetze'] . ' Personen. CHF ' . (int) $e['see_preis'] . ' inklusive Board und Foil, Neoprenanzug + CHF ' . (int) $e['see_wetsuit'] . ', mit eigenem Board − CHF ' . (int) $e['see_eigenes_board'] . '.',
			'workshop' => 'Builder Workshops an einzelnen Samstagen – Preis je Person beim Termin.',
			'cap'      => 'Du pumpst länger als 1 Minute? Dann bekommst du die offizielle WakeThief Cap (WakeThief Challenge) – Unkostenbeitrag CHF ' . (int) $e['cap_preis'] . '.- inklusive Versand. Mit Video-Link bestellen.',
			'privat'   => 'Eine Stunde nur für dich oder deine Gruppe (bis ' . (int) $e['privat_max'] . ' Personen): CHF ' . (int) $e['privat_preis'] . ', jede weitere Person + CHF ' . (int) $e['privat_weitere'] . ', Material + CHF ' . (int) $e['privat_material'] . ' und Neoprenanzug + CHF ' . (int) $e['privat_wetsuit'] . ' je Person. Wir bestätigen den Termin persönlich.',
		);

		$daten = array(
			'preise'  => array(
				'indoor_preis'       => (float) $e['indoor_preis'],
				'indoor_preis_eigen' => (float) $e['indoor_preis_eigen'],
				'see_preis'          => (float) $e['see_preis'],
				'see_wetsuit'        => (float) $e['see_wetsuit'],
				'see_eigenes_board'  => (float) $e['see_eigenes_board'],
				'privat_preis'       => (float) $e['privat_preis'],
				'privat_material'    => (float) $e['privat_material'],
				'privat_weitere'     => (float) $e['privat_weitere'],
				'privat_wetsuit'     => (float) $e['privat_wetsuit'],
				'cap_preis'          => (float) $e['cap_preis'],
			),
			'termine' => array_map(
				static fn( $liste ) => array_map( static fn( $t ) => array( 'datum' => $t['datum'], 'frei' => $t['frei'], 'preis' => $t['preis'] ), $liste ),
				$termine
			),
			'privat_max' => (int) $e['privat_max'],
		);
		wp_add_inline_script( 'ptbook', 'window.ptbookDaten = ' . wp_json_encode( $daten ) . ';', 'before' );

		echo '<form method="post" class="ptbook-form" novalidate>';
		wp_nonce_field( 'ptbook_buchen', '_ptbook' );
		echo '<input type="hidden" name="ptbook_aktion" value="buchen">';
		echo '<p class="ptbook-honig"><label>Website <input type="text" name="ptbook_website" tabindex="-1" autocomplete="off"></label></p>';

		// 1. Angebot.
		echo '<fieldset><legend>1. Was möchtest du buchen?</legend>';
		echo '<p><select name="angebot" class="ptbook-angebot-wahl"><option value="">– bitte wählen –</option>';
		foreach ( PTBook_Daten::ANGEBOTE as $a => $label ) {
			$leer = ! in_array( $a, array( 'privat', 'cap' ), true ) && ! $termine[ $a ];
			echo '<option value="' . esc_attr( $a ) . '"' . selected( $gew, $a, false ) . disabled( $leer, true, false ) . '>' . esc_html( $label . ( $leer ? ' (zurzeit keine Termine)' : '' ) ) . '</option>';
		}
		echo '</select></p>';
		foreach ( PTBook_Daten::ANGEBOTE as $a => $label ) {
			$mehr = '';
			if ( '' !== (string) ( $e[ 'info_' . $a ] ?? '' ) ) {
				$mehr .= '<br><a href="' . esc_url( $e[ 'info_' . $a ] ) . '" target="_blank" rel="noopener">Alle Infos im Blog</a>';
			}
			if ( 'workshop' === $a ) {
				foreach ( $termine['workshop'] as $t ) {
					if ( $t['link'] ) {
						$mehr .= '<br><a href="' . esc_url( $t['link'] ) . '" target="_blank" rel="noopener">' . esc_html( PTBook_Daten::datum( $t['datum'] ) . ' ' . $t['titel'] ) . ' – alle Infos</a>';
					}
				}
			}
			$text = esc_html( $beschreibung[ $a ] );
			if ( 'indoor' === $a && '' !== (string) $e['karte_indoor'] ) {
				$text = str_replace( esc_html( 'Pool der SSA Riedtli, Zürich' ), '<a href="' . esc_url( $e['karte_indoor'] ) . '" target="_blank" rel="noopener">' . esc_html( 'Pool der SSA Riedtli, Zürich' ) . '</a>', $text );
			}
			if ( 'see' === $a && '' !== (string) $e['karte_see'] && '' !== (string) $e['see_ort'] ) {
				$text = str_replace( esc_html( $e['see_ort'] ), '<a href="' . esc_url( $e['karte_see'] ) . '" target="_blank" rel="noopener">' . esc_html( $e['see_ort'] ) . '</a>', $text );
			}
			echo '<p class="ptbook-beschreibung" data-angebot="' . esc_attr( $a ) . '"' . ( $gew === $a ? '' : ' hidden' ) . '>' . $text . $mehr . '</p>'; // phpcs:ignore -- $text ist escaped
		}
		echo '</fieldset>';

		// 2. Termin.
		echo '<fieldset><legend>2. Termin / Angaben</legend>';
		echo '<p class="ptbook-hinweis-wahl">Bitte zuerst oben ein Angebot wählen.</p>';
		foreach ( array( 'indoor', 'see', 'workshop' ) as $a ) {
			echo '<div class="ptbook-teil" data-angebot="' . esc_attr( $a ) . '"><p><label>Datum<select name="datum_' . esc_attr( $a ) . '"><option value="">– bitte wählen –</option>';
			$alt_d = self::alt( 'datum_' . $a );
			foreach ( $termine[ $a ] as $t ) {
				echo '<option value="' . esc_attr( $t['datum'] ) . '"' . selected( $alt_d, $t['datum'], false ) . disabled( $t['frei'] <= 0, true, false ) . '>' . esc_html( self::termin_label( $t ) ) . '</option>';
			}
			echo '</select></label></p>';
			if ( 'workshop' === $a ) {
				foreach ( $termine[ $a ] as $t ) {
					if ( $t['link'] || $t['ort'] ) {
						echo '<p class="ptbook-klein">' . esc_html( PTBook_Daten::datum( $t['datum'] ) . ' ' . $t['titel'] . ( $t['ort'] ? ', ' . $t['ort'] : '' ) ) . ( $t['link'] ? ' – <a href="' . esc_url( $t['link'] ) . '" target="_blank" rel="noopener">Details</a>' : '' ) . '</p>';
					}
				}
			}
			echo '</div>';
		}
		$morgen = gmdate( 'Y-m-d', strtotime( current_time( 'Y-m-d' ) . ' +1 day' ) );
		echo '<div class="ptbook-teil" data-angebot="privat"><div class="ptbook-zeile"><p><label>Wunschdatum<input type="date" name="privat_datum" min="' . esc_attr( $morgen ) . '" value="' . esc_attr( self::alt( 'privat_datum' ) ) . '"></label></p>';
		echo '<p><label>Zeit<select name="privat_zeit"><option value="">–</option>';
		foreach ( array_map( 'trim', explode( ',', (string) $e['privat_zeiten'] ) ) as $z ) {
			echo '<option' . selected( self::alt( 'privat_zeit' ), $z, false ) . '>' . esc_html( $z ) . '</option>';
		}
		echo '</select></label></p><p><label>Wo?<select name="privat_ort">';
		foreach ( array( 'see' => 'Auf dem See', 'indoor' => 'Indoor im Pool', '' => 'egal / nach Absprache' ) as $v => $l ) {
			echo '<option value="' . esc_attr( $v ) . '"' . selected( self::alt( 'privat_ort', 'see' ), $v, false ) . '>' . esc_html( $l ) . '</option>';
		}
		echo '</select></label></p></div></div>';
		echo '<div class="ptbook-teil" data-angebot="cap">';
		echo '<p class="ptbook-klein">Die Cap geht an die bestellende Person (Kontakt unten); die Adresse ist für den Versand Pflicht. <a href="https://pump.zuerich/challenge/" target="_blank" rel="noopener">Zur Challenge</a></p>';
		echo '<p><label>Ausrüstung * (Board, Mastlänge, Frontflügel, Stabilizer, Winkeladapter)<input type="text" name="cap_ausruestung" value="' . esc_attr( self::alt( 'cap_ausruestung' ) ) . '"></label></p>';
		echo '<div class="ptbook-zeile"><p><label>Farbe der Cap *<select name="cap_farbe"><option value="">–</option>';
		foreach ( array_map( 'trim', explode( ',', (string) $e['cap_farben'] ) ) as $fa ) {
			echo '<option' . selected( self::alt( 'cap_farbe' ), $fa, false ) . '>' . esc_html( $fa ) . '</option>';
		}
		echo '</select></label></p><p><label>Nummer auf der Cap (freiwillig)<input type="text" name="cap_nummer" maxlength="10" value="' . esc_attr( self::alt( 'cap_nummer' ) ) . '"></label></p></div>';
		echo '<p><label>Link zum Video * (mindestens 1 Minute pumpen)<input type="url" name="cap_video" placeholder="https://…" value="' . esc_attr( self::alt( 'cap_video' ) ) . '"></label></p>';
		echo '<p><label class="ptbook-check"><input type="checkbox" name="cap_zustimmung" value="1"' . checked( ! empty( $_POST['cap_zustimmung'] ), true, false ) . '> <span>Mit der Cap erlaube ich Wake Thief, meinen Clip und Namen in Videos und auf Social Media zu verwenden. *</span></label></p>';
		echo '</div>';
		echo '</fieldset>';

		// 3. Teilnehmer.
		echo '<fieldset class="ptbook-tn-feld"><legend>3. Teilnehmer</legend><div class="ptbook-tn-liste">';
		$alt_tn = isset( $_POST['tn'] ) && is_array( $_POST['tn'] ) ? wp_unslash( $_POST['tn'] ) : array( array() ); // phpcs:ignore
		foreach ( array_values( $alt_tn ) as $i => $t ) {
			self::tn_zeile( (string) $i, (array) $t );
		}
		echo '</div><template id="ptbook-tn-vorlage">';
		self::tn_zeile( '__i__', array() );
		echo '</template><p><button type="button" class="ptbook-plus">+ weitere Person</button></p>';
		echo '<p class="ptbook-preis">Total: CHF <span class="ptbook-total">–</span></p></fieldset>';

		// 4. Kontakt.
		$pr  = is_user_logged_in() ? self::profil( get_current_user_id() ) : array();
		$v   = static fn( string $n ): string => self::alt( $n, (string) ( $pr[ $n ] ?? '' ) );
		echo '<fieldset><legend>4. Kontakt</legend><div class="ptbook-zeile">';
		echo '<p class="ptbook-schmal"><label>Anrede *<select name="geschlecht" required><option value="">–</option>';
		foreach ( array( 'w' => 'Frau', 'm' => 'Herr' ) as $kg => $lg ) {
			echo '<option value="' . esc_attr( $kg ) . '"' . selected( $v( 'geschlecht' ), $kg, false ) . '>' . esc_html( $lg ) . '</option>';
		}
		echo '</select></label></p>';
		echo '<p><label>Vorname *<input type="text" name="vorname" required autocomplete="given-name" value="' . esc_attr( $v( 'vorname' ) ) . '"></label></p>';
		echo '<p><label>Nachname *<input type="text" name="nachname" required autocomplete="family-name" value="' . esc_attr( $v( 'nachname' ) ) . '"></label></p></div><div class="ptbook-zeile">';
		if ( is_user_logged_in() ) {
			echo '<p><label>E-Mail<input type="email" value="' . esc_attr( $pr['email'] ) . '" readonly></label></p>';
		} else {
			echo '<p><label>E-Mail * (= Benutzername)<input type="email" name="email" required autocomplete="email" value="' . esc_attr( self::alt( 'email' ) ) . '"></label></p>';
		}
		echo '<p><label>Mobile *<input type="tel" name="mobile" required autocomplete="tel" placeholder="+41 79 …" value="' . esc_attr( $v( 'mobile' ) ) . '"></label></p></div>';
		if ( ! is_user_logged_in() ) {
			echo '<p><label>Passwort für dein Konto * (mindestens 8 Zeichen)<input type="password" name="passwort" required minlength="8" autocomplete="new-password"></label></p>';
		}
		echo '<p class="ptbook-klein">Adresse (freiwillig, erscheint auf der Rechnung):</p><div class="ptbook-zeile">';
		echo '<p class="ptbook-breit"><label>Strasse und Nr.<input type="text" name="strasse" autocomplete="street-address" value="' . esc_attr( $v( 'strasse' ) ) . '"></label></p>';
		echo '<p class="ptbook-schmal"><label>PLZ<input type="text" name="plz" autocomplete="postal-code" value="' . esc_attr( $v( 'plz' ) ) . '"></label></p>';
		echo '<p><label>Ort<input type="text" name="ort" autocomplete="address-level2" value="' . esc_attr( $v( 'ort' ) ) . '"></label></p></div>';
		echo '<p><label>Bemerkung<textarea name="bemerkung" rows="3">' . esc_textarea( sanitize_textarea_field( wp_unslash( $_POST['bemerkung'] ?? '' ) ) ) . '</textarea></label></p>';
		$ds = $e['datenschutz_url'] ? ' und die <a href="' . esc_url( $e['datenschutz_url'] ) . '" target="_blank" rel="noopener">Datenschutzerklärung</a>' : '';
		echo '<p><label class="ptbook-check"><input type="checkbox" name="bedingungen" value="1"' . checked( ! empty( $_POST['bedingungen'] ), true, false ) . '> <span>Ich habe die Angaben geprüft' . wp_kses_post( $ds ) . '. Die Rechnung kommt per E-Mail; Schwimmen können ist Voraussetzung.</span></label></p>';
		echo '</fieldset>';

		echo '<p><button type="submit" class="ptbook-senden">Verbindlich buchen</button></p></form>';
	}

	private static function tn_zeile( string $i, array $t ): void {
		$n = 'tn[' . $i . ']';
		echo '<div class="ptbook-tn"><div class="ptbook-zeile">';
		echo '<p><label>Vorname<input type="text" name="' . esc_attr( $n ) . '[vorname]" value="' . esc_attr( sanitize_text_field( $t['vorname'] ?? '' ) ) . '"></label></p>';
		echo '<p><label>Nachname<input type="text" name="' . esc_attr( $n ) . '[nachname]" value="' . esc_attr( sanitize_text_field( $t['nachname'] ?? '' ) ) . '"></label></p>';
		echo '<p class="ptbook-weg"><button type="button" class="ptbook-entfernen" title="Person entfernen">×</button></p></div>';
		echo '<div class="ptbook-zeile ptbook-koerper">';
		echo '<p class="ptbook-schmal"><label>Alter *<input type="number" min="4" max="99" inputmode="numeric" name="' . esc_attr( $n ) . '[alter]" value="' . esc_attr( absint( $t['alter'] ?? 0 ) ?: '' ) . '"></label></p>';
		echo '<p class="ptbook-schmal"><label>Grösse cm *<input type="number" min="80" max="230" inputmode="numeric" name="' . esc_attr( $n ) . '[groesse]" value="' . esc_attr( absint( $t['groesse'] ?? 0 ) ?: '' ) . '"></label></p>';
		echo '<p class="ptbook-schmal"><label>Gewicht kg *<input type="number" min="15" max="200" inputmode="numeric" name="' . esc_attr( $n ) . '[gewicht]" value="' . esc_attr( absint( $t['gewicht'] ?? 0 ) ?: '' ) . '"></label></p>';
		echo '<p><label>Geschlecht *<select name="' . esc_attr( $n ) . '[geschlecht]"><option value="">–</option>';
		foreach ( PTBook_Daten::GESCHLECHT as $k => $l ) {
			echo '<option value="' . esc_attr( $k ) . '"' . selected( sanitize_key( $t['geschlecht'] ?? '' ), $k, false ) . '>' . esc_html( $l ) . '</option>';
		}
		echo '</select></label></p></div>';
		echo '<div class="ptbook-optionen">';
		echo '<label class="ptbook-check ptbook-opt-eigen"><input type="checkbox" name="' . esc_attr( $n ) . '[eigen]" value="1"' . checked( ! empty( $t['eigen'] ), true, false ) . '> <span class="ptbook-eigen-text">Bringt eigenes Material mit</span></label>';
		echo '<label class="ptbook-check ptbook-opt-wetsuit"><input type="checkbox" name="' . esc_attr( $n ) . '[wetsuit]" value="1"' . checked( ! empty( $t['wetsuit'] ), true, false ) . '> <span class="ptbook-wetsuit-text">Neoprenanzug mieten</span></label>';
		echo '</div></div>';
	}

	private static function bestaetigung( object $b ): void {
		$anfrage = 'anfrage' === $b->status;
		echo '<div class="ptbook-erfolg"><h3>' . esc_html( $anfrage ? 'Danke für deine Anfrage!' : 'Danke für deine Buchung!' ) . '</h3>';
		echo '<p><strong>' . esc_html( $b->nummer ) . '</strong> – ' . esc_html( PTBook_Daten::termin_text( $b ) ) . '<br>Ort: ' . esc_html( $b->ort ?: 'nach Absprache' ) . '</p><ul>';
		foreach ( PTBook_Daten::teilnehmer( (int) $b->id ) as $t ) {
			echo '<li>' . esc_html( PTBook_Daten::teilnehmer_text( $b, $t ) ) . '</li>';
		}
		echo '</ul><p>Total: <strong>CHF ' . esc_html( PTBook_Daten::chf( (float) $b->betrag ) ) . '</strong></p>';
		if ( $anfrage ) {
			echo '<p>Wir melden uns so bald wie möglich und bestätigen dir den Termin. Die Rechnung kommt mit der Bestätigung.</p>';
		} elseif ( '' !== $b->referenz && PTBook_Daten::rechnung_bereit() ) {
			echo '<p>Eine Bestätigung mit der QR-Rechnung ist an ' . esc_html( $b->email ) . ' unterwegs. <a href="' . esc_url( self::pdf_url( $b ) ) . '" target="_blank">Rechnung als PDF</a> (zahlbar bis ' . esc_html( PTBook_Daten::zahlbar_bis( $b ) ) . ').</p>';
		} else {
			echo '<p>Eine Bestätigung ist an ' . esc_html( $b->email ) . ' unterwegs; die Rechnung folgt separat.</p>';
		}
		echo '</div>';
	}
}
