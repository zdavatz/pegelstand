# Pump Tsüri Book (WordPress-Plugin)

Buchung von Pumpfoil-Lektionen auf pump.zuerich, Seite `/book` mit dem
Kurzcode `[pumptsueri_book]`. GPL-3.0-or-later, ohne Fremdbibliotheken.
Aufgebaut nach dem Plugin `luesai-buchen` (fundaziun-davaz); QR-Code und
QR-Rechnung (`includes/qr.php`, `includes/qrrechnung.php`) sind von dort
übernommen, nur die Klassen heissen `PTBook_*`.

## Angebote

| Angebot | Termine | Preis je Person | Plätze |
|---|---|---|---|
| **Indoor im Pool** (SSA Riedtli, Wasser 30 °C) | jeden Freitag 12:15–13:15, 23.10.2026–23.04.2027, nicht in den Zürcher Schulferien | CHF 50 mit unserem Material, CHF 40 mit eigenem | 6 |
| **See** (Pump Tiefenbrunnen) | Donnerstag bis Sonntag 07:00–09:00 (2 h), nach den Frühlings- bis vor den Herbstferien (Vorgabe 13.05.–10.10.2027) | CHF 65, Neoprenanzug + 10, eigenes Board − 15 | 6 |
| **Builder Workshop** | Liste in den Einstellungen (`Datum|von|bis|Titel|Preis|Plätze|Ort|Link|Karte`): 09.01.2027 ONIX Foil Repair Workshop (CHF 100), 26.06.2027 Builder Workshop (CHF 300) | je Workshop | je Workshop |
| **Power-Pumper Cap** (WakeThief Challenge, ≥ 1 Minute pumpen) | jederzeit; Ausrüstung, Farbe, Video-Link, Zustimmung Pflicht, Nummer freiwillig; Versandadresse Pflicht | Unkostenbeitrag CHF 10 inkl. Versand | – |
| **Privatlektion** | Wunschdatum und Startzeit, Status «Anfrage», im Backend bestätigen | CHF 150 je Stunde für die erste Person, jede weitere + 40, Material + 40, Neopren + 10 je Person | bis 4 Personen |

`?angebot=indoor|see|workshop|privat|cap` wählt ein Angebot vor (für Knöpfe in
Beiträgen). Termine, Zeiten, Preise, Plätze, Schulferien und Workshops stehen
in «Buchungen → Einstellungen».

Das Angebot wählt man im Formular per Dropdown; darunter erscheint nur die
Beschreibung des gewählten Angebots, mit Links (neuer Tab): Indoor → Pool auf
Google Maps (`karte_indoor`) + Blogpost (`info_indoor`), See → Spot auf
Google Maps (`karte_see`) + Blogpost (`info_see`), Workshop → Beitrag je
Workshop (Feld *Link* der Workshop-Zeile), Cap → Challenge-Seite.

## Ablauf

1. Angebot und Termin wählen (nur Termine mit freien Plätzen, buchbar bis 12 h
   vorher), Teilnehmer mit Optionen (eigenes Material, Neoprenanzug) und – bei
   Indoor, See und Privatlektion Pflicht – Alter, Grösse, Gewicht, Geschlecht;
   Kontakt mit Anrede (Frau/Herr → «Liebe/Lieber Vorname» in der Mail).
   Bei der ersten Buchung entsteht ein WordPress-Konto (E-Mail = Benutzername,
   Passwort im Formular); danach Anmeldung oben auf `/book`, Kontaktdaten
   vorausgefüllt, «Meine Buchungen» mit Rechnungslink.
2. Der Server prüft die Plätze nochmals unter `GET_LOCK` (MySQL).
3. Mail an den Kunden mit Swiss-QR-Rechnung (PDF, SIX IG 2.3; Adresse des
   Kunden freiwillig), Kartenlink zum Ort (Einstellung je Angebot, Workshop:
   9. Feld) und WhatsApp-Gruppenchat-Link (Einstellung je Angebot); Meldung an
   die Benachrichtigungsadresse. Absender und Reply-To immer
   `zdavatz@gmail.com`, Versand über Gmail-SMTP (smtp.gmail.com:465) mit dem
   App-Passwort aus den Einstellungen (Option `ptbook_smtp_pass`, nie im Code);
   ohne Passwort sendet WordPress selbst (landet bei @gmail.com-Absender im
   Spam). Knopf «Testmail» in den Einstellungen.
4. Privatlektion: zuerst nur «Anfrage erhalten»; «Bestätigen» im Backend
   schickt die Bestätigung mit Rechnung.

Das Rechnungs-PDF ist über einen Link mit Zufallstoken erreichbar (kein Konto
nötig). Ohne Zahlungsempfänger und IBAN gehen Buchungen ohne Rechnung hinaus;
die IBAN trägt der Kontoinhaber selbst in den Einstellungen ein.

## Backend «Buchungen»

Liste (Kommende, Anfragen, Unbezahlt, Alle, Stornierte) mit Teilnehmern und
Optionen, «bestätigen», «bezahlt», «stornieren» (Plätze werden frei),
«Mail erneut senden», Belegung je Termin, CSV-Export (eine Zeile je
Teilnehmer), Einstellungen. Buchungen von vor der QR-Einrichtung bekommen die
Zahlungsreferenz beim nächsten Rechnungsabruf nachträglich.

## Schnittstelle für pegelstand `welcome`

`GET /wp-json/ptbook/v1/buchungen?seit_id=N&angebot=indoor|see|workshop|cap`
mit Kopfzeile `X-PTBook-Token` (Token in den Einstellungen; lokal in
`~/.config/pegelstand/ptbook-token.txt`, nie im Repo). Liefert reservierte und
bezahlte Buchungen samt Teilnehmern, `Cache-Control: no-store` (der
WordPress.com-Edge-Cache lieferte sonst alte Listen). `src/book_import.rs`
hängt sie an die Formular-Sheets an (siehe `whatsapp/CLAUDE.md`).

## Installieren (WordPress.com, Atomic)

ZIP bauen (`cd wordpress && zip -r pumptsueri-book.zip pumptsueri-book`),
über den WordPress.com-Connector hochladen (`wpcom-plugin-upload-request`,
ZIP per curl, `wpcom-plugin-upload`, bei neuer Fassung `overwrite`) und
aktivieren; dann eine Seite `/book` mit dem Kurzcode anlegen. Block-Themes
rendern den Kurzcode vor `wp_enqueue_scripts`: Skripte werden deshalb auf
`init` registriert.
