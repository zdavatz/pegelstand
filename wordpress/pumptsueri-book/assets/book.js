/* Buchungsformular Pump Tsüri – Copyright (C) 2026 Zeno Davatz – GPL-3.0-or-later */
( function () {
	'use strict';
	var form = document.querySelector( '.ptbook-form' );
	if ( ! form || ! window.ptbookDaten ) {
		return;
	}
	var D = window.ptbookDaten;
	var P = D.preise;
	var liste = form.querySelector( '.ptbook-tn-liste' );
	var vorlage = document.getElementById( 'ptbook-tn-vorlage' );
	var plus = form.querySelector( '.ptbook-plus' );
	var totalEl = form.querySelector( '.ptbook-total' );
	var zaehler = 1000;

	function angebot() {
		var r = form.querySelector( 'input[name="angebot"]:checked' );
		return r ? r.value : '';
	}

	function termin( a ) {
		var sel = form.querySelector( 'select[name="datum_' + a + '"]' );
		if ( ! sel || ! sel.value ) {
			return null;
		}
		var t = ( D.termine[ a ] || [] ).filter( function ( x ) { return x.datum === sel.value; } );
		return t[ 0 ] || null;
	}

	function maxPersonen() {
		var a = angebot();
		if ( 'privat' === a ) {
			return D.privat_max;
		}
		var t = termin( a );
		return t ? t.frei : 6;
	}

	function chf( x ) {
		return x.toFixed( 2 ).replace( /\B(?=(\d{3})+(?!\d))/g, "'" );
	}

	function preisPerson( a, eigen, suit, t, i ) {
		switch ( a ) {
			case 'indoor': return eigen ? P.indoor_preis_eigen : P.indoor_preis;
			case 'see': return P.see_preis + ( suit ? P.see_wetsuit : 0 ) - ( eigen ? P.see_eigenes_board : 0 );
			case 'workshop': return t ? t.preis : 0;
			case 'cap': return i > 0 ? 0 : P.cap_preis;
			case 'privat': return ( i > 0 ? P.privat_weitere : 0 ) + ( eigen ? 0 : P.privat_material ) + ( suit ? P.privat_wetsuit : 0 );
		}
		return 0;
	}

	function aktualisieren() {
		var a = angebot();
		form.querySelectorAll( '.ptbook-teil' ).forEach( function ( el ) {
			el.hidden = el.getAttribute( 'data-angebot' ) !== a;
		} );
		var hinweis = form.querySelector( '.ptbook-hinweis-wahl' );
		if ( hinweis ) {
			hinweis.hidden = !! a;
		}
		form.querySelectorAll( '.ptbook-angebot' ).forEach( function ( l ) {
			l.classList.toggle( 'ptbook-aktiv', !! l.querySelector( 'input:checked' ) );
		} );

		// Optionen je Angebot.
		var zeigeEigen = 'indoor' === a || 'see' === a || 'privat' === a;
		var zeigeSuit = 'see' === a || 'privat' === a;
		var textEigen = {
			indoor: 'Bringt eigenes Material mit (CHF ' + P.indoor_preis_eigen + ' statt ' + P.indoor_preis + ')',
			see: 'Bringt eigenes Board mit (− CHF ' + P.see_eigenes_board + ')',
			privat: 'Bringt eigenes Material mit (sonst Material + CHF ' + P.privat_material + ')'
		}[ a ] || '';
		var textSuit = 'see' === a ? 'Neoprenanzug mieten (+ CHF ' + P.see_wetsuit + ')' : 'Neoprenanzug mieten (+ CHF ' + P.privat_wetsuit + ')';
		var t = termin( a );
		var total = 'privat' === a ? P.privat_preis : 0;
		var zeilen = liste.querySelectorAll( '.ptbook-tn' );
		var personen = 0;
		zeilen.forEach( function ( z ) {
			z.querySelector( '.ptbook-opt-eigen' ).hidden = ! zeigeEigen;
			z.querySelector( '.ptbook-opt-wetsuit' ).hidden = ! zeigeSuit;
			z.querySelector( '.ptbook-eigen-text' ).textContent = textEigen;
			z.querySelector( '.ptbook-wetsuit-text' ).textContent = textSuit;
			var vn = z.querySelector( 'input[name$="[vorname]"]' ).value.trim();
			var nn = z.querySelector( 'input[name$="[nachname]"]' ).value.trim();
			if ( vn || nn || 1 === zeilen.length ) {
				personen++;
				var eigen = zeigeEigen && z.querySelector( 'input[name$="[eigen]"]' ).checked;
				var suit = zeigeSuit && z.querySelector( 'input[name$="[wetsuit]"]' ).checked;
				total += preisPerson( a, eigen, suit, t, personen - 1 );
			}
			z.querySelector( '.ptbook-entfernen' ).hidden = zeilen.length < 2;
			var koerper = z.querySelector( '.ptbook-koerper' );
			if ( koerper ) {
				koerper.hidden = 'workshop' === a;
			}
		} );
		var tnFeld = form.querySelector( '.ptbook-tn-feld' );
		if ( tnFeld ) {
			tnFeld.hidden = 'cap' === a;
		}
		if ( 'cap' === a ) {
			total = P.cap_preis;
		}
		var ok = a && ( 'privat' === a || 'cap' === a || t );
		totalEl.textContent = ok ? chf( total ) : '–';
		plus.disabled = zeilen.length >= maxPersonen();
	}

	plus.addEventListener( 'click', function () {
		if ( liste.querySelectorAll( '.ptbook-tn' ).length >= maxPersonen() ) {
			return;
		}
		var html = vorlage.innerHTML.replace( /__i__/g, String( zaehler++ ) );
		var tmp = document.createElement( 'div' );
		tmp.innerHTML = html;
		liste.appendChild( tmp.firstElementChild );
		aktualisieren();
	} );

	liste.addEventListener( 'click', function ( ev ) {
		if ( ev.target.classList.contains( 'ptbook-entfernen' ) && liste.querySelectorAll( '.ptbook-tn' ).length > 1 ) {
			ev.target.closest( '.ptbook-tn' ).remove();
			aktualisieren();
		}
	} );

	form.addEventListener( 'change', aktualisieren );
	form.addEventListener( 'input', aktualisieren );
	form.addEventListener( 'submit', function () {
		var b = form.querySelector( '.ptbook-senden' );
		setTimeout( function () { b.disabled = true; b.textContent = 'Wird gesendet …'; }, 0 );
	} );
	aktualisieren();
}() );
