# CLAUDE.md

## Project Overview

Rust CLI tool (`pegelstand`) for querying water level, wind, wave, and temperature data for pumpfoiling and wingfoiling. Locations: Zürichsee, Silvaplana, Neuenburgersee, Urnersee, Greifensee, Ermioni (Greece).

## Architecture

Single-binary CLI (crates listed in `Cargo.toml`). Code is split across:
- `src/main.rs` — CLI, API clients, all commands
- `src/svg_report.rs` — pure SVG chart generation (no JS dependencies)
- `src/netcdf3.rs` — minimal NetCDF3 Classic reader (pure Rust, no C dependencies)
- `src/google_sheets.rs` — minimal Google Sheets client (service-account JWT auth via `jsonwebtoken`, no `yup-oauth2`): values.get plus `append_values` / `delete_rows` used by the welcome archive step
- `src/calendar.rs` — minimal Google Calendar v3 write client (reuses the Sheets service-account JWT auth, scope `calendar.events`); creates one lesson event per freshly greeted or repeat-booking `welcome`/`welcome in` student
- `src/sync_contacts.rs` — phone normalization, SQLite store (`rusqlite` bundled), submissions+contacts tables
- `src/chartjs.min.js` — Chart.js library, embedded at compile time via `include_str!`

## APIs Used

1. **api.existenz.ch** (BAFU hydrology) — base URL: `https://api.existenz.ch/apiv1/hydro`
   - `/locations`, `/parameters`, `/latest` endpoints
   - Note: `LocationDetails.id` can be string or integer — requires custom deserializer (`string_or_int`)
   - Temperature data only available for rivers, not lakes

2. **api.existenz.ch** (SwissMetNet/SMN) — base URL: `https://api.existenz.ch/apiv1/smn`
   - `/latest`, `/daterange`, `/locations`, `/parameters` endpoints
   - Same JSON format as hydro API (timestamp/loc/par/val)
   - Station **SIA** (Segl-Maria) for Silvaplana, **PAY** (Payerne) for Neuenburgersee, **ALT** (Altdorf) for Urnersee, **PFA** (Pfaffikon ZH) for Greifensee
   - Parameters: dd (wind dir), ff (wind speed km/h), fx (gusts km/h), tt (temp), td (dewpoint), rh (humidity), qfe (pressure), rr (precipitation), ss (sunshine min), rad (radiation W/m²)
   - daterange API limited to ~30 days; older data via InfluxDB

3. **InfluxDB** at `https://influx.konzept.space` — historical data via Flux queries
   - Read-only token is public (embedded in code)
   - Bucket: `existenzApi`, org: `api.existenz.ch`
   - Contains both `hydro` and `smn` measurements
   - Lake reports (Silvaplana/Neuenburgersee/Urnersee) auto-fall back to InfluxDB with hourly aggregation for data older than 30 days

3. **Tecdottir** (Stadt Zürich / Wasserschutzpolizei) — `https://tecdottir.metaodi.ch`
   - Zürichsee water temperature and weather at stations `tiefenbrunnen` and `mythenquai`
   - API limit: 1000 records per request, paginate with `offset`
   - `seetemperatur` and `report` commands merge both stations: Tiefenbrunnen provides temperature/wind/pressure, Mythenquai provides precipitation/radiation/water_level
   - All 14 fields: water_temperature, air_temperature, windchill, dew_point, humidity, wind_speed_avg_10min, wind_gust_max_10min, wind_force_avg_10min, wind_direction, barometric_pressure_qfe, precipitation, global_radiation, water_level

4. **Open-Meteo** — `https://api.open-meteo.com/v1/forecast` + `archive-api.open-meteo.com` + `marine-api.open-meteo.com`
   - Used for Ermioni (Greece) — model-based data, no API key needed
   - Forecast (hourly/15-min), archive back to 1940, marine waves
   - Parameters: wind_speed_10m, wind_direction_10m, wind_gusts_10m, temperature_2m, relative_humidity_2m, pressure_msl, wave_height, wind_wave_direction, wind_wave_period

6. **SLF IMIS** (WSL-Institut für Schnee- und Lawinenforschung) — `https://measurement-api.slf.ch/public/api/imis`
   - `muestair` command: snow depth + weather for the Ofenpass / Val Müstair, default station **OFE2** Murtaröl (2359 m, type SNOW_FLAT, near Buffalora); `--station <code>` for any IMIS station, `--alle` for every 30-min value
   - `/stations` (code, label, lat/lon, elevation, type) and `/station/<code>/measurements` — always the **last 24 h** in 30-min steps (no date-range parameter, no daily endpoint); public, no key
   - Fields: `HS` snow depth cm, `TA_30MIN_MEAN` air °C, `TSS_30MIN_MEAN` snow surface °C, `RH_30MIN_MEAN` %, `VW_30MIN_MEAN`/`VW_30MIN_MAX` wind m/s, `DW_30MIN_MEAN` wind dir °, plus `TS0/25/50/100` soil/snow temps
   - Val Müstair area has two IMIS stations: OFE2 Murtaröl (snow) and OFE1 Piz Dora (2949 m, wind only, no HS)

5. **Poseidon/HCMR** — `https://apps.poseidon.hcmr.gr/webapp/poseidon_db/`
   - Greek marine research stations, web login required (zdavatz@gmail.com)
   - Data download via web form → NetCDF (.nc) files per email
   - **Palea Fokea** (37.72°N, 23.95°E, Saronischer Golf, ~50 km NW Ermioni): DRYT (air temp), WSPD (wind speed), WDIR (wind dir), ATMS (pressure), RELH (humidity), SLEV (sea level) — 5-min interval
   - Saronikos buoy: listed in online data table but currently offline (all N/A)
   - API (`api.poseidon.hcmr.gr`): OAuth2 auth, credentials pending
   - Register: https://auth.poseidon.hcmr.gr/auth/register/

## Zürichsee Reglement 1977

The `zurichsee` command evaluates the current water level against the 1977 regulation:
- Regulierlinie varies by month (approximated from the regulation chart)
- Abflussgrenze (lower limit): 405.90 m ü.M.
- Critical high: > 407.50 m ü.M.

## Standalone SVG

The `svg` command generates a pure SVG file (no HTML wrapper) with Zürichsee data:
- Five charts: Temperatur (water + air), Pegelstand, Wind & Böen, Windrichtung (dots 0–360°), Luftdruck
- Uses `write_standalone_svg()` in `svg_report.rs`
- Fetches Tecdottir Tiefenbrunnen (T) + Mythenquai (M), merges by timestamp
- Date format: dd.mm.yyyy throughout
- Default: last 5 days, output to `svg/` directory
- `--png` flag: additionally renders PNG via `resvg` (2x retina), output to `png/` directory
- `--whatsapp <GROUP_JID>` flag: sends PNG to a WhatsApp group via Baileys (requires `--png`)
- PNG export useful for WhatsApp (which doesn't support inline SVG preview)
- X-axis labels: first label uses `text-anchor="start"`, last uses `"end"` to prevent clipping at SVG edges; applies to both standalone SVG and HTML-embedded SVG charts
- Last-value labels: every chart line / dot series renders a coloured dot + numeric label at the latest non-NaN datapoint via `svg_last_value_label()` in `svg_report.rs`. Decimals adapt to the y-unit (2 for `m ü.M.`, 0 for `hPa`, otherwise 1). Anchor flips to `end` if the point is past 85% of plot width, so the label never clips on the right edge. Applied uniformly across `write_standalone_svg`, `write_ermioni_svg`, and `write_paleafokea_svg`.
- `--bg <path>` flag (svg + ermioni): embeds an image as faint background (opacity 0.25, `preserveAspectRatio="xMidYMid slice"`) below the title and charts. Conversion via `prepare_bg_image()` in `main.rs` calls macOS `qlmanage -t -s 1500 -o <tmpdir> <input>` — `qlmanage` honours the HEIC `irot` rotation box, while `sips` ignores it and produces sideways-rotated output for landscape iPhone photos. Output is base64-encoded and inlined as `data:image/png;base64,...` in the SVG. The `base64` crate is the only dep added for this.

## Ermioni SVG/PNG

The `ermioni` command supports `--png`/`--whatsapp` in addition to console output:
- Fetches Open-Meteo hourly (wind/gusts/dir/temp/pressure) + Open-Meteo Marine (wave height)
- Auto-selects forecast vs archive API (archive only if **both** start and end are older than 2 days; mixed past+future ranges use forecast, which covers recent past via `start_date`/`end_date`)
- Five SVG charts: Wind & Böen (escape `&` as `&amp;` in titles!), Windrichtung (dots 0–360°), Lufttemperatur, Wellenhöhe, Luftdruck
- Uses `write_ermioni_svg()` in `svg_report.rs`, modeled on `write_paleafokea_svg`
- Data tuple shape: `(label, wind_speed, gust, wind_dir, temp, wave_height, pressure)` — 7 fields
- Label format parsed from Open-Meteo ISO string `"2026-04-17T00:00"` → `"17.04.2026 00:00"`
- Text console output still works when no `--svg`/`--png`/`--whatsapp` flags are passed

## Palea Fokea (NetCDF3)

The `paleafokea` command reads NetCDF3 Classic files from the Poseidon/HCMR portal:
- Pure Rust NetCDF3 parser in `src/netcdf3.rs` — no libnetcdf C dependency
- Handles record variables (unlimited TIME dimension) with interleaved storage
- Reads variables: TIME (float64, days since 1950-01-01), DRYT (air temp °C), WSPD (wind m/s), WDIR (wind dir °), ATMS (pressure hPa), SLEV (sea level m)
- Fill values (-9999.99) mapped to NaN
- Five SVG charts: Lufttemperatur, Meeresspiegel, Windgeschwindigkeit, Windrichtung (dots, fixed 0–360°), Luftdruck
- Uses `write_paleafokea_svg()` in `svg_report.rs`
- Auto-finds newest `.nc` file in `poseidon_data/`, or specify with `--file`
- Supports `--png` (2x retina via resvg) and `--whatsapp <JID>`
- NetCDF files downloaded manually from https://apps.poseidon.hcmr.gr/webapp/poseidon_db/

## WhatsApp Integration & Pump Tsüri Welcome

Details in **`whatsapp/CLAUDE.md`** (loads automatically when working under `whatsapp/`): the Baileys scripts (`send`, `send-doc`, `login-qr`, `check-and-send`, group helpers …) and the `sync-contacts` / `welcome` flow (Google Form → SQLite → WhatsApp send, with Gmail e-mail fallback and OneDrive docs). That flow also spans `src/` Rust (`main.rs`, `gmail.rs`, `onedrive.rs`, `sync_contacts.rs`, `google_sheets.rs`).

`welcome` variants (positional): bare `welcome` = Pumper + Schnupper; `pumper`, `pp` (Power Pumper), `build`, `hitachi`, `schnupper`, `wr`/`workshop` (ONIX Foil Repair Workshop, English text, date/place hardcoded in the preset — update per workshop; new participants are added straight to the WhatsApp group *ONIX Builders* via `email_group_add`, and the mail carries its invite link), and `in`/`indoor` (Indoor Pool-Pumpen, SSA Riedtli — Fridays 12.15–13.15, group *Friday Pool Pump*, season 2026/27: Fri 23.10.2026 – 23.04.2027; the pumper welcome text ends with a pointer to it, and the schnupper text says the first lesson is taught indoor only until April 2027 — both with the indoor sign-up form link; date-bound via `indoor_season_over` in `main.rs`: after 23.04.2027 schnupper falls back to the lake date-picker text `SCHNUPPER_LAKE_WELCOME` and pumper drops the pointer). Per-variant defaults live in the `WelcomePreset` constants in `main.rs`.

`welcome` (pumper) and `welcome in` (indoor) also drop **one Google Calendar event per freshly greeted student** onto Zeno's calendar (`zdavatz@gmail.com`) via `src/calendar.rs` — title `Kurs – Vorname Nachname · Tel`, lesson day from the date column, fixed per-variant time (pumper 07:00–08:00, indoor 12:15–13:15, Europe/Zurich), no attendees. **Repeat bookers** (number already greeted, new upcoming date in the form tab) get an event too — on every run, even when there is "Nichts zu tun" (`Kalender (Wiederbucher): …`), without a new greeting. Idempotent per phone and day via `extendedProperties.private.pegelstand_phone`. Uses the Sheets service account directly (Calendar API enabled on project `pegelstand`, calendar shared with the SA as "Änderungen an Terminen vornehmen") — **never the Calendar MCP**. Variants without a fixed lesson date (`schnupper`, `pp`, events) create nothing.

`welcome` (pumper) and `welcome in` (indoor), via `archive_tab` in the preset, also **archive past lessons** at the start of every run: rows in the form tab ("Antwort" / indoor "Formularantworten 1") whose date (col H) is before today are appended to tab "Vergangene Lektionen" of the same spreadsheet and deleted from the form tab (today's rows stay). Skipped for `--dry-run` and the special runs (`--invoice`/`--announce`/`--regen-docs`/`--mark-existing`). Safe because greeting dedup is by WhatsApp jid in SQLite, not by sheet row. `welcome pp` (no date column) instead moves rows whose contact was greeted in an *earlier* run into tab "Versendet" (`greeted_archive_tab`; invalid-number-no-email rows only after 14 days), so the form tab shows only the newest entries; `--regen-docs` therefore checks that the stored row_index still holds the same name before regenerating. The Sheets token is therefore fetched with the write scope `spreadsheets`.

**Booking tool pump.zuerich/book:** WordPress plugin in `wordpress/pumptsueri-book/` (own README; deploy as ZIP via the WordPress.com connector). `welcome` (pumper), `welcome in`, `welcome wr` and `welcome pp` first import new bookings from its REST endpoint (`src/book_import.rs`, header `X-PTBook-Token` from `~/.config/pegelstand/ptbook-token.txt`, last imported id per offer in `~/.config/pegelstand/ptbook-state.json`) as sheet rows — indoor → "Formularantworten 1", see → "Antwort", workshop 09.01.2027 → workshop sheet, Power-Pumper cap orders (offer `cap`, CHF 10, address/colour/video in the booking's `extra` JSON) → pp sheet "Formularantworten 1"; June workshop and private lessons are only reported. Imported rows carry the marker `pump.zuerich/book ` in the comment column: they get WhatsApp + calendar (+ group add / cap docx) but no second welcome mail — `from_book` rows join `mailed_recipients`; form signups get the "please book on /book next time" hint. Plugin secrets (IBAN, Gmail app password, API token) live only in WP settings / local config — never in the repo, and Claude never types them in. Booking mails go via Gmail SMTP (app password in WP option `ptbook_smtp_pass`), From/Reply-To always zdavatz@gmail.com, salutation «Lieber/Liebe Vorname» from the Frau/Herr field. Form UI: offer picked from a dropdown, only the chosen offer's description shows, with new-tab links (pool/spot Google Maps, blog posts via settings `info_indoor`/`info_see`, workshop post from the workshop line's link field). Buttons «Jetzt buchen» on the Pool/Morning posts and «Cap bestellen» on /challenge link `/book/?angebot=…`. The old Google forms still feed the same sheets in parallel but don't count against /book seats.

**Safety (always applies, incl. when editing `src/`):** Never commit real subscriber numbers — not as test inputs, not anywhere; test fixtures use synthetic placeholder numbers only. Keep these gitignored and never commit them: `whatsapp/auth/`, `whatsapp/contacts*.db`, `whatsapp/google-sa.json`, `whatsapp/onedrive-token.json`.

## HTML Reports

The `report` command generates self-contained HTML files:
- **Default**: Chart.js (interactive, Canvas-based) — `include_str!("chartjs.min.js")` embeds the library at compile time
- **`--svg`**: Pure SVG charts generated in `svg_report.rs` — no JavaScript, works in WhatsApp/email/offline viewers
- **`--silvaplana`/`--neuenburgersee`/`--urnersee`/`--greifensee`/`--sihlsee`**: Lake-specific reports using MeteoSwiss SMN wind/weather data — auto InfluxDB fallback for >30 days
- **`--ermioni`**: Ermioni report using Open-Meteo weather + marine wave data — includes wave height chart
- Lake reports use a `LakeConfig` struct with station names, descriptions, lat/lon coordinates, and webcam links
- All reports include clickable Google Maps links to measurement stations (`target="_blank"`)
- All reports include webcam links per location (all `target="_blank" rel="noopener"`)
- Zürichsee modes merge Tiefenbrunnen + Mythenquai data and label every field with its source station (T/M)
- SVG charts: hex colors use a `hc()` helper to prepend `#` at runtime (because `"#..."` inside `r#""#` terminates the raw string)

## Standalone binaries (`rechtsgrundlagen`, `bojendistanz`, `teaching`, `imisstation`, `gmail_auth`)

Auto-discovered `src/bin/*.rs` Cargo binaries: `rechtsgrundlagen` (legal-grounds PDF dossier for Zürichsee pumpfoiling), `bojendistanz` (u-blox GPS buoy-distance PDF report), `imisstation` (one-page PDF fact sheet for an SLF IMIS station — one landscape swisstopo map with contour lines, default OFE2 Murtaröl near Buffalora/Ofenpass plus neighbour OFE1 Piz Dora, the Minschuns ski lifts in pink (OSM/Overpass) and green night-wind arrows (22–06 h vector mean), current values, clickable links per station (SLF station docs, map.geo.admin.ch, API JSON) → `schnee/`, gitignored) and `teaching` ("How I Teach Pumpfoiling" guide PDF in 9 languages — EN/DE/FR/IT/ES/ZH/JA/KO/EL, one PDF each → `teaching/How_I_Teach_Pumpfoiling*.pdf`; ZH/JA/KO need `$CJK_FONT`, see `src/bin/CLAUDE.md`) — full details in **`src/bin/CLAUDE.md`** (loads automatically when working under `src/bin/`). Also `gmail_auth`: one-time OAuth loopback helper that mints a `gmail.send` refresh token for the welcome flow's e-mail path (only needed for the OAuth transport; the recommended SMTP App-Password path needs no auth helper — see `whatsapp/EMAIL_SETUP.md`).

**Safety (always applies):** The Google Maps Static API key (`$GOOGLE_MAPS_STATIC_KEY` / `~/.config/pegelstand/maps-static-key.txt`) is gitignored — never commit it.

## Build & Run

```bash
cargo build --release
./target/release/pegelstand zurichsee
./target/release/pegelstand report --start 2026-03-25 --end 2026-03-26 --svg
./target/release/pegelstand silvaplana --aktuell
./target/release/pegelstand report --start 2025-05-01 --end 2025-09-30 --silvaplana
./target/release/pegelstand ermioni --aktuell
./target/release/pegelstand report --start 2025-05-01 --end 2025-09-30 --ermioni
./target/release/pegelstand ermioni --start 2026-04-10 --end 2026-04-17 --png
./target/release/pegelstand ermioni --start 2026-04-10 --end 2026-04-17 --png --whatsapp "34635809989-1484605176@g.us"
./target/release/pegelstand svg --start 2026-04-05 --end 2026-04-10
./target/release/pegelstand svg --start 2026-04-10 --end 2026-04-11 --png
./target/release/pegelstand svg --start 2026-04-10 --end 2026-04-11 --png --whatsapp "34635809989-1484605176@g.us"
./target/release/pegelstand svg --start 2026-04-25 --end 2026-04-30 --png --bg ~/Pictures/foto.heic
./target/release/pegelstand ermioni --start 2026-04-25 --end 2026-04-30 --png --bg ~/Pictures/foto.heic
./target/release/pegelstand paleafokea
./target/release/pegelstand paleafokea --png
./target/release/pegelstand muestair                 # Val Müstair snow depth (SLF IMIS OFE2)
./target/release/pegelstand muestair --alle          # + all 30-min values of the last 24 h
# Legal-grounds dossier (separate binary):
cargo run --release --bin rechtsgrundlagen   # → recht/Rechtsgrundlagen_Pumpfoiling_Zuerichsee.pdf
# Pumpfoil teaching guide (separate binary):
cargo run --release --bin teaching           # → teaching/How_I_Teach_Pumpfoiling*.pdf (all 9 languages)
cargo run --release --bin teaching -- ZH JA  # only a language subset
# Buoy-distance report from u-blox GPS logs (separate binary):
cargo run --release --bin bojendistanz                       # → messung/Bojendistanz_Seebad_Zollikon.pdf (default CSVs, Google satellite)
cargo run --release --bin bojendistanz -- a.csv b.csv c.csv  # custom logs
cargo run --release --bin bojendistanz -- a.csv --osm        # OSM basemap fallback (no Maps key)
# SLF IMIS station fact sheet (separate binary):
cargo run --release --bin imisstation                        # → schnee/IMIS_OFE2_Murtaroel.pdf
```
