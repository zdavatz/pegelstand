<?php
/*
 * REST-Schnittstelle für pegelstand `welcome`: neue Buchungen abholen, damit
 * die Begrüssung (WhatsApp, Mail, Kalender) wie bei den Formularanmeldungen
 * läuft. Schutz: Kopfzeile «X-PTBook-Token» = Token aus den Einstellungen.
 *
 *   GET /wp-json/ptbook/v1/buchungen?seit_id=0&angebot=indoor
 *
 * Copyright (C) 2026 Zeno Davatz
 * Lizenz: GPL-3.0-or-later
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

final class PTBook_API {

	public static function init(): void {
		add_action( 'rest_api_init', array( self::class, 'routen' ) );
	}

	public static function token(): string {
		$t = (string) get_option( 'ptbook_api_token' );
		if ( strlen( $t ) < 32 ) {
			$t = wp_generate_password( 40, false );
			update_option( 'ptbook_api_token', $t, false );
		}
		return $t;
	}

	public static function routen(): void {
		register_rest_route(
			'ptbook/v1',
			'/buchungen',
			array(
				'methods'             => 'GET',
				'callback'            => array( self::class, 'buchungen' ),
				'permission_callback' => static function ( WP_REST_Request $r ): bool {
					$t = (string) $r->get_header( 'x_ptbook_token' );
					return '' !== $t && hash_equals( self::token(), $t );
				},
				'args'                => array(
					'seit_id' => array( 'default' => 0, 'sanitize_callback' => 'absint' ),
					'angebot' => array( 'default' => '', 'sanitize_callback' => 'sanitize_key' ),
				),
			)
		);
	}

	public static function buchungen( WP_REST_Request $r ): WP_REST_Response {
		global $wpdb;
		$wo   = $wpdb->prepare( "id > %d AND status IN ('reserviert','bezahlt')", (int) $r['seit_id'] );
		if ( isset( PTBook_Daten::ANGEBOTE[ $r['angebot'] ] ) ) {
			$wo .= $wpdb->prepare( ' AND angebot = %s', $r['angebot'] );
		}
		$liste = $wpdb->get_results( 'SELECT * FROM ' . PTBook_Daten::tabelle( 'buchungen' ) . " WHERE $wo ORDER BY id LIMIT 500" ); // phpcs:ignore
		$out   = array();
		foreach ( (array) $liste as $b ) {
			$tn = array();
			foreach ( PTBook_Daten::teilnehmer( (int) $b->id ) as $t ) {
				$tn[] = array(
					'vorname'          => $t->vorname,
					'nachname'         => $t->nachname,
					'alter'            => (int) $t->alter_jahre,
					'groesse'          => (int) $t->groesse_cm,
					'gewicht'          => (int) $t->gewicht_kg,
					'geschlecht'       => $t->geschlecht,
					'eigenes_material' => (bool) $t->eigenes_material,
					'wetsuit'          => (bool) $t->wetsuit,
					'betrag'           => (float) $t->betrag,
				);
			}
			$out[] = array(
				'id'         => (int) $b->id,
				'nummer'     => $b->nummer,
				'angebot'    => $b->angebot,
				'datum'      => $b->datum,
				'von'        => $b->von,
				'bis'        => $b->bis,
				'titel'      => $b->titel,
				'ort'        => $b->ort,
				'status'     => $b->status,
				'betrag'     => (float) $b->betrag,
				'vorname'    => $b->vorname,
				'nachname'   => $b->nachname,
				'geschlecht' => (string) ( $b->geschlecht ?? '' ),
				'email'      => $b->email,
				'mobile'     => $b->mobile,
				'bemerkung'  => (string) $b->bemerkung,
				'strasse'    => (string) $b->strasse,
				'plz'        => (string) $b->plz,
				'ort_kunde'  => (string) $b->ort_kunde,
				'extra'      => (object) PTBook_Daten::extra( $b ),
				'erstellt'   => $b->erstellt,
				'teilnehmer' => $tn,
			);
		}
		$resp = new WP_REST_Response( $out );
		// Nie zwischenspeichern (WordPress.com-Edge-Cache lieferte sonst alte Listen).
		$resp->header( 'Cache-Control', 'no-store, no-cache, must-revalidate, max-age=0, private' );
		return $resp;
	}
}
