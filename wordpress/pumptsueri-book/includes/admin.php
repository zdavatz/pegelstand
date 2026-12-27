<?php
/*
 * Backend: Buchungsliste mit Teilnehmern, Status (bestätigen, bezahlt,
 * stornieren), Belegung je Termin, CSV-Export und Einstellungen.
 *
 * Copyright (C) 2026 Zeno Davatz
 * Lizenz: GPL-3.0-or-later
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

final class PTBook_Admin {

	public static function init(): void {
		add_action( 'admin_menu', array( self::class, 'menue' ) );
		add_action( 'admin_post_ptbook_status', array( self::class, 'status' ) );
		add_action( 'admin_post_ptbook_erneut', array( self::class, 'erneut' ) );
		add_action( 'admin_post_ptbook_testmail', array( self::class, 'testmail' ) );
		add_action( 'admin_post_ptbook_csv', array( self::class, 'csv' ) );
		add_action( 'admin_post_ptbook_einstellungen', array( self::class, 'einstellungen_speichern' ) );
	}

	public static function menue(): void {
		add_menu_page( 'Buchungen', 'Buchungen', 'manage_options', 'ptbook-buchungen', array( self::class, 'liste' ), 'dashicons-calendar-alt', 26 );
		add_submenu_page( 'ptbook-buchungen', 'Buchungen', 'Buchungen', 'manage_options', 'ptbook-buchungen', array( self::class, 'liste' ) );
		add_submenu_page( 'ptbook-buchungen', 'Belegung', 'Belegung', 'manage_options', 'ptbook-belegung', array( self::class, 'belegung' ) );
		add_submenu_page( 'ptbook-buchungen', 'Einstellungen', 'Einstellungen', 'manage_options', 'ptbook-einstellungen', array( self::class, 'einstellungen' ) );
	}

	private static function pruefen( string $aktion ): void {
		if ( ! current_user_can( 'manage_options' ) || ! check_admin_referer( $aktion ) ) {
			wp_die( 'Keine Berechtigung.' );
		}
	}

	private static function zurueck( string $seite, string $meldung ): void {
		wp_safe_redirect( add_query_arg( array( 'page' => $seite, 'ptbook_meldung' => rawurlencode( $meldung ) ), admin_url( 'admin.php' ) ) );
		exit;
	}

	/* ---------- Aktionen ---------- */

	public static function testmail(): void {
		self::pruefen( 'ptbook_testmail' );
		$f = PTBook_Daten::testmail();
		self::zurueck( 'ptbook-einstellungen', '' === $f ? 'Testmail gesendet.' : 'Testmail fehlgeschlagen: ' . $f );
	}

	public static function erneut(): void {
		self::pruefen( 'ptbook_erneut' );
		$b = PTBook_Daten::buchung( absint( $_POST['id'] ?? 0 ) );
		if ( ! $b ) {
			self::zurueck( 'ptbook-buchungen', 'Buchung nicht gefunden.' );
		}
		PTBook_Daten::mails_senden( (int) $b->id, false );
		self::zurueck( 'ptbook-buchungen', 'Buchung ' . $b->nummer . ': Mail erneut an ' . $b->email . ' gesendet.' );
	}

	public static function status(): void {
		self::pruefen( 'ptbook_status' );
		$id     = absint( $_POST['id'] ?? 0 );
		$status = sanitize_key( $_POST['status'] ?? '' );
		$b      = PTBook_Daten::buchung( $id );
		if ( ! $b ) {
			self::zurueck( 'ptbook-buchungen', 'Buchung nicht gefunden.' );
		}
		PTBook_Daten::status_setzen( $id, $status );
		$meldung = 'Buchung ' . $b->nummer . ': ' . ( PTBook_Daten::STATUS[ $status ] ?? $status ) . '.';
		// Privatlektion bestätigt → Bestätigung mit Rechnung an den Kunden.
		if ( 'anfrage' === $b->status && 'reserviert' === $status ) {
			PTBook_Daten::mails_senden( $id, false );
			$meldung .= ' Bestätigung an ' . $b->email . ' gesendet.';
		}
		self::zurueck( 'ptbook-buchungen', $meldung );
	}

	public static function csv(): void {
		self::pruefen( 'ptbook_csv' );
		global $wpdb;
		$von   = sanitize_text_field( wp_unslash( $_POST['von'] ?? '' ) );
		$bis   = sanitize_text_field( wp_unslash( $_POST['bis'] ?? '' ) );
		$liste = $wpdb->get_results(
			$wpdb->prepare(
				'SELECT * FROM ' . PTBook_Daten::tabelle( 'buchungen' ) . " WHERE status <> 'storniert' AND datum BETWEEN %s AND %s ORDER BY datum, von",
				$von,
				$bis
			)
		);
		nocache_headers();
		header( 'Content-Type: text/csv; charset=utf-8' );
		header( 'Content-Disposition: attachment; filename="pumptsueri-buchungen-' . $von . '-' . $bis . '.csv"' );
		$out = fopen( 'php://output', 'w' );
		fwrite( $out, "\xEF\xBB\xBF" );
		fputcsv( $out, array( 'Buchung', 'Angebot', 'Datum', 'Zeit', 'Titel', 'Teilnehmer', 'Alter', 'Grösse', 'Gewicht', 'Geschlecht', 'Optionen', 'Betrag Person', 'Gebucht von', 'E-Mail', 'Mobile', 'Total', 'Status' ), ';' );
		foreach ( (array) $liste as $b ) {
			foreach ( PTBook_Daten::teilnehmer( (int) $b->id ) as $t ) {
				$opt = array();
				if ( $t->eigenes_material ) {
					$opt[] = 'eigenes Material';
				}
				if ( $t->wetsuit ) {
					$opt[] = 'Neopren';
				}
				fputcsv(
					$out,
					array( $b->nummer, PTBook_Daten::ANGEBOTE[ $b->angebot ] ?? $b->angebot, PTBook_Daten::datum( $b->datum ), PTBook_Daten::zeit( $b ), $b->titel, trim( $t->vorname . ' ' . $t->nachname ), $t->alter_jahre ?: '', $t->groesse_cm ?: '', $t->gewicht_kg ?: '', PTBook_Daten::GESCHLECHT[ $t->geschlecht ] ?? '', implode( ', ', $opt ), PTBook_Daten::chf( (float) $t->betrag ), trim( $b->vorname . ' ' . $b->nachname ), $b->email, $b->mobile, PTBook_Daten::chf( (float) $b->betrag ), PTBook_Daten::STATUS[ $b->status ] ?? $b->status ),
					';'
				);
			}
		}
		fclose( $out );
		exit;
	}

	/* ---------- Liste ---------- */

	private static function meldung(): void {
		if ( ! empty( $_GET['ptbook_meldung'] ) ) {
			echo '<div class="notice notice-info is-dismissible"><p>' . esc_html( sanitize_text_field( wp_unslash( $_GET['ptbook_meldung'] ) ) ) . '</p></div>';
		}
	}

	public static function liste(): void {
		global $wpdb;
		$filter = sanitize_key( $_GET['filter'] ?? 'kommend' );
		$heute  = current_time( 'Y-m-d' );
		$wo     = array(
			'kommend'   => $wpdb->prepare( "status <> 'storniert' AND datum >= %s", $heute ),
			'anfragen'  => "status = 'anfrage'",
			'offen'     => "status = 'reserviert'",
			'alle'      => '1=1',
			'storniert' => "status = 'storniert'",
		);
		$wo    = $wo[ $filter ] ?? $wo['kommend'];
		$liste = $wpdb->get_results( 'SELECT * FROM ' . PTBook_Daten::tabelle( 'buchungen' ) . " WHERE $wo ORDER BY datum" . ( 'kommend' === $filter ? '' : ' DESC' ) . ', von' ); // phpcs:ignore
		echo '<div class="wrap"><h1>Buchungen</h1>';
		self::meldung();
		if ( ! PTBook_Daten::rechnung_bereit() ) {
			echo '<div class="notice notice-warning"><p>Für die QR-Rechnung fehlen Zahlungsempfänger oder IBAN: <a href="' . esc_url( admin_url( 'admin.php?page=ptbook-einstellungen' ) ) . '">Einstellungen</a>. Bis dahin gehen Buchungen ohne Rechnung hinaus.</p></div>';
		}
		echo '<p>';
		foreach ( array( 'kommend' => 'Kommende', 'anfragen' => 'Anfragen', 'offen' => 'Unbezahlt', 'alle' => 'Alle', 'storniert' => 'Stornierte' ) as $k => $label ) {
			echo $k === $filter ? '<strong>' . esc_html( $label ) . '</strong>' : '<a href="' . esc_url( admin_url( 'admin.php?page=ptbook-buchungen&filter=' . $k ) ) . '">' . esc_html( $label ) . '</a>';
			echo ' | ';
		}
		echo 'Kurzcode: <code>[pumptsueri_book]</code> · Vorwahl: <code>?angebot=indoor|see|workshop|privat</code></p>';

		echo '<table class="widefat striped"><thead><tr><th>Nr.</th><th>Termin</th><th>Gebucht von</th><th>Teilnehmer</th><th>Betrag</th><th>Status</th><th>Aktionen</th></tr></thead><tbody>';
		if ( ! $liste ) {
			echo '<tr><td colspan="7">Keine Buchungen.</td></tr>';
		}
		foreach ( (array) $liste as $b ) {
			echo '<tr><td>' . esc_html( $b->nummer ) . '<br><span class="description">' . esc_html( PTBook_Daten::datum( substr( $b->erstellt, 0, 10 ) ) ) . '</span></td>';
			echo '<td>' . esc_html( PTBook_Daten::termin_text( $b ) ) . '<br><span class="description">' . esc_html( $b->ort ?: 'Ort nach Absprache' ) . '</span></td><td>';
			echo esc_html( $b->vorname . ' ' . $b->nachname ) . '<br><a href="mailto:' . esc_attr( $b->email ) . '">' . esc_html( $b->email ) . '</a><br>' . esc_html( $b->mobile );
			if ( $b->plz ) {
				echo '<br>' . esc_html( trim( $b->strasse . ', ' . $b->plz . ' ' . $b->ort_kunde, ', ' ) );
			}
			if ( $b->bemerkung ) {
				echo '<br><em>' . esc_html( $b->bemerkung ) . '</em>';
			}
			echo '</td><td><ul style="margin:0">';
			foreach ( PTBook_Daten::teilnehmer( (int) $b->id ) as $t ) {
				echo '<li>' . esc_html( PTBook_Daten::teilnehmer_text( $b, $t ) ) . '</li>';
			}
			echo '</ul></td><td>' . esc_html( PTBook_Daten::chf( (float) $b->betrag ) ) . '</td>';
			echo '<td>' . esc_html( PTBook_Daten::STATUS[ $b->status ] ?? $b->status ) . '</td><td>';
			if ( '' !== $b->referenz && ! in_array( $b->status, array( 'storniert', 'anfrage' ), true ) && PTBook_Daten::rechnung_bereit() ) {
				echo '<a href="' . esc_url( PTBook_Formular::pdf_url( $b ) ) . '" target="_blank">Rechnung</a><br>';
			}
			$knoepfe = array();
			if ( 'anfrage' === $b->status ) {
				$knoepfe['reserviert'] = 'Bestätigen (Mail mit Rechnung)';
			}
			if ( 'reserviert' === $b->status ) {
				$knoepfe['bezahlt'] = 'Als bezahlt markieren';
			}
			if ( 'bezahlt' === $b->status ) {
				$knoepfe['reserviert'] = 'Zurück auf offen';
			}
			if ( 'storniert' !== $b->status ) {
				$knoepfe['storniert'] = 'anfrage' === $b->status ? 'Ablehnen' : 'Stornieren';
			}
			foreach ( $knoepfe as $status => $label ) {
				echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" style="display:inline">';
				wp_nonce_field( 'ptbook_status' );
				echo '<input type="hidden" name="action" value="ptbook_status"><input type="hidden" name="id" value="' . (int) $b->id . '"><input type="hidden" name="status" value="' . esc_attr( $status ) . '">';
				echo '<button class="button button-small">' . esc_html( $label ) . '</button></form> ';
			}
			if ( 'storniert' !== $b->status ) {
				echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '" style="display:inline">';
				wp_nonce_field( 'ptbook_erneut' );
				echo '<input type="hidden" name="action" value="ptbook_erneut"><input type="hidden" name="id" value="' . (int) $b->id . '">';
				echo '<button class="button button-small">Mail erneut senden</button></form>';
			}
			echo '</td></tr>';
		}
		echo '</tbody></table>';

		echo '<h2>CSV-Export</h2><form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '">';
		wp_nonce_field( 'ptbook_csv' );
		echo '<input type="hidden" name="action" value="ptbook_csv">Termine von <input type="date" name="von" value="' . esc_attr( $heute ) . '"> bis <input type="date" name="bis" value="' . esc_attr( gmdate( 'Y-m-d', strtotime( $heute . ' +3 months' ) ) ) . '"> ';
		echo '<button class="button">CSV herunterladen</button></form><p class="description">Eine Zeile je Teilnehmer.</p></div>';
	}

	/* ---------- Belegung ---------- */

	public static function belegung(): void {
		echo '<div class="wrap"><h1>Belegung</h1><p>Buchbare Termine ab heute (reservierte und bezahlte Plätze; offene Anfragen zählen nicht).</p>';
		foreach ( array( 'indoor', 'see', 'workshop' ) as $a ) {
			$termine = PTBook_Daten::termine( $a );
			echo '<h2>' . esc_html( PTBook_Daten::ANGEBOTE[ $a ] ) . ' (' . count( $termine ) . ' Termine)</h2>';
			if ( ! $termine ) {
				echo '<p>Keine Termine.</p>';
				continue;
			}
			echo '<table class="widefat striped" style="max-width:720px"><thead><tr><th>Datum</th><th>Zeit</th><th>Titel</th><th>Belegt</th><th>Frei</th></tr></thead><tbody>';
			foreach ( array_slice( $termine, 0, 60 ) as $t ) {
				echo '<tr><td>' . esc_html( PTBook_Daten::wochentag( $t['datum'] ) . ' ' . PTBook_Daten::datum( $t['datum'] ) ) . '</td><td>' . esc_html( $t['von'] ? $t['von'] . '–' . $t['bis'] : 'folgt' ) . '</td><td>' . esc_html( $t['titel'] ) . '</td><td>' . (int) ( $t['plaetze'] - $t['frei'] ) . ' / ' . (int) $t['plaetze'] . '</td><td>' . (int) $t['frei'] . '</td></tr>';
			}
			echo '</tbody></table>';
		}
		echo '</div>';
	}

	/* ---------- Einstellungen ---------- */

	private static function feld( string $label, string $name, $wert, string $typ = 'text', string $hilfe = '' ): void {
		echo '<tr><th><label for="ptb-' . esc_attr( $name ) . '">' . esc_html( $label ) . '</label></th><td>';
		if ( 'textarea' === $typ ) {
			echo '<textarea id="ptb-' . esc_attr( $name ) . '" name="e[' . esc_attr( $name ) . ']" rows="8" class="large-text code">' . esc_textarea( (string) $wert ) . '</textarea>';
		} else {
			echo '<input id="ptb-' . esc_attr( $name ) . '" type="' . esc_attr( $typ ) . '" name="e[' . esc_attr( $name ) . ']" value="' . esc_attr( (string) $wert ) . '" class="' . ( 'number' === $typ ? 'small-text' : 'regular-text' ) . '"' . ( 'number' === $typ ? ' step="any"' : '' ) . '>';
		}
		if ( $hilfe ) {
			echo '<p class="description">' . esc_html( $hilfe ) . '</p>';
		}
		echo '</td></tr>';
	}

	public static function einstellungen(): void {
		$e = PTBook_Daten::einstellungen();
		echo '<div class="wrap"><h1>Einstellungen Buchung</h1>';
		self::meldung();
		echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '">';
		wp_nonce_field( 'ptbook_einstellungen' );
		echo '<input type="hidden" name="action" value="ptbook_einstellungen">';

		echo '<h2>Indoor im Pool</h2><table class="form-table">';
		self::feld( 'Erster Tag', 'indoor_start', $e['indoor_start'], 'date' );
		self::feld( 'Letzter Tag', 'indoor_ende', $e['indoor_ende'], 'date' );
		self::feld( 'Wochentage', 'indoor_tage', $e['indoor_tage'], 'text', '0 = Sonntag … 6 = Samstag, mit Komma getrennt (5 = Freitag). In den Schulferien (unten) gibt es nie Indoor-Termine.' );
		self::feld( 'Von', 'indoor_von', $e['indoor_von'] );
		self::feld( 'Bis', 'indoor_bis', $e['indoor_bis'] );
		self::feld( 'Ort', 'indoor_ort', $e['indoor_ort'] );
		self::feld( 'Plätze', 'indoor_plaetze', $e['indoor_plaetze'], 'number' );
		self::feld( 'Preis mit unserem Material (CHF)', 'indoor_preis', $e['indoor_preis'], 'number' );
		self::feld( 'Preis mit eigenem Material (CHF)', 'indoor_preis_eigen', $e['indoor_preis_eigen'], 'number' );
		echo '</table><h2>See</h2><table class="form-table">';
		self::feld( 'Erster Tag', 'see_start', $e['see_start'], 'date', 'Nach den Zürcher Frühlingsferien.' );
		self::feld( 'Letzter Tag', 'see_ende', $e['see_ende'], 'date', 'Vor den Zürcher Herbstferien.' );
		self::feld( 'Wochentage', 'see_tage', $e['see_tage'], 'text', '4,5,6,0 = Donnerstag bis Sonntag.' );
		self::feld( 'Von', 'see_von', $e['see_von'] );
		self::feld( 'Bis', 'see_bis', $e['see_bis'] );
		self::feld( 'Ort', 'see_ort', $e['see_ort'] );
		self::feld( 'Plätze', 'see_plaetze', $e['see_plaetze'], 'number' );
		self::feld( 'Preis (CHF)', 'see_preis', $e['see_preis'], 'number' );
		self::feld( 'Zuschlag Neoprenanzug (CHF)', 'see_wetsuit', $e['see_wetsuit'], 'number' );
		self::feld( 'Rabatt eigenes Board (CHF)', 'see_eigenes_board', $e['see_eigenes_board'], 'number' );
		self::feld( 'Auch auf dem See Schulferien auslassen (1 = ja)', 'see_ferien', $e['see_ferien'], 'number' );
		echo '</table><h2>Schulferien Zürich</h2><table class="form-table">';
		self::feld( 'Ferien', 'ferien', $e['ferien'], 'textarea', 'Eine Zeile je Ferien: von|bis|Name (Datum JJJJ-MM-TT).' );
		echo '</table><h2>Workshops</h2><table class="form-table">';
		self::feld( 'Workshops', 'workshops', $e['workshops'], 'textarea', 'Eine Zeile je Workshop: Datum|von|bis|Titel|Preis|Plätze|Ort|Link|Karte. Ohne Zeit steht «Zeit folgt».' );
		echo '</table><h2>Privatlektion</h2><table class="form-table">';
		self::feld( 'Preis 1 Stunde (CHF)', 'privat_preis', $e['privat_preis'], 'number' );
		self::feld( 'Power-Pumper Cap, Unkostenbeitrag (CHF)', 'cap_preis', $e['cap_preis'], 'number' );
		self::feld( 'Cap-Farben', 'cap_farben', $e['cap_farben'], 'text', 'Mit Komma getrennt.' );
		self::feld( 'Jede weitere Person (CHF)', 'privat_weitere', $e['privat_weitere'], 'number' );
		self::feld( 'Material je Person (CHF)', 'privat_material', $e['privat_material'], 'number' );
		self::feld( 'Neoprenanzug je Person (CHF)', 'privat_wetsuit', $e['privat_wetsuit'], 'number' );
		self::feld( 'Höchstens Personen', 'privat_max', $e['privat_max'], 'number' );
		self::feld( 'Mögliche Startzeiten', 'privat_zeiten', $e['privat_zeiten'] );
		echo '</table><h2>Allgemein</h2><table class="form-table">';
		self::feld( 'Buchbar bis (Stunden vor Beginn)', 'vorlauf_stunden', $e['vorlauf_stunden'], 'number' );
		self::feld( 'Zahlungsfrist (Tage, höchstens bis zum Termin)', 'zahlungsfrist', $e['zahlungsfrist'], 'number' );
		self::feld( 'Benachrichtigungen an', 'admin_email', $e['admin_email'], 'email' );
		self::feld( 'Datenschutz-URL', 'datenschutz_url', $e['datenschutz_url'], 'url' );
		self::feld( 'Infoseite Indoor (Link)', 'info_indoor', $e['info_indoor'], 'url', 'Blogpost, im Formular unter der Beschreibung verlinkt.' );
		self::feld( 'Infoseite See (Link)', 'info_see', $e['info_see'], 'url', 'Blogpost, im Formular unter der Beschreibung verlinkt.' );
		self::feld( 'Karte Indoor (Link)', 'karte_indoor', $e['karte_indoor'], 'url', 'Kartenlink zum Ort, steht in der Buchungsmail.' );
		self::feld( 'Karte See (Link)', 'karte_see', $e['karte_see'], 'url' );
		self::feld( 'WhatsApp-Gruppenchat Pool (Indoor)', 'wa_indoor', $e['wa_indoor'], 'url', 'Einladungslink (chat.whatsapp.com/…), steht in der Buchungsmail.' );
		self::feld( 'WhatsApp-Gruppenchat Lektionen See', 'wa_see', $e['wa_see'], 'url' );
		self::feld( 'WhatsApp-Gruppe Builder Workshop', 'wa_workshop', $e['wa_workshop'], 'url' );
		echo '</table><h2>Zahlungsempfänger (QR-Rechnung)</h2><table class="form-table">';
		self::feld( 'Name', 'g_name', $e['g_name'] );
		self::feld( 'Strasse', 'g_strasse', $e['g_strasse'] );
		self::feld( 'Nr.', 'g_nr', $e['g_nr'] );
		self::feld( 'PLZ', 'g_plz', $e['g_plz'] );
		self::feld( 'Ort', 'g_ort', $e['g_ort'] );
		self::feld( 'Land', 'g_land', $e['g_land'], 'text', 'Zweistelliger Ländercode, z. B. CH.' );
		self::feld( 'IBAN', 'iban', $e['iban'], 'text', 'IBAN oder QR-IBAN des Kontos (CH/LI).' );
		self::feld( 'TWINT (freiwillig)', 'twint', $e['twint'], 'text', 'Steht als Alternative auf der Rechnung, z. B. eine Mobilnummer.' );
		echo '</table><h2>Mailversand (Gmail-SMTP)</h2><table class="form-table"><tr><th><label for="ptb-smtp">Gmail-App-Passwort</label></th><td>';
		echo '<input id="ptb-smtp" type="password" name="smtp_pass" value="" autocomplete="new-password" class="regular-text" placeholder="' . ( get_option( 'ptbook_smtp_pass' ) ? '•••••••• gespeichert' : 'nicht gesetzt' ) . '">';
		echo ' <label><input type="checkbox" name="smtp_loeschen" value="1"> löschen</label>';
		echo '<p class="description">16-stelliges App-Passwort von ' . esc_html( PTBook_Daten::ABSENDER ) . ' (myaccount.google.com/apppasswords). Leer lassen = unverändert. Ohne Passwort sendet WordPress selbst (landet oft im Spam).</p></td></tr>';
		echo '</table><h2>Schnittstelle für pegelstand <code>welcome</code></h2><table class="form-table"><tr><th>Token</th><td><input type="text" readonly class="large-text code" value="' . esc_attr( PTBook_API::token() ) . '" onclick="this.select()"><p class="description">Einmal kopieren und auf dem Rechner mit pegelstand in <code>~/.config/pegelstand/ptbook-token.txt</code> speichern. <code>welcome</code> holt damit die neuen Buchungen (GET /wp-json/ptbook/v1/buchungen, Kopfzeile X-PTBook-Token).</p></td></tr></table>';
		submit_button( 'Speichern' );
		echo '</form>';
		echo '<form method="post" action="' . esc_url( admin_url( 'admin-post.php' ) ) . '">';
		wp_nonce_field( 'ptbook_testmail' );
		echo '<input type="hidden" name="action" value="ptbook_testmail"><button class="button">Testmail an ' . esc_html( PTBook_Daten::ABSENDER ) . ' senden</button></form></div>';
	}

	public static function einstellungen_speichern(): void {
		self::pruefen( 'ptbook_einstellungen' );
		$roh    = isset( $_POST['e'] ) && is_array( $_POST['e'] ) ? wp_unslash( $_POST['e'] ) : array(); // phpcs:ignore
		$neu    = array();
		$fehler = array();
		foreach ( PTBook_Daten::vorgaben() as $k => $vorgabe ) {
			if ( ! isset( $roh[ $k ] ) ) {
				continue;
			}
			$w = in_array( $k, array( 'ferien', 'workshops' ), true ) ? sanitize_textarea_field( $roh[ $k ] ) : sanitize_text_field( $roh[ $k ] );
			if ( is_int( $vorgabe ) || is_float( $vorgabe ) ) {
				$w = (float) $w;
			}
			$neu[ $k ] = $w;
		}
		if ( isset( $neu['iban'] ) && '' !== $neu['iban'] ) {
			$neu['iban'] = PTBook_QR_Rechnung::iban_normalisieren( $neu['iban'] );
			if ( ! PTBook_QR_Rechnung::iban_gueltig( $neu['iban'] ) ) {
				$fehler[] = 'Die IBAN ist ungültig und wurde nicht gespeichert.';
				unset( $neu['iban'] );
			}
		}
		if ( isset( $neu['admin_email'] ) && '' !== $neu['admin_email'] && ! is_email( $neu['admin_email'] ) ) {
			$fehler[] = 'Die Benachrichtigungsadresse ist ungültig.';
			unset( $neu['admin_email'] );
		}
		$smtp = preg_replace( '/\s+/', '', (string) wp_unslash( $_POST['smtp_pass'] ?? '' ) );
		if ( ! empty( $_POST['smtp_loeschen'] ) ) {
			delete_option( 'ptbook_smtp_pass' );
		} elseif ( '' !== $smtp ) {
			update_option( 'ptbook_smtp_pass', $smtp, false );
		}
		update_option( 'ptbook_einstellungen', array_merge( (array) get_option( 'ptbook_einstellungen', array() ), $neu ) );
		self::zurueck( 'ptbook-einstellungen', $fehler ? implode( ' ', $fehler ) : 'Gespeichert.' );
	}
}
