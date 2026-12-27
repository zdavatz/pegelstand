# Pegelstand

CLI-Tool zur Abfrage von Gewässerdaten (Pegel, Temperatur, Wind, Wellen) für Pumpfoilen und Wingfoilen.

Standorte: Zürichsee, Silvaplana, Neuenburgersee, Urnersee, Greifensee, Ermioni (Griechenland).

## Datenquellen

- **BAFU / api.existenz.ch** — Pegelstände, Abfluss, Fluss-Temperaturen (237+ Stationen)
- **MeteoSwiss / SwissMetNet (SMN)** — Wind, Temperatur, Druck, Niederschlag, Strahlung (via api.existenz.ch)
- **InfluxDB (api.existenz.ch)** — Historische Daten ab 2001 (Hydro + SMN)
- **Wasserschutzpolizei Zürich (tecdottir)** — Zürichsee Wassertemperatur, Wetter (seit 2007)
- **Open-Meteo** — Wind, Temperatur, Wellen für Ermioni/Griechenland (Modell-Daten, kein API-Key)
- **Poseidon/HCMR** — Saronikos-Boje (Wind, Wellen, Wassertemp) — OAuth2-Registrierung nötig

## Installation

```bash
cargo build --release
```

## Befehle

### Messstationen suchen

```bash
pegelstand locations                    # Alle Stationen
pegelstand locations --filter Zürich    # Nach Name/Gewässer filtern
```

### Verfügbare Parameter

```bash
pegelstand parameters
```

### Aktuelle Messwerte

```bash
pegelstand latest -l 2209              # Zürichsee
pegelstand latest -l 2209,2099 -p height,temperature,flow
```

### Zürichsee-Pegel mit Reglement-Bewertung

```bash
pegelstand zurichsee
```

Zeigt den aktuellen Pegel und bewertet ihn anhand des Reglements 1977 für die Regulierung der Wasserstände des Zürichsees (Regulierlinie, Abflussgrenze 405.90 m).

### Historische Daten (InfluxDB)

```bash
pegelstand history -l 2209 -p height -r 3mo -e 1d    # Zürichsee, 3 Monate, täglich
pegelstand history -l 2135 -p temperature -r 1y -e 7d # Aare Bern, 1 Jahr, wöchentlich
pegelstand history -l 2143 -p flow -r 30d -e 1h       # Rhein, 30 Tage, stündlich
```

### Fluss-Temperaturen (alle Stationen)

```bash
pegelstand temperaturen                    # Sortiert nach Temperatur
pegelstand temperaturen --filter Aare      # Nur Aare-Stationen
pegelstand temperaturen --sort name        # Nach Name sortiert
pegelstand temperaturen --sort gewaesser   # Nach Gewässer sortiert
```

### Zürichsee Wetter &amp; Wassertemperatur (Wasserschutzpolizei)

Kombiniert automatisch beide Stationen: **Tiefenbrunnen (T)** und **Mythenquai (M)**.

- T: Wassertemp, Lufttemp, Windchill, Taupunkt, Feuchtigkeit, Wind, Böen, Beaufort, Windrichtung, Luftdruck
- M: Niederschlag, Sonnenstrahlung, Pegel

```bash
pegelstand seetemperatur --aktuell                     # Alle Werte (T+M kombiniert)
pegelstand seetemperatur                               # 3 Monate Tageswerte
pegelstand seetemperatur --datum 2026-04-08            # Alle 10-Min-Werte eines Tages (T+M)
pegelstand seetemperatur --start 2025-06-01 --end 2025-09-01  # Eigener Zeitraum
```

### Silvaplana — Wind, Wetter & Pegel

Daten von MeteoSwiss Station SIA (Segl-Maria, ~3 km vom Silvaplanersee) + BAFU Pegel 2073.

```bash
pegelstand silvaplana --aktuell                        # Aktuell: Wind, Temp, Druck, Strahlung, Pegel
pegelstand silvaplana --datum 2026-04-08               # Alle 10-Min-Werte eines Tages
pegelstand silvaplana                                  # 30-Tage-Übersicht (Tagesmax Wind/Böen)
pegelstand silvaplana --start 2025-06-01 --end 2025-08-31  # Eigener Zeitraum
```

### Sihlsee — Wind & Wetter

Daten von MeteoSwiss Station EIN (Einsiedeln, 1.8 km vom Sihlsee). Kein See-Pegel (Stausee Axpo/EWS).

```bash
pegelstand sihlsee --aktuell                           # Aktuell: Wind, Temp, Druck, Strahlung
pegelstand sihlsee --datum 2026-04-08                  # Alle 10-Min-Werte eines Tages
pegelstand sihlsee                                     # 30-Tage-Übersicht
```

### Ermioni (Griechenland) — Wind, Wetter & Wellen

Daten von Open-Meteo (Modell) + Open-Meteo Marine (Wellen). Optional: Poseidon/HCMR Saronikos-Boje.

```bash
pegelstand ermioni --aktuell                           # Aktuell: Wind, Temp, Böen
pegelstand ermioni                                     # Letzte 7 Tage (stündlich, Konsole)
pegelstand ermioni --start 2025-07-01 --end 2025-07-31 # Eigener Zeitraum
pegelstand ermioni --start 2026-04-10 --end 2026-04-17 --png           # SVG + PNG (2x Retina)
pegelstand ermioni --start 2026-04-10 --end 2026-04-17 --png --whatsapp "GROUP_JID@g.us"
pegelstand ermioni --start 2026-04-17 --end 2026-04-22 --png --whatsapp "GROUP_JID@g.us"  # 4 Tage + 1 Tag Forecast
pegelstand ermioni --start 2026-04-25 --end 2026-04-30 --png --bg ~/Pictures/foto.heic   # mit Hintergrundbild
```

5 SVG-Charts: Wind & Böen, Windrichtung (0–360°), Lufttemperatur, Wellenhöhe, Luftdruck. Ausgabe: SVG in `svg/`, PNG in `png/`. Am Ende jeder Linie wird der aktuelle Wert numerisch angezeigt.

Archive- vs. Forecast-API: Archive wird nur verwendet, wenn **beide** Daten älter als 2 Tage sind. Gemischte Zeiträume (Vergangenheit + Heute/Zukunft) laufen über die Forecast-API, die auch kürzlich Vergangenes per `start_date`/`end_date` liefert.

Poseidon/HCMR (Palea Fokea, Saronischer Golf): Registrieren unter https://auth.poseidon.hcmr.gr/auth/register/, Daten via https://apps.poseidon.hcmr.gr/webapp/poseidon_db/ (NetCDF per E-Mail).

**Station Palea Fokea** (37.72°N, 23.95°E, ~50 km NW von Ermioni):
- Lufttemperatur, Windgeschwindigkeit, Windrichtung, Luftdruck, Feuchtigkeit, Meeresspiegel
- 5-Minuten-Intervall, echte Messdaten (nicht Modell)

### HTML-Report generieren

```bash
# Interaktiver Report (Chart.js, für Browser)
pegelstand report --start 2026-03-25 --end 2026-03-26

# SVG-Report (kein JavaScript, für WhatsApp/Mail/Offline)
pegelstand report --start 2026-03-25 --end 2026-03-26 --svg

# Seen-Reports (Wind, Temp, Strahlung — MeteoSwiss)
pegelstand report --start 2025-05-01 --end 2025-09-30 --silvaplana      # Wingfoilen
pegelstand report --start 2025-05-01 --end 2025-09-30 --neuenburgersee  # Downwinden
pegelstand report --start 2025-05-01 --end 2025-09-30 --urnersee        # Föhn
pegelstand report --start 2025-05-01 --end 2025-09-30 --greifensee     # Pumpfoilen
pegelstand report --start 2025-05-01 --end 2025-09-30 --sihlsee      # Pumpfoilen
pegelstand report --start 2025-05-01 --end 2025-09-30 --ermioni       # Wingfoilen GR

# Eigene Ausgabedatei
pegelstand report --start 2026-03-25 --end 2026-03-26 --svg -o bericht.html
```

**Seen-Reports** (Silvaplana, Neuenburgersee, Urnersee):

| See | MeteoSwiss | BAFU Pegel | Typisch für |
|-----|------------|------------|-------------|
| `--silvaplana` | SIA (Segl-Maria) | 2073 | Wingfoilen (Maloja-Wind) |
| `--neuenburgersee` | PAY (Payerne) | 2154 (Grandson) | Downwinden |
| `--urnersee` | ALT (Altdorf) | 2025 (Brunnen) | Föhn-Sessions |
| `--greifensee` | PFA (Pfaffikon ZH) | 2082 | Pumpfoilen |
| `--sihlsee` | EIN (Einsiedeln) | 2609 (Alp Zufluss) | Pumpfoilen |
| `--ermioni` | Open-Meteo | — | Wingfoilen GR |

Alle Reports enthalten:
- Charts: Wind/Böen, Windrichtung, Temperatur, Luftdruck, Sonnenstrahlung
- Automatischer InfluxDB-Fallback für Daten älter als ~30 Tage (stündlich aggregiert)
- Klickbare Google Maps Links zu allen Messstationen (neuer Tab)
- Webcam-Links pro Standort (neuer Tab)
- Neuen See hinzufügen: nur ein `LakeConfig`-Eintrag

Zürichsee-Report enthält:
- Statistik-Karten (Min/Max Wassertemp, Windchill, Böen, Beaufort, Luftdruck)
- Charts: Temperaturverlauf, Wind/Böen, Windrichtung, Luftdruck, Pegel
- Vollständige Datentabelle (alle 10-Minuten-Messwerte)
- Quellenangabe pro Feld (T = Tiefenbrunnen, M = Mythenquai)
- Klickbare Google Maps Links zu allen Messstationen

| Modus | Dateigrösse | JavaScript | WhatsApp | Interaktiv |
|-------|-------------|------------|----------|------------|
| Chart.js | ~244 KB | ja | nein | ja (Hover) |
| `--svg` | ~124 KB | nein | ja | nein |

### Standalone SVG (Zürichsee)

Reine SVG-Datei mit Temperatur, Pegelstand, Wind/Böen, Windrichtung und Luftdruck — kein HTML, kein JavaScript. Ideal für Einbettung, WhatsApp, E-Mail.

```bash
pegelstand svg                                             # Letzte 5 Tage (Standard)
pegelstand svg --start 2026-04-01 --end 2026-04-10         # Eigener Zeitraum
pegelstand svg -o mein_chart.svg                           # Eigene Ausgabedatei
pegelstand svg --start 2026-04-10 --end 2026-04-11 --png   # SVG + PNG (für WhatsApp)
pegelstand svg --start 2026-04-10 --end 2026-04-11 --png --whatsapp "GROUP_JID@g.us"  # PNG an WhatsApp-Gruppe senden
pegelstand svg --start 2026-04-25 --end 2026-04-30 --png --bg ~/Pictures/foto.heic  # mit Hintergrundbild
```

Ausgabe: SVG im `svg/`-Verzeichnis, PNG im `png/`-Verzeichnis. PNG wird mit 2x Auflösung (Retina) via `resvg` gerendert. Datumsformat: dd.mm.yyyy. Quellen: Tiefenbrunnen (T) + Mythenquai (M).

5 Charts: Temperatur (Wasser + Luft), Pegelstand, Wind & Böen, Windrichtung (0–360°, Punkte), Luftdruck. X-Achsen-Labels: erstes Label linksbündig, letztes rechtsbündig — kein Abschneiden am SVG-Rand. Am Ende jeder Linie wird der aktuelle Wert numerisch angezeigt.

`--bg <pfad>` (`svg` und `ermioni`) bettet ein Bild als Diagramm-Hintergrund ein (HEIC/JPEG/PNG/WebP, longest-side auf 1500px verkleinert, opacity 0.25). Konvertierung läuft über macOS `qlmanage`, das die HEIC-`irot`-Box korrekt anwendet (sips ignoriert sie und liefert sideways-rotierte Bilder).

### Standalone SVG (Palea Fokea / Poseidon)

SVG-Chart aus NetCDF-Daten der Poseidon/HCMR-Station Palea Fokea (Saronischer Golf). Pure Rust NetCDF3-Parser, keine C-Abhängigkeiten.

```bash
pegelstand paleafokea                                      # Neueste .nc Datei aus poseidon_data/
pegelstand paleafokea --file poseidon_data/meine_datei.nc  # Bestimmte Datei
pegelstand paleafokea --png                                # SVG + PNG (2x Retina)
pegelstand paleafokea --png --whatsapp "GROUP_JID@g.us"    # PNG an WhatsApp senden
```

### Ofenpass / Val Müstair: Schneehöhe (SLF IMIS)

Schneehöhe und Wetter der letzten 24 Stunden von der SLF-Messstation **OFE2 Murtaröl** (2359 m ü.M., bei Buffalora am Ofenpass), über die öffentliche [SLF Measurement API](https://measurement-api.slf.ch/public/api/imis/station/OFE2/measurements). Die API liefert immer die letzten 24 h in 30-Minuten-Schritten.

```bash
pegelstand muestair                  # Schneehöhe, Änderung 24 h, Min/Max, Temperatur, Wind
pegelstand muestair --alle           # zusätzlich alle 30-Minuten-Werte
pegelstand muestair --station OFE1   # andere IMIS-Station (OFE1 Piz Dora misst nur Wind)
```

Als PDF (A4 quer) mit einer Lagekarte (swisstopo-Landeskarte mit Höhenkurven, inkl. Nachbarstation OFE1 Piz Dora den Liften des Skigebiets Minschuns in Pink, aus OpenStreetMap, grünen Pfeilen für den mittleren Wind der letzten Nacht, 22–06 Uhr, und anklickbaren Links pro Station: SLF-Stationsbeschrieb, map.geo.admin.ch, Messwerte-JSON) und den aktuellen Messwerten:

```bash
cargo run --release --bin imisstation           # → schnee/IMIS_OFE2_Murtaroel.pdf
cargo run --release --bin imisstation -- OFE1   # andere Station
```

5 Charts: Lufttemperatur, Meeresspiegel, Windgeschwindigkeit, Windrichtung (0–360°), Luftdruck. Datenquelle: NetCDF-Dateien von [POSEIDON/HCMR](https://apps.poseidon.hcmr.gr/webapp/poseidon_db/).

### Rechtsgrundlagen-Dossier (Pumpfoilen am Zürichsee)

Eigenständiges Programm `rechtsgrundlagen`, das ein PDF mit den anwendbaren Rechtsgrundlagen für das Pumpfoilen auf dem Zürichsee erzeugt — vom Bundesrecht (BSG, Binnenschifffahrtsverordnung BSV) über das interkantonale Recht und das kantonale Recht (inkl. neuem Wassergesetz, in Kraft ab 1.6.2026) bis zum städtischen Recht, samt der «gelben Zone» (Sperrfläche) und der Ausnahmefrage. Enthält auch den Präzedenzfall Greifensee (Abschnitt 7.4): Der kantonale Rechtsdienst hielt fest, dass für die vom AWEL aufgestellte Verbotstafel am Ruderclub-Steg keinerlei gesetzliche Grundlage besteht — der Steg steht jedermann offen, die Konzession räumt dem Ruderclub keine Benutzungspriorität ein. Begleitdokument zur Schriftlichen Anfrage GR Nr. 2026/250.

```bash
cargo run --release --bin rechtsgrundlagen   # → recht/Rechtsgrundlagen_Pumpfoiling_Zuerichsee.pdf
FONT_DIR=/usr/share/fonts/dejavu cargo run --release --bin rechtsgrundlagen
```

Reines Rust ohne Chrome (PDF via `genpdf`, DejaVu Sans eingebettet). Alle 17 Quell- und Gesetzes-URLs (fedlex, zh.ch/zhlex, stadt-zuerich.ch, das Geschäft + die Anfrage) sind **anklickbar** — die Links werden nachträglich mit `lopdf` als `/Link`-Annotationen über die jeweilige URL-Zeile gelegt, da `genpdf` selbst keine Hyperlinks setzt.

### Teaching-Guide «How I Teach Pumpfoiling» (9 Sprachen)

Eigenständiges Programm `teaching`, das den Pumpfoil-Lehr-Guide von Zeno Davatz («No ambitions, no expectations.», Bauch-Knie-Füsse-Progression) als PDF erzeugt — in **9 Sprachen**, je ein PDF: Englisch (Original), Deutsch, Französisch, Italienisch, Spanisch, Chinesisch, Japanisch, Koreanisch und Griechisch. Alle Fassungen haben dieselbe Struktur und dieselben **13 anklickbaren Links** (pump.zuerich, Instagram, die Belly-Knee-Feet-, ADHD- und Therapie-Posts, Boardtales-Video, Up-On-Foil-Podcast, TotalSUP-Interview, Schulung, Pool Pump Zürich, ONIX Pump Starter Packs).

```bash
cargo run --release --bin teaching           # → teaching/How_I_Teach_Pumpfoiling*.pdf (alle 9 Sprachen)
cargo run --release --bin teaching -- ZH JA  # nur einzelne Sprachen
```

Reines Rust (genpdf + lopdf, wie das Rechtsgrundlagen-Dossier). Die Texte liegen pro Sprache in `src/bin/teaching/texts_xx.rs`; Struktur und Link-Reihenfolge sind in `main.rs` fixiert. Chinesisch/Japanisch/Koreanisch brauchen einen CJK-Font (`$CJK_FONT`, Standard: macOS Arial Unicode; kleines Subset via `teaching/make_cjk_subset.py`) und werden mit eigener Zeilenumbruch-Logik (Kinsoku) gesetzt, da `genpdf` nur an Leerzeichen umbricht.

### Bojendistanzmessung (GPS → PDF-Report)

Eigenständiges Programm `bojendistanz`, das aus einem oder mehreren **u-blox-GPS-Logs (CSV)** einen einseitigen PDF-Report mit Karte und Kennzahlen erzeugt — gebaut für die Distanzmessung zwischen Bojen beim Seebad Zollikon.

```bash
cargo run --release --bin bojendistanz                       # Standard-CSVs in messung/, Google-Satellit
cargo run --release --bin bojendistanz -- a.csv b.csv c.csv  # eigene Logs (mehrere = mehrere Tracks)
cargo run --release --bin bojendistanz -- a.csv --osm        # OSM-Basemap (ohne Maps-Key)
```

- **Mehrere Messungen** werden als farbige Tracks auf **eine** Karte gelegt. Die Track-Endpunkte werden zu **Bojen geclustert** (Nord→Süd nummeriert); jede Messung ist mit ihrem Bojen-Paar und ihrer Distanz A→B beschriftet, und der Report summiert die aufeinanderfolgenden Bojen-Abstände zur **Gesamt-Bojenlinie**. So ergeben drei ~50–58 m-Segmente die volle >100 m lange Bojenlinie.
- **Kennzahlen je Messung**: Distanz A→B (Haversine), zurückgelegte Wegstrecke, Höchst-/Tiefstgeschwindigkeit, Uhrzeit (lokal/MESZ) und Messdauer.
- **Basemap**: standardmässig **Google-Satellit** (Maps Static API), sonst **OpenStreetMap-Kacheln** (`--osm` bzw. automatisch ohne Key). Beide nutzen dieselbe Web-Mercator-Projektion, daher sind Massstabsbalken, Track und Luftbild stets konsistent.
- **Google-Key**: aus `$GOOGLE_MAPS_STATIC_KEY` oder `~/.config/pegelstand/maps-static-key.txt` (gitignored, **nie committet**). Der Static-Maps-Aufruf liefert das Google-/Bildquellen-Impressum bereits eingebrannt mit.
- Reines Rust: Karte als SVG (Luftbild + Tracks + Bojen + Massstab + Legende) → `resvg` → PNG (Alpha via `image`-Crate entfernt, da `genpdf`/`printpdf` keine Alpha-PNGs mögen) → PDF via `genpdf` (Feature `images`). Ausgabe: `messung/Bojendistanz_<Ort>.pdf` (+ `messung/bojendistanz_map.png`). Beispiel-CSVs und -PDF liegen in `messung/`.

#### WhatsApp-Integration

Das PNG kann direkt an eine WhatsApp-Gruppe gesendet werden via [Baileys](https://github.com/WhiskeySockets/Baileys) (WhatsApp Web Protokoll, Node.js ≥ 22).

```bash
pegelstand whatsapp login                                    # 1x QR-Code scannen
pegelstand whatsapp groups                                   # Gruppen-JIDs anzeigen
pegelstand whatsapp leave "GROUP_JID@g.us"                   # Gruppe verlassen
pegelstand svg --png --whatsapp "GROUP_JID@g.us"             # Generieren + senden
node whatsapp/send-doc.mjs <jid-oder-nummer> <pfad> [caption]  # beliebige Datei (PDF/CSV/...) senden
```

Beim ersten `login` wird ein QR-Code im Terminal angezeigt — mit WhatsApp scannen (Einstellungen → Verknüpfte Geräte). Die Session wird in `whatsapp/auth/` gespeichert. npm-Abhängigkeiten werden automatisch installiert.

`node whatsapp/login-qr.mjs [--force]` ist eine Login-Variante, die den QR-Code zusätzlich als PNG (`/tmp/wa-login-qr.png`) rendert und in einem Fenster (`feh`, Fallback `xdg-open`) öffnet — praktisch, wenn der ASCII-QR im Terminal schwer scannbar ist. `--force` löscht die alte Session zuerst.

**SMS-Fallback:** Ist eine Nummer weder auf WhatsApp noch auf Signal erreichbar, verschickt `check-and-send.mjs` den Text per SMS über [aspsms.com](https://www.aspsms.com) (`whatsapp/send-sms.mjs`, Prepaid-Credits). Zugangsdaten, Absendernummer und Unterschrift liegen ausserhalb des Repos in `~/.config/pegelstand/aspsms.txt`. Manuell: `node whatsapp/send-sms.mjs <nummer> <text>`, Guthaben: `node whatsapp/send-sms.mjs --credits`.

**Verbindungsfehler 405 ("Connection Failure") / Skripte geben nichts aus:** Die Skripte holen die aktuelle WhatsApp-Web-Version mit `fetchLatestWaWebVersion()` (seit 06.12.2026). Das frühere `fetchLatestBaileysVersion()` liefert 404 und fällt auf eine veraltete, eingebaute Version zurück, die WhatsApp mit 405 ablehnt. Die Session in `whatsapp/auth/` bleibt dabei gültig — kein neuer Login nötig.

`send-doc.mjs` akzeptiert sowohl Group-JIDs (`...@g.us`) als auch reine Telefonnummern (`41787496544` → automatisch zu `41787496544@s.whatsapp.net`). Bilder werden als `image:` gesendet, alles andere als `document:`. Längeres 5-Min-Verbindungs-Timeout und 10-Sek-Exit-Delay nach dem Send, damit der asynchrone `creds.json`-Write fertig ist.

### Pump Tsüri — Willkommens-Nachrichten an neue Pumper

Liest ein Google-Formular, filtert neue Einträge (Diff gegen lokale SQLite-DB) und schickt jedem neuen Eintrag eine personalisierte WhatsApp-Nachricht. Anmeldungen, die **nicht auf WhatsApp** sind, bekommen die Nachricht stattdessen automatisch **per E-Mail** (siehe unten). Neue Anmeldungen mit **ungültiger/zu kurzer Handynummer** (z.B. eine Ziffer fehlt, oder ein Name im Nummernfeld), aber gültiger E-Mail, werden ebenfalls **per E-Mail** angeschrieben — mit der Bitte, die korrekte WhatsApp-Nummer nachzureichen — statt still verworfen zu werden. Für Varianten mit festem Kurstag (`pumper`, `in`) landet jeder frisch begrüsste Schüler zusätzlich als **Termin in Zenos Google-Kalender** (siehe „Kalendereintrag pro Neu-Anmeldung" unten). Bei `pumper` und `indoor` werden ausserdem zu Beginn jedes Laufs alle Zeilen mit **Lektionsdatum vor heute** aus dem Tab „Antwort" in den Tab **„Vergangene Lektionen"** verschoben (siehe „Vergangene Lektionen archivieren" unten). Vorkonfigurierte Varianten mit jeweils eigener DB (ein blankes `welcome` prüft Pumper + Schnupper zusammen):

| Variante | Sheet | DB | Nachricht | PNG |
|----------|-------|------|-----------|-----|
| (Standard) | Pump-Tsüri Anmeldung | `whatsapp/contacts.db` | "Hallo {first}! Willkommen bei Pump Tsüri! Anbei die Wassertemperatur vom Zürichsee der letzten 3 Tage." | 3-Tage Zürichsee-Wassertemperatur |
| `pp` (Power Pumper) | 1-Minute-Achievement Sheet | `whatsapp/contacts_pp.db` | "Herzliche Gratulation zur erreichten Minute \"{first}\"! Bitte twinte mir noch CHF 10.- dann legen ich dir die Mütze auf die Post. Gruss Zeno" | — |
| `build` (Build & Pump Event) | Build-&-Pump-Event Anmeldung | `whatsapp/contacts_build.db` | "Welcome to the build and pump event {first}." | — |
| `hitachi` (Hitachi Pumpfoil Event) | Hitachi-Event Anmeldung | `whatsapp/contacts_hitachi.db` | "Hallo {first}, deine Anmeldung zum Hitachi Pumpfoil Event … ist bestätigt." | — |
| `schnupper` (Schnupperkurs-Anfrage) | Schnupperkurs-Formular | `whatsapp/contacts_schnupper.db` | "Hallo {first} … Die erste Lektion schulen wir ab sofort bis April 2027 nur indoor im warmen Pool: vom Freitag, 23.10.2026 bis 23.04.2027 …" (Link zum Indoor-Anmeldeformular; während der Indoor-Saison ohne See-Terminwahl) | — |
| `wr` / `workshop` (ONIX Foil Repair Workshop) | Foil-Repair-Workshop-Formular | `whatsapp/contacts_workshop.db` | "Hi {first}! Thanks for signing up for the ONIX Foil Repair Workshop on Saturday, 9.1.2027 at 12pm at the Spielbaracke in Zürich …" (englisch; Datum pro Workshop im Preset anpassen; neue Teilnehmer werden direkt in die WhatsApp-Gruppe *ONIX Builders* aufgenommen, die Mail enthält zusätzlich deren Einladungslink; auch frühere Teilnehmer werden bei einer neuen Anmeldung wieder begrüsst — massgebend ist der Zeitstempel der Formularzeile; vergangene Workshops liegen im Tab „done“) | — |
| `in` / `indoor` (Indoor Pool-Pumpen) | Indoor Pumpfoil, SSA Riedtli | `whatsapp/contacts_indoor.db` | "Hallo {first}! Willkommen beim Indoor Pool-Pumpen in der SSA Riedtli … Lektion am {date} von 12.15 bis 13.15 Uhr … Indoor-Saison vom 23.10.2026 bis 23.04.2027, immer am Freitag …" | — |

```bash
pegelstand welcome --dry-run          # zeigt, was getan würde — keine Sends, kein DB-Insert
pegelstand welcome                    # Pumper-Variante: PNG + Willkommen
pegelstand welcome pp                 # Power-Pumper-Variante: Twint/Mütze-Nachricht
pegelstand welcome build              # Build-&-Pump-Event-Variante: Text-only Welcome
pegelstand welcome hitachi            # Hitachi-Event-Variante: Bestätigungstext
pegelstand welcome schnupper          # Schnupperkurs-Anfragen: Verweis auf die Indoor-Saison
pegelstand welcome in                 # Indoor Pool-Pumpen (SSA Riedtli), Fr 12.15–13.15 Uhr, Saison 23.10.2026–23.04.2027
pegelstand welcome --mark-existing    # Alle aktuellen Einträge als 'schon begrüsst' markieren, ohne Versand (Backfill)
pegelstand welcome pp --mark-existing # Dito für die Power-Pumper-DB
pegelstand welcome pp --regen-docs                  # OneDrive-Mütze-Dokumente für ALLE registrierten pp-Kontakte neu erzeugen (kein Versand)
pegelstand welcome pp --regen-docs --regen-rows 132 # Nur für bestimmte Zeilen-Indizes
pegelstand sync-contacts              # Voller Name; "welcome" ist nur ein Alias
```

Flags (alle optional, Preset liefert sinnvolle Defaults):
- `--sheet <URL>` — anderes Sheet
- `--db <name>` — DB-Dateiname unter `whatsapp/` (z.B. `contacts_test.db` für einen Test-Lauf)
- `--welcome "..."` — eigener Text (Platzhalter `{first}`, `{last}`, `{name}`)
- `--mobile-col C --first-col J --last-col D` — Spalten-Buchstaben (jede Variante hat eigene Defaults)
- `--days N` — Tage zurück für den PNG-Chart (Standard 3, nur Pumper-Variante)
- `--no-image` — PNG-Versand überspringen
- `--cc 41` — Default-Ländercode für Nummern ohne `+`
- `--mark-existing` — kein Versand; alle aktuell offenen Einträge werden in die `contacts`-Tabelle geschrieben
- `--dry-run` — keine WhatsApp-Aufrufe, keine `contacts`-Inserts (Submissions werden trotzdem gespiegelt)
- `--regen-docs` — nur `pp`: OneDrive-Mütze-Dokumente für bereits registrierte Kontakte (neu) erzeugen, **ohne** WhatsApp-Versand. Nützlich, wenn der OneDrive-Login beim ursprünglichen Lauf fehlschlug oder Dokumente nachgeneriert werden sollen.
- `--regen-rows "132,135"` — komma-separierte Zeilen-Indizes (1-basiert) für `--regen-docs`; leer = alle registrierten Kontakte
- `--with-whatsapp` — zusätzlich zur E-Mail auch per WhatsApp begrüssen (siehe unten; Standard ist E-Mail-only)
- `--force-email` — veraltet, wirkungslos: E-Mail ist seit 18.07.2026 der Standard. Wird nur noch akzeptiert, damit bestehende Skripte nicht brechen.

#### Erstkontakt läuft immer per E-Mail

`welcome` und `welcome pp` verschicken die Willkommensnachricht **immer per E-Mail** — an jede Neu-Anmeldung mit E-Mail-Adresse, unabhängig davon, ob die Nummer auf WhatsApp registriert ist. WhatsApp wird nur mit `--with-whatsapp` zusätzlich angesprochen.

**Grund:** WhatsApp verwirft Erst-Nachrichten an Personen, die uns noch nie geschrieben haben — **stillschweigend**. Der Gruppen-Beitritt scheitert laut mit `account_reachout_restricted`, der DM-Versand dagegen liefert *gar keine* Quittung (nicht einmal `SERVER_ACK`), während `onWhatsApp()` weiterhin `exists: true` meldet. Registriert heisst also nicht erreichbar. Am 18.07.2026 an derselben Nummer in beide Richtungen nachgewiesen: vor ihrer ersten Nachricht kam nichts an, wenige Minuten nachdem sie geschrieben hatte, lief derselbe Versand über `SERVER_ACK → DELIVERY_ACK → READ`. Baileys war dabei aktuell (`7.0.0-rc13` = npm `latest`) — es ist WhatsApp-Policy, kein Bug.

**Signal-Ausweichweg (seit 08.11.2026):** Ist eine Nummer beim WhatsApp-Versand (`check-and-send.mjs`) **nicht auf WhatsApp**, geht dieselbe Nachricht (inkl. Bild) automatisch per **Signal** raus — via [`signal-cli`](https://github.com/AsamK/signal-cli), verknüpft als Zweitgerät von Zenos Signal-Konto. Einmalige Einrichtung: `signal-cli` (Java-Build, braucht Java ≥ 25; der Native-Build verlangt eine x86-64-v3/AVX2-CPU) nach `~/.local/bin/signal-cli`, dann `whatsapp/signal-link.sh` (QR in Signal → Einstellungen → Verknüpfte Geräte → „+" scannen, ca. 1 Min. gültig). Die Kontonummer landet in `~/.config/pegelstand/signal-account.txt` (ausserhalb des Repos). Ohne diese Datei ist der Ausweichweg inaktiv; `WA_NO_SIGNAL=1` schaltet ihn ab. Ergebnis im `out.json`: `signal: true` bzw. `signalError`.

Damit die Neu-Anmeldung trotzdem im WhatsApp-Kanal landet, hängt die E-Mail einen **Gruppen-Einladungslink** an — ein Tipp genügt zum Beitritt. Welche Datei angehängt wird, ist pro Variante über das Preset-Feld `wa_invite_file` einstellbar (Standard `whatsapp/email-wa-invite.txt` → *Pump Tiefenbrunnen*; `indoor` nutzt `email-wa-invite-indoor.txt` → *Friday Pool Pump*). Alle diese Dateien sind via Glob `whatsapp/email-wa-invite*.txt` gitignored — wie `email-signature.txt` **nie committen**: ein Gruppenlink ist ein Zugang, wer ihn hat, kommt rein. Fehlt die Datei, bleibt die Mail einfach ohne diesen Absatz.

Der Invite gehört zur **Schulung** (`pumper`/`schnupper`). Beim **Power Pumper** (`welcome pp`) wird er seit 20.08.2026 **nicht** angehängt (`append_wa_invite: false`): dort geht es um die erreichte Minute und den Mützen-Versand, nicht ums Beitreten der Lektions-Gruppe.

**Der Gruppenbeitritt genügt** (nachgewiesen am 18.07.2026): Wer in der Gruppe ist, erreicht der DM-Versand — *ohne* dass die Person je geschrieben hat. Belege: Matthieu (beigetreten, in der Gruppe geschrieben) → `READ (4)`; **Filippo und Rossella (beigetreten, nie geschrieben) → `DELIVERY_ACK (3)`** — das entscheidende Paar. Der frühere `wa.me`-Link mit vorausgefülltem Emoji (bis 18.07.2026) funktionierte ebenfalls, war aber umständlicher: er verlangte von jeder Person eine Nachricht, der Gruppenlink verlangt nur einen Tipp.

**Vorbehalt:** Der Fall „still beigetreten" stützt sich auf zwei Personen an einem Tag. Nicht restlos ausgeschlossen ist, dass der Block teilweise rate-/reputationsbasiert ist — die Juni-Drops kamen im Schwung, alle Sendungen vom 18.07. gingen einzeln und zeitlich verteilt raus. Bleibt ein `--with-whatsapp`-Versand an ein Gruppenmitglied ohne Quittung, ist diese Annahme zu revidieren.

#### Hinweis auf die Indoor-Saison

Der Welcome-Text von `pumper` (WhatsApp und E-Mail) endet mit einem Hinweis auf das Indoor Pool-Pumpen: „Vom Freitag, 23.10.2026 bis 23.04.2027 schulen wir auch indoor im warmen Pool (SSA Riedtli, Zürich, jeden Freitag 12.15–13.15 Uhr)" samt Link zum Indoor-Anmeldeformular. Die **erste Lektion wird bis April 2027 nur indoor geschult**: der `schnupper`-Text sagt genau das und verweist auf das Indoor-Anmeldeformular (ohne den Link zur See-Terminwahl). Der `indoor`-Text nennt die Saisondaten ebenfalls. Das gilt **bis und mit 23.04.2027**: danach schaltet `welcome` automatisch zurück — `schnupper` schickt wieder den Link zur See-Terminwahl, `pumper` lässt den Indoor-Zusatz weg. Für die nächste Indoor-Saison müssen die Daten in den `WelcomePreset`-Texten und das Enddatum in `src/main.rs` angepasst werden.

**Keine Lektionen in den Zürcher Schulferien.** Die Indoor- und Schnupper-Texte sagen das ausdrücklich („ausser in den Zürcher Schulferien"). In der Saison 2026/27 fallen damit diese Freitage aus (Ferienplan der Stadt Zürich): 25.12.2026 und 01.01.2027 (Weihnachtsferien 21.12.–01.01.), 19.02. und 26.02.2027 (Sportferien 15.–26.02.) sowie Karfreitag 26.03.2027. Die Herbstferien (05.–16.10.2026) liegen vor dem Saisonstart, die Frühlingsferien (26.04.–07.05.2027) direkt nach dem letzten Termin vom 23.04.2027. Das Datum einer Anmeldung wird vom Tool nicht gegen die Ferien geprüft.

#### Vergangene Lektionen archivieren (`pumper` und `indoor`)

Jeder `pegelstand welcome` / `welcome pumper`-Lauf verschiebt **vor** der Verarbeitung alle Zeilen des Tabs „Antwort", deren Lektionsdatum (Spalte H) **vor dem heutigen Tag** liegt, in den Tab **„Vergangene Lektionen"**. `welcome in` macht dasselbe im Indoor-Sheet (Tab „Formularantworten 1" → Tab „Vergangene Lektionen" im selben Spreadsheet). Ablauf bei beiden: (Append unten, danach Löschen in „Antwort", Ausgabe `Archiv: N vergangene Lektion(en) nach 'Vergangene Lektionen' verschoben.`). Heutige Lektionen bleiben stehen. „Antwort" enthält so immer nur kommende Lektionen; Zeilen ohne parsebares Datum werden nie angefasst.

Die Begrüssungs-Deduplizierung hängt an der WhatsApp-JID in der SQLite-DB, nicht an der Sheet-Zeile — gelöschte Zeilen lösen **keine** erneute Begrüssung aus. Übersprungen wird das Archivieren bei `--dry-run` und bei den Sonderläufen (`--invoice`, `--announce`, `--regen-docs`, `--mark-existing`), damit z.B. `--invoice` die Lektion von gestern noch in „Antwort" findet. Schlägt das Löschen nach erfolgreichem Kopieren fehl, wird das ausdrücklich gemeldet (mögliche Duplikate im Archiv, manuell prüfen). Voraussetzung: das Sheet ist mit dem Service-Account als **Bearbeiter** geteilt (der Lauf holt den Token mit dem Schreib-Scope `spreadsheets`). Konfiguriert per `archive_tab` im `WelcomePreset` (`pumper` und `indoor`); alle anderen Varianten haben `None`. Der Archiv-Tab muss im jeweiligen Spreadsheet existieren.

#### Begrüsste Power Pumper archivieren (`pp` → Tab „Versendet")

Das Power-Pumper-Formular hat kein Lektionsdatum. Deshalb verschiebt `welcome pp` zu Beginn jedes Laufs alle Zeilen in den Tab **„Versendet"**, deren Kontakt **schon in einem früheren Lauf** begrüsst wurde (Nummer bzw. E-Mail bereits in `contacts_pp.db`). Die im aktuellen Lauf neu Begrüssten bleiben bis zum nächsten Lauf im Formular-Tab stehen, sodass dort immer nur die neuesten Einträge sichtbar sind. Zeilen mit ungültiger Nummer und ohne E-Mail (nie erreichbar) wandern erst nach 14 Tagen ins Archiv, damit eine frische Fehl-Anmeldung noch im Bericht auftaucht. Ausgabe: `Archiv: N bereits begrüsste Zeile(n) nach 'Versendet' verschoben.` Übersprungen bei `--dry-run` und den Sonderläufen. Konfiguriert per `greeted_archive_tab` im `WelcomePreset` (nur `pp`).

Weil sich dadurch Zeilennummern verschieben, prüft `--regen-docs` vor dem Neuerzeugen eines Mützen-Dokuments, ob der Name in der gespeicherten Zeile noch passt, und überspringt die Person sonst mit einem Hinweis. Für bereits archivierte Power Pumper steht die Adresse im Tab „Versendet".

#### Kalendereintrag pro Anmeldung (Google Calendar)

`welcome` (Pumper) und `welcome in` (Indoor) legen für **jeden frisch begrüssten Schüler** automatisch einen Termin in Zenos Google-Kalender an (`src/calendar.rs`): Titel `Pumpfoil – Vorname Nachname · +41…` bzw. `Indoor Pumpen – Vorname Nachname · +41…`, Kurstag aus der Datum-Spalte (H), Uhrzeit fix pro Variante (Pumper 07:00–08:00 am Zürichsee, Indoor 12:15–13:15 SSA Riedtli), Zeitzone Europe/Zurich. Name und Telefonnummer stehen zusätzlich in der Beschreibung; es werden **keine Teilnehmer eingeladen** — der Schüler bekommt keine Kalender-Mail.

Der Eintrag ist **idempotent**: jedes Event trägt `extendedProperties.private.pegelstand_phone`; vor dem Anlegen wird der Kurstag darauf abgefragt, ein bereits vorhandener Termin wird übersprungen (`übersprungen (schon vorhanden)`). Ein aus der DB gelöschter und erneut begrüsster Kontakt erzeugt so keinen Doppel-Termin. Varianten ohne festen Kurstag (`schnupper`, `pp`, `build`, `hitachi`) legen bewusst nichts an.

**Wiederbucher:** Meldet sich jemand, der schon begrüsst wurde, für ein weiteres Datum an, gibt es keine neue Begrüssung, aber bei jedem Lauf einen Termin für jedes kommende Datum im Formular-Tab — auch wenn sonst „Nichts zu tun" ist (`Kalender (Wiederbucher): 1 Termin(e) eingetragen.`). Bestehende Termine (gleiche Nummer, gleicher Tag) werden still übersprungen.

Auth läuft über dieselbe Service-Account wie Sheets (`whatsapp/google-sa.json`, Scope `calendar.events`) — **kein** MCP, **kein** Browser-OAuth. Einmalige Einrichtung: (1) Google Calendar API im Projekt `pegelstand` aktivieren, (2) den Zielkalender (`zdavatz@gmail.com`) für `pegelstand@pegelstand.iam.gserviceaccount.com` mit **„Änderungen an Terminen vornehmen"** freigeben (nur „Termindetails ansehen" reicht nicht → `403 writer access`). Schlägt Token oder Insert fehl, wird das gemeldet — der E-Mail-Versand ist davon unberührt.

Neu-Anmeldungen **ohne** E-Mail-Adresse werden am Ende als `⚠ … ohne E-Mail-Adresse — bitte manuell kontaktieren` aufgelistet, statt still als begrüsst markiert zu werden.

#### E-Mail-Versand (Gmail)

Gleicher Text wie die WhatsApp-Nachricht, mit dem Zürichsee-PNG im Anhang. Versand über die **Gmail API** von `zdavatz@gmail.com`. Die E-Mail-Adresse wird automatisch aus der Sheet-Kopfzeile erkannt (Spalte mit „mail" im Namen). Erfolgreich gemailte Empfänger werden — wie WhatsApp-Empfänger — als begrüsst markiert und nicht erneut angeschrieben.

Authentifizierung via **Application Default Credentials** mit dem Scope `gmail.send`. Einmalige Einrichtung (eigener OAuth-Desktop-Client nötig, da der Standard-gcloud-Client `gmail.send` nicht anfordern darf):

```bash
# Gmail API im Projekt aktivieren
gcloud services enable gmail.googleapis.com --project pegelstand
# OAuth-Consent-Screen: zdavatz@gmail.com als Testnutzer + Scope gmail.send eintragen,
# eigenen Desktop-OAuth-Client erstellen und JSON nach ~/gmail-oauth-client.json laden.
# Danach ADC mit gmail.send erzeugen (direkter Loopback-Consent, prompt=consent).
```

Die ADC liegt unter `~/.config/gcloud/application_default_credentials.json` (ausserhalb des Repos, nichts Geheimes wird committet). Fehlt sie oder fehlt der `gmail.send`-Scope, meldet `welcome` das mit einem Hinweis — und weil E-Mail der Standard-Erstkontakt ist, **wird dann niemand begrüsst** (ausser mit `--with-whatsapp`). Der Transport sollte also eingerichtet sein.

**OneDrive (nur `pp`):** Nach erfolgreicher Begrüssung wird pro frisch begrüsstem Empfänger — **egal ob per E-Mail (Standard) oder WhatsApp** — aus dem Word-Template `Vorname Nachname.docx` (in `/Dokumente/wakethief`) eine personalisierte Kopie erzeugt — Platzhalter `{{NAME}}/{{STRASSE}}/{{ORT}}` werden durch Sheet-Daten ersetzt (Adresse aus Spalte F) — und ins selbe Verzeichnis hochgeladen. (Bei kombiniertem `--with-whatsapp`-Lauf pro Person nur ein Dokument, dedupliziert per Zeilen-Index.) Auth via Device-Code-Flow (`src/onedrive.rs`), Token gecacht in `whatsapp/onedrive-token.json` (gitignored). Die Azure-App-Registrierung muss **persönliche Microsoft-Konten** unterstützen (`signInAudience = AzureADandPersonalMicrosoftAccount`), Access-Token-Version 2 und "öffentliche Clientflows zulassen" = Ja. Die Template-Item-ID ist die OneDrive-Personal-Form (`8DB…!s…`), **nicht** die `resid`-GUID aus der Web-URL — letztere ist über Graph `/items/` nicht adressierbar (auflösbar via `/shares/`).

**Daten-Speicherung** in `whatsapp/contacts*.db` (SQLite, gitignored):
- `submissions` — vollständiger Formular-Snapshot, eine Zeile pro Antwort. Jede Sheet-Spalte wird zu einer eigenen TEXT-Spalte (Header sanitiert: kleingeschrieben, nicht-alnum → `_`, max. 50 Zeichen). Zusätzlich `data`-Spalte mit JSON-Blob (Source of Truth). Neue Headers fügen via `ALTER TABLE` Spalten hinzu und backfillen aus dem JSON.
- `contacts` — wer den Willkommensgruß erhalten hat (`jid` als PK → Re-Runs senden niemandem doppelt). Wird erst **nach** erfolgreichem WhatsApp-Send geschrieben — wer nicht auf WhatsApp ist, wird beim nächsten Lauf erneut versucht.

Beispiel-Abfragen:
```bash
sqlite3 whatsapp/contacts.db "SELECT vorname_first_name, mobile_whatsapp_if_possible FROM submissions LIMIT 5"
sqlite3 whatsapp/contacts_pp.db "SELECT name, surname, preferred_color_of_hat FROM submissions LIMIT 5"
sqlite3 whatsapp/contacts.db "SELECT COUNT(*) FROM contacts"   # wie viele bereits begrüsst
```

**Telefonnummern-Normalisierung** in `src/sync_contacts.rs`:
- Schweizer Formate (`079 822 93 58`, `0041…`) → E.164 (`+41…`)
- Mehrere `+`-Nummern in einer Zelle (`+41 … (Whatsapp: +48…)`) → bevorzugt die, die der Annotation "whatsapp" am nächsten steht
- Bare 9-stellige Schweizer Mobile (`779146476`) → `+41779146476` via Heuristik
- Längen-Sanity: 10–15 Ziffern; `+41`-Nummern müssen exakt 12 Zeichen lang sein
- Typos werden geloggt und übersprungen (nicht in DB)

**Einmalige Einrichtung — Google Sheets API** (Service Account, kein öffentliches Teilen nötig):

1. https://console.cloud.google.com → Projekt anlegen oder wählen
2. APIs & Services → Library → **Google Sheets API** → Enable
3. APIs & Services → Credentials → Create credentials → **Service account** → Name → Done
4. Service-Account anklicken → **Keys** → Add key → JSON → herunterladen
5. Datei nach `whatsapp/google-sa.json` verschieben (gitignored)
6. `client_email` aus der JSON kopieren → Sheet öffnen → **Share** → Email einfügen → **Viewer** → "Notify people" deaktivieren → Send

Beim ersten Aufruf ohne Key zeigt das CLI dieselben Schritte mit dem korrekten Zielpfad an.

`pegelstand welcome` (oder `sync-contacts`) ruft intern `whatsapp/check-and-send.mjs` auf — dieses Baileys-Helfer-Script verifiziert jede Nummer via `sock.onWhatsApp(jid)` und sendet nur an tatsächlich registrierte WhatsApp-Konten (mit 1.5s Pause pro Send als sanfte Rate-Limit-Bremse).

**`--watch-delivery`** hält die Verbindung nach dem Versand ~50s offen und wertet die Zustell-Quittungen (`messages.update`) aus — pro Kontakt wird der echte Ack-Level protokolliert (`SERVER_ACK` = vom Server angenommen vs. `DELIVERY_ACK` = auf dem Gerät angekommen). So lässt sich die Zustellung bestätigen, **ohne** eine zweite (doppelte) Nachricht zu senden. Der Zustellstatus wird ausserdem in die Ergebnis-JSON zurückgeschrieben. Beispiel: `pegelstand welcome --watch-delivery`.

### Buchungstool pump.zuerich/book

WordPress-Plugin `wordpress/pumptsueri-book` (Details im README dort): Buchung von Indoor-, See-, Builder-Workshop- und Privatlektionen sowie Bestellung der Power-Pumper Cap (CHF 10) mit Konto, Pflichtangaben (Alter, Grösse, Gewicht, Geschlecht), Swiss-QR-Rechnung und Bestätigungsmail über Gmail-SMTP.

`welcome` (pumper), `welcome in`, `welcome wr` und `welcome pp` (Cap-Bestellungen → Power-Pumper-Sheet, danach Mützen-Dokument) holen zu Beginn jedes Laufs die neuen Buchungen über die REST-Schnittstelle des Plugins (`src/book_import.rs`, Token in `~/.config/pegelstand/ptbook-token.txt`, Stand in `~/.config/pegelstand/ptbook-state.json`) und hängen sie als Zeile an das jeweilige Formular-Sheet; danach laufen WhatsApp, Kalender und Archiv wie bei Formularanmeldungen. /book-Buchungen bekommen keine zweite Begrüssungsmail (die Buchungsmail kam schon von WordPress); wer noch übers alte Formular kommt, bekommt in der Begrüssung den Hinweis, künftig auf /book zu buchen.

Die alten Google-Formulare laufen parallel weiter (gleiche Sheets, gleiche Begrüssung), zählen aber nicht gegen die Plätze auf /book. Die Beiträge «Pool Pump Zürich» und «Friday, Saturday, Sunday Morning Pumpfoil» haben einen Knopf «Jetzt buchen / Book now» mit `?angebot=indoor` bzw. `?angebot=see`, die Seite «Challenge» einen Knopf «Cap bestellen / Order your cap» (`?angebot=cap`).

Testbuchung prüfen: buchen auf /book → Mail (über Gmail-SMTP, mit QR-Rechnung) → `welcome in --dry-run` → `welcome in`. Danach aufräumen: Buchung im Backend stornieren, Kalendereintrag und Sheet-Zeile (Kommentar `pump.zuerich/book <Nr>`) löschen.

## Wichtige Stationen

| ID   | Name              | Gewässer              | Quelle     |
|------|-------------------|-----------------------|------------|
| 2209 | Zürich            | Zürichsee             | BAFU       |
| 2073 | Silvaplana        | Silvaplanersee        | BAFU       |
| 2154 | Grandson          | Lac de Neuchâtel      | BAFU       |
| 2025 | Brunnen           | Vierwaldstättersee    | BAFU       |
| 2082 | Greifensee        | Greifensee            | BAFU       |
| SIA  | Segl-Maria (Sils) | bei Silvaplanersee    | MeteoSwiss |
| PAY  | Payerne           | bei Neuenburgersee    | MeteoSwiss |
| ALT  | Altdorf           | bei Urnersee          | MeteoSwiss |
| PFA  | Pfaffikon ZH      | bei Greifensee        | MeteoSwiss |
| EIN  | Einsiedeln        | bei Sihlsee           | MeteoSwiss |
| —    | Ermioni           | Argolischer Golf      | Open-Meteo |
| —    | Saronikos-Boje    | ~30 km NE Ermioni     | Poseidon/HCMR |
| —    | Palea Fokea       | Saronischer Golf      | Poseidon/HCMR |

## Lizenz

- BAFU-Daten: [Liefer- und Nutzungsbedingungen des BAFU](https://www.bafu.admin.ch)
- Tecdottir: Open Data der Stadt Zürich
- Open-Meteo: [CC BY 4.0](https://open-meteo.com/en/terms) (Attribution erforderlich)
- Poseidon/HCMR: Registrierung unter https://auth.poseidon.hcmr.gr/auth/register/
