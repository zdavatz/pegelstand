mod book_import;
mod calendar;
mod docx_label;
mod gmail;
mod google_sheets;
mod invoice;
mod netcdf3;
mod onedrive;
mod svg_report;
mod sync_contacts;

use chrono::{DateTime, Utc};
use clap::{Parser, Subcommand};
use serde::de::{self, Deserializer};
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt;
use std::io::Write as IoWrite;

/// Deserialize a value that might be a string or integer into a String.
fn string_or_int<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    struct StringOrInt;

    impl<'de> de::Visitor<'de> for StringOrInt {
        type Value = String;
        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str("a string or integer")
        }
        fn visit_str<E: de::Error>(self, v: &str) -> Result<String, E> {
            Ok(v.to_owned())
        }
        fn visit_u64<E: de::Error>(self, v: u64) -> Result<String, E> {
            Ok(v.to_string())
        }
        fn visit_i64<E: de::Error>(self, v: i64) -> Result<String, E> {
            Ok(v.to_string())
        }
    }

    deserializer.deserialize_any(StringOrInt)
}

const BASE_URL: &str = "https://api.existenz.ch/apiv1/hydro";
const APP_NAME: &str = "pegelstand";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const SMN_URL: &str = "https://api.existenz.ch/apiv1/smn";

const POSEIDON_API: &str = "https://api.poseidon.hcmr.gr/api";
const POSEIDON_TOKEN_URL: &str = "https://auth.poseidon.hcmr.gr/o/token/";
const OPEN_METEO_URL: &str = "https://api.open-meteo.com/v1/forecast";
const OPEN_METEO_ARCHIVE: &str = "https://archive-api.open-meteo.com/v1/archive";
const OPEN_METEO_MARINE: &str = "https://marine-api.open-meteo.com/v1/marine";

const INFLUX_URL: &str = "https://influx.konzept.space";
const INFLUX_ORG: &str = "api.existenz.ch";
const INFLUX_TOKEN: &str = "0yLbh-D7RMe1sX1iIudFel8CcqCI8sVfuRTaliUp56MgE6kub8-nSd05_EJ4zTTKt0lUzw8zcO73zL9QhC3jtA==";

const TECDOTTIR_URL: &str = "https://tecdottir.metaodi.ch";

/// Convert any input image (HEIC/JPEG/PNG/WebP) to an orientation-correct downscaled PNG data URI.
/// Uses macOS `qlmanage` because `sips` ignores the HEIC `irot` rotation box, which makes
/// landscape iPhone photos appear sideways. Longest side capped at 1500px.
fn prepare_bg_image(path: &str) -> Result<String, Box<dyn std::error::Error>> {
    use base64::Engine;
    let src = std::path::Path::new(path);
    let basename = src.file_name().ok_or("ungültiger Bildpfad")?.to_string_lossy().into_owned();
    let tmp_dir = std::env::temp_dir().join(format!("pegelstand_bg_{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir)?;
    let status = std::process::Command::new("qlmanage")
        .args(["-t", "-s", "1500", "-o"])
        .arg(&tmp_dir)
        .arg(path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("qlmanage konnte nicht gestartet werden: {}", e))?;
    if !status.success() {
        return Err(format!("qlmanage Konvertierung fehlgeschlagen für {}", path).into());
    }
    let out_png = tmp_dir.join(format!("{}.png", basename));
    let bytes = std::fs::read(&out_png)
        .map_err(|e| format!("qlmanage Output {} nicht lesbar: {}", out_png.display(), e))?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let _ = std::fs::remove_file(&out_png);
    let _ = std::fs::remove_dir(&tmp_dir);
    Ok(format!("data:image/png;base64,{}", b64))
}

// --- API response types ---

#[derive(Debug, Deserialize)]
struct ApiResponse<T> {
    #[allow(dead_code)]
    source: String,
    payload: T,
}

#[derive(Debug, Deserialize)]
struct LocationDetails {
    #[allow(dead_code)]
    #[serde(deserialize_with = "string_or_int")]
    id: String,
    name: String,
    #[serde(rename = "water-body-name")]
    water_body_name: String,
    #[serde(rename = "water-body-type")]
    water_body_type: String,
    lat: f64,
    lon: f64,
}

#[derive(Debug, Deserialize)]
struct Location {
    #[allow(dead_code)]
    name: String,
    details: LocationDetails,
}

#[derive(Debug, Deserialize)]
struct ParameterDetails {
    name: String,
}

#[derive(Debug, Deserialize)]
struct Parameter {
    name: String,
    unit: String,
    details: ParameterDetails,
}

// --- Tecdottir (Stadt Zürich) types ---

#[derive(Debug, Deserialize)]
struct TecdottirResponse {
    #[allow(dead_code)]
    ok: bool,
    result: Vec<TecdottirMeasurement>,
}

#[derive(Debug, Deserialize)]
struct TecdottirMeasurement {
    #[allow(dead_code)]
    station: String,
    timestamp: String,
    values: TecdottirValues,
}

#[derive(Debug, Deserialize)]
struct TecdottirValues {
    water_temperature: TecdottirValue,
    air_temperature: TecdottirValue,
    #[serde(default)]
    humidity: Option<TecdottirValue>,
    #[serde(default)]
    wind_speed_avg_10min: Option<TecdottirValue>,
    #[serde(default)]
    wind_gust_max_10min: Option<TecdottirValue>,
    #[serde(default)]
    wind_force_avg_10min: Option<TecdottirValue>,
    #[serde(default)]
    wind_direction: Option<TecdottirValue>,
    #[serde(default)]
    windchill: Option<TecdottirValue>,
    #[serde(default)]
    barometric_pressure_qfe: Option<TecdottirValue>,
    #[serde(default)]
    dew_point: Option<TecdottirValue>,
    #[serde(default)]
    precipitation: Option<TecdottirValue>,
    #[serde(default)]
    global_radiation: Option<TecdottirValue>,
    #[serde(default)]
    water_level: Option<TecdottirValue>,
}

#[derive(Debug, Deserialize, Default)]
struct TecdottirValue {
    value: Option<f64>,
    #[allow(dead_code)]
    unit: String,
}

// --- BAFU types ---

#[derive(Debug, Deserialize)]
struct Measurement {
    timestamp: i64,
    loc: String,
    par: String,
    val: f64,
}

// --- CLI ---

#[derive(Parser)]
#[command(name = "pegelstand", about = "Pegelstand-Abfrage via api.existenz.ch (BAFU)")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum WhatsappCommands {
    /// QR-Code scannen und WhatsApp-Session einrichten
    Login,
    /// Alle WhatsApp-Gruppen mit JIDs anzeigen
    Groups,
    /// WhatsApp-Gruppe verlassen
    Leave {
        /// Group-JID (z.B. 120363401234567890@g.us)
        jid: String,
    },
}

#[derive(Subcommand)]
enum Commands {
    /// Alle verfügbaren Messstationen anzeigen
    Locations {
        /// Filter nach Gewässername (z.B. "Zürichsee")
        #[arg(short, long)]
        filter: Option<String>,
    },
    /// Verfügbare Parameter anzeigen
    Parameters,
    /// Aktuelle Messwerte abrufen
    Latest {
        /// Stations-IDs, kommagetrennt (z.B. "2209,2135")
        #[arg(short, long)]
        locations: String,
        /// Parameter, kommagetrennt (z.B. "height,temperature,flow")
        #[arg(short, long, default_value = "height,temperature,flow")]
        parameters: String,
    },
    /// Zürichsee-Pegel mit Reglement-Bewertung
    Zurichsee,
    /// Historische Daten via InfluxDB (bis 2001 zurück)
    History {
        /// Stations-ID (z.B. "2209")
        #[arg(short, long)]
        location: String,
        /// Parameter (z.B. "height", "temperature", "flow")
        #[arg(short, long, default_value = "height")]
        parameter: String,
        /// Zeitraum zurück (z.B. "3mo", "1y", "30d")
        #[arg(short, long, default_value = "3mo")]
        range: String,
        /// Aggregation (z.B. "1d", "1h", "6h")
        #[arg(short, long, default_value = "1d")]
        every: String,
    },
    /// Aktuelle Wassertemperaturen aller Stationen
    Temperaturen {
        /// Sortierung: "temp" (Standard), "name", "gewaesser"
        #[arg(short, long, default_value = "temp")]
        sort: String,
        /// Filter nach Gewässername (z.B. "Aare", "Rhein")
        #[arg(short, long)]
        filter: Option<String>,
    },
    /// Zürichsee Wassertemperatur (Stadt Zürich / Wasserschutzpolizei)
    Seetemperatur {
        /// Station: "tiefenbrunnen" oder "mythenquai"
        #[arg(short = 'S', long, default_value = "tiefenbrunnen")]
        station: String,
        /// Startdatum (YYYY-MM-DD), Standard: vor 3 Monaten
        #[arg(long)]
        start: Option<String>,
        /// Enddatum (YYYY-MM-DD), Standard: heute
        #[arg(long)]
        end: Option<String>,
        /// Nur aktuellen Wert anzeigen (kein Verlauf)
        #[arg(long)]
        aktuell: bool,
        /// Alle 10-Minuten-Werte für einen Tag anzeigen (YYYY-MM-DD)
        #[arg(short, long)]
        datum: Option<String>,
    },
    /// Silvaplana: Wind, Wetter & Pegel (MeteoSwiss SIA + BAFU 2073)
    Silvaplana {
        /// Startdatum (YYYY-MM-DD), Standard: heute
        #[arg(long)]
        start: Option<String>,
        /// Enddatum (YYYY-MM-DD), Standard: heute
        #[arg(long)]
        end: Option<String>,
        /// Alle 10-Minuten-Werte für einen Tag (YYYY-MM-DD)
        #[arg(short, long)]
        datum: Option<String>,
        /// Nur aktuellen Wert anzeigen
        #[arg(long)]
        aktuell: bool,
    },
    /// Sihlsee: Wind, Wetter (MeteoSwiss EIN Einsiedeln)
    Sihlsee {
        /// Startdatum (YYYY-MM-DD), Standard: heute
        #[arg(long)]
        start: Option<String>,
        /// Enddatum (YYYY-MM-DD), Standard: heute
        #[arg(long)]
        end: Option<String>,
        /// Alle 10-Minuten-Werte für einen Tag (YYYY-MM-DD)
        #[arg(short, long)]
        datum: Option<String>,
        /// Nur aktuellen Wert anzeigen
        #[arg(long)]
        aktuell: bool,
    },
    /// Val Müstair: Schneehöhe & Wetter der letzten 24 h (SLF IMIS, Standard OFE2 Murtaröl)
    Muestair {
        /// IMIS-Stationscode (Standard: OFE2 = Murtaröl, 2359 m, Val Müstair)
        #[arg(long, default_value = "OFE2")]
        station: String,
        /// Alle 30-Minuten-Werte der letzten 24 h anzeigen
        #[arg(long)]
        alle: bool,
    },
    /// Ermioni: Wind, Wetter & Wellen (Poseidon/HCMR + Open-Meteo)
    Ermioni {
        /// Startdatum (YYYY-MM-DD), Standard: vor 7 Tagen
        #[arg(long)]
        start: Option<String>,
        /// Enddatum (YYYY-MM-DD), Standard: heute
        #[arg(long)]
        end: Option<String>,
        /// Nur aktuellen Wert anzeigen
        #[arg(long)]
        aktuell: bool,
        /// Standalone SVG erzeugen (im svg/ Ordner)
        #[arg(long)]
        svg: bool,
        /// Ausgabedatei für SVG (Standard: svg/ermioni_{start}_{end}.svg)
        #[arg(short, long)]
        output: Option<String>,
        /// Zusätzlich PNG erzeugen (im png/ Ordner)
        #[arg(long)]
        png: bool,
        /// PNG an WhatsApp-Gruppe senden (Group-JID)
        #[arg(long)]
        whatsapp: Option<String>,
        /// Hintergrundbild (HEIC/JPEG/PNG) – wird im Diagramm hinterlegt
        #[arg(long)]
        bg: Option<String>,
    },
    /// Standalone SVG: Zürichsee Pegel + Wassertemperatur + Lufttemperatur
    Svg {
        /// Startdatum (YYYY-MM-DD), Standard: vor 5 Tagen
        #[arg(long)]
        start: Option<String>,
        /// Enddatum (YYYY-MM-DD), Standard: heute
        #[arg(long)]
        end: Option<String>,
        /// Ausgabedatei (Standard: svg/zurichsee_{start}_{end}.svg)
        #[arg(short, long)]
        output: Option<String>,
        /// Zusätzlich PNG erzeugen (im png/ Ordner)
        #[arg(long)]
        png: bool,
        /// PNG an WhatsApp-Gruppe senden (Group-JID, z.B. 120363401234567890@g.us)
        #[arg(long)]
        whatsapp: Option<String>,
        /// Hintergrundbild (HEIC/JPEG/PNG) – wird im Diagramm hinterlegt
        #[arg(long)]
        bg: Option<String>,
    },
    /// Standalone SVG/PNG für Murtensee (MeteoSwiss PAY + BAFU 2004)
    Murtensee {
        /// Startdatum (YYYY-MM-DD), Standard: vor 5 Tagen
        #[arg(long)]
        start: Option<String>,
        /// Enddatum (YYYY-MM-DD), Standard: heute
        #[arg(long)]
        end: Option<String>,
        /// Ausgabedatei (Standard: svg/murtensee_{start}_{end}.svg)
        #[arg(short, long)]
        output: Option<String>,
        /// Zusätzlich PNG erzeugen (im png/ Ordner)
        #[arg(long)]
        png: bool,
        /// PNG an WhatsApp-Gruppe senden (Group-JID)
        #[arg(long)]
        whatsapp: Option<String>,
        /// Hintergrundbild (HEIC/JPEG/PNG)
        #[arg(long)]
        bg: Option<String>,
    },
    /// Palea Fokea: SVG-Chart aus NetCDF-Daten (Poseidon/HCMR)
    Paleafokea {
        /// NetCDF-Datei (Standard: neueste in poseidon_data/)
        #[arg(short, long)]
        file: Option<String>,
        /// Ausgabedatei (Standard: svg/paleafokea_{start}_{end}.svg)
        #[arg(short, long)]
        output: Option<String>,
        /// Zusätzlich PNG erzeugen (im png/ Ordner)
        #[arg(long)]
        png: bool,
        /// PNG an WhatsApp-Gruppe senden (Group-JID)
        #[arg(long)]
        whatsapp: Option<String>,
    },
    /// WhatsApp Login und Gruppen verwalten
    #[command(subcommand)]
    Whatsapp(WhatsappCommands),
    /// Google-Formular einlesen → neue Pumper bekommen Willkommensgruß.
    /// Ohne Variante werden BEIDE Anmelde-Sheets in einem Lauf durchsucht:
    /// Pumper-Lektionen + Schnupperkurs-Anfragen (je eigene DB & Nachricht).
    /// Varianten: "pp" (Power Pumper), "build", "hitachi", "schnupper", "wr" (Foil Repair Workshop).
    #[command(alias = "welcome")]
    SyncContacts {
        /// Variante: leer = Pumper + Schnupper zusammen (Standard),
        /// "pumper", "pp" (Power Pumper), "build", "hitachi", "schnupper"
        /// "wr"/"workshop" (Foil Repair Workshop)
        /// oder "in"/"indoor" (Indoor Pool-Pumpen, SSA Riedtli)
        variant: Option<String>,
        /// Google-Sheet-URL oder Sheet-ID (Standard hängt von Variante ab)
        #[arg(long)]
        sheet: Option<String>,
        /// Spalte für Mobilnummer (Buchstabe oder Index)
        #[arg(long)]
        mobile_col: Option<String>,
        /// Spalte für Vorname
        #[arg(long)]
        first_col: Option<String>,
        /// Spalte für Nachname
        #[arg(long)]
        last_col: Option<String>,
        /// Standard-Ländercode für nationale Nummern (ohne +, Standard 41)
        #[arg(long, default_value = "41")]
        cc: String,
        /// Willkommens-Text. Platzhalter: {first}, {last}, {name}
        #[arg(long)]
        welcome: Option<String>,
        /// DB-Dateiname unter whatsapp/ (Standard hängt von Variante ab)
        #[arg(long)]
        db: Option<String>,
        /// Tage zurück für den PNG-Chart (Standard 3)
        #[arg(long, default_value_t = 3)]
        days: i64,
        /// PNG-Versand überspringen (für "pp" sowieso Standard)
        #[arg(long)]
        no_image: bool,
        /// Nur anzeigen, was getan würde — keine WhatsApp-Aufrufe, kein Speichern
        #[arg(long)]
        dry_run: bool,
        /// Alle aktuellen Einträge ohne Versand als "schon begrüsst" markieren
        /// (Einmaliger Backfill — danach senden nur noch echte Neu-Anmeldungen)
        #[arg(long)]
        mark_existing: bool,
        /// OneDrive-Mütze-Dokumente für bereits registrierte Kontakte (neu) erzeugen,
        /// ohne WhatsApp zu senden. Nur "pp". Ohne weitere Argumente: alle Kontakte
        /// in der DB; mit --regen-rows "2,5,9" nur diese Zeilen-Indizes.
        #[arg(long)]
        regen_docs: bool,
        /// Komma-separierte Zeilen-Indizes (1-basiert) für --regen-docs.
        /// Leer = alle registrierten Kontakte.
        #[arg(long)]
        regen_rows: Option<String>,
        /// Veraltet: E-Mail ist seit 18.07.2026 der Standard-Erstkontakt.
        /// Wird nur noch akzeptiert, damit bestehende Skripte/Cronjobs nicht
        /// brechen — hat keine Wirkung mehr.
        #[arg(long, hide = true)]
        force_email: bool,
        /// Zusätzlich zur E-Mail auch per WhatsApp begrüssen. Standard ist
        /// E-Mail-only, weil WhatsApp Erst-Nachrichten an Leute verwirft, die
        /// uns noch nie geschrieben haben (stiller Drop, keine Quittung).
        /// Sinnvoll für Empfänger, die bereits geschrieben haben.
        #[arg(long)]
        with_whatsapp: bool,
        /// Nach dem Versand ~50s verbunden bleiben und die Delivery-Quittungen
        /// (messages.update) beobachten, um den echten Zustellstatus pro Kontakt
        /// zu protokollieren (SERVER_ACK=2 vs DELIVERY_ACK=3) — ohne Duplikat.
        #[arg(long)]
        watch_delivery: bool,
        /// Rechnung (PDF) für einen bestimmten Teilnehmer erzeugen. Wert ist der
        /// Name "Vorname Nachname" (Suche in der Anmeldung, case-insensitiv).
        /// Datum = Lektionsdatum, Empfänger = Name + Mobile aus dem Sheet.
        /// Ausgabe nach rechnungen/. Sendet die Rechnung anschliessend per E-Mail
        /// von zdavatz@gmail.com an den Teilnehmer (mit --dry-run nur die Datei).
        #[arg(long)]
        invoice: Option<String>,
        /// Rechnungsbetrag in CHF (nur mit --invoice). Standard 65.
        #[arg(long, default_value_t = 65)]
        betrag: u32,
        /// Lektionsdatum für --invoice — nötig, wenn jemand mehrfach angemeldet
        /// ist. "heute", "morgen", "übermorgen" oder ein Datum
        /// ("25.07.2026" / "2026-07-25").
        #[arg(long)]
        invoice_date: Option<String>,
        /// Abweichende Empfänger-Adresse für --invoice. Standard ist die
        /// E-Mail aus der Anmeldung (z.B. wenn eine andere Person zahlt).
        #[arg(long)]
        invoice_email: Option<String>,
        /// Leistungsbezeichnung auf der Rechnung (nur mit --invoice).
        /// Standard "Pumpfoil Coaching".
        #[arg(long, default_value = "Pumpfoil Coaching")]
        invoice_leistung: String,
        /// Die Angemeldeten eines Tages als Nachricht mit @-Erwähnungen in die
        /// WhatsApp-Gruppe posten ("für morgen angemeldet sind: @… @…").
        /// Ohne Wert = morgen. Sonst "heute", "morgen", "übermorgen" oder ein
        /// Datum ("25.07.2026" / "2026-07-25"). Mit --dry-run nur Vorschau.
        #[arg(long, num_args = 0..=1, default_missing_value = "morgen")]
        announce: Option<String>,
        /// Gruppen-JID für --announce (Standard: Gruppe der Variante).
        #[arg(long)]
        announce_group: Option<String>,
        /// --announce auch dann posten, wenn Erwähnte nicht in der Gruppe sind.
        /// Standardmässig wird abgebrochen, weil WhatsApp bei Nicht-Mitgliedern
        /// die Telefonnummer für alle sichtbar in die Gruppe schreibt.
        #[arg(long)]
        announce_allow_nonmembers: bool,
    },
    /// HTML-Report generieren (Zürichsee, beide Stationen kombiniert)
    Report {
        /// Startdatum (YYYY-MM-DD)
        #[arg(long)]
        start: String,
        /// Enddatum (YYYY-MM-DD)
        #[arg(long)]
        end: String,
        /// Ausgabedatei (Standard: html/{start}_{end}.html)
        #[arg(short, long)]
        output: Option<String>,
        /// SVG-Charts statt Chart.js (kein JS, WhatsApp/Mail-kompatibel)
        #[arg(long)]
        svg: bool,
        /// Silvaplana-Report (MeteoSwiss SIA + BAFU 2073)
        #[arg(long)]
        silvaplana: bool,
        /// Neuenburgersee-Report (MeteoSwiss PAY + BAFU 2154)
        #[arg(long)]
        neuenburgersee: bool,
        /// Urnersee-Report (MeteoSwiss ALT + BAFU 2025)
        #[arg(long)]
        urnersee: bool,
        /// Greifensee-Report (MeteoSwiss PFA Pfaffikon ZH + BAFU 2082)
        #[arg(long)]
        greifensee: bool,
        /// Sihlsee-Report (MeteoSwiss EIN Einsiedeln)
        #[arg(long)]
        sihlsee: bool,
        /// Murtensee-Report (MeteoSwiss PAY + BAFU 2004 Murten)
        #[arg(long)]
        murtensee: bool,
        /// Ermioni-Report (Open-Meteo + Poseidon/HCMR)
        #[arg(long)]
        ermioni: bool,
    },
}

// --- Zürichsee Reglement 1977 ---

struct ReglementBewertung {
    #[allow(dead_code)]
    pegel: f64,
    status: &'static str,
    beschreibung: String,
}

fn bewerte_zurichsee_pegel(pegel: f64, monat: u32) -> ReglementBewertung {
    // Regulierlinie variiert je nach Monat (approximiert aus dem Reglement-Diagramm 1977)
    let regulierlinie = match monat {
        1 => 406.00,
        2 => 406.00,
        3 => 406.05,
        4 => 406.10,
        5 => 406.20,
        6 => 406.30,
        7 => 406.25,
        8 => 406.15,
        9 => 406.05,
        10 => 406.00,
        11 => 406.00,
        12 => 406.00,
        _ => 406.00,
    };

    let abflussgrenze = 405.90;

    if pegel > 407.50 {
        ReglementBewertung {
            pegel,
            status: "KRITISCH HOCH",
            beschreibung: format!(
                "Pegel {:.2} m liegt deutlich über Regulierlinie ({:.2} m) — Hochwassergefahr!",
                pegel, regulierlinie
            ),
        }
    } else if pegel > regulierlinie + 0.30 {
        ReglementBewertung {
            pegel,
            status: "HOCH",
            beschreibung: format!(
                "Pegel {:.2} m liegt {:.2} m über Regulierlinie ({:.2} m)",
                pegel,
                pegel - regulierlinie,
                regulierlinie
            ),
        }
    } else if pegel > regulierlinie {
        ReglementBewertung {
            pegel,
            status: "LEICHT ERHÖHT",
            beschreibung: format!(
                "Pegel {:.2} m liegt {:.2} m über Regulierlinie ({:.2} m)",
                pegel,
                pegel - regulierlinie,
                regulierlinie
            ),
        }
    } else if pegel >= abflussgrenze {
        ReglementBewertung {
            pegel,
            status: "NORMAL",
            beschreibung: format!(
                "Pegel {:.2} m im Normalbereich (Regulierlinie: {:.2} m, Abflussgrenze: {:.2} m)",
                pegel, regulierlinie, abflussgrenze
            ),
        }
    } else {
        ReglementBewertung {
            pegel,
            status: "TIEF",
            beschreibung: format!(
                "Pegel {:.2} m liegt unter der Abflussgrenze ({:.2} m)",
                pegel, abflussgrenze
            ),
        }
    }
}

// --- HTTP helpers ---

fn build_url(endpoint: &str, params: &[(&str, &str)]) -> String {
    let mut url = format!("{}/{}", BASE_URL, endpoint);
    let mut all_params: Vec<(&str, &str)> = vec![("app", APP_NAME), ("version", APP_VERSION)];
    all_params.extend_from_slice(params);

    url.push('?');
    let query: Vec<String> = all_params
        .iter()
        .map(|(k, v)| format!("{}={}", k, v))
        .collect();
    url.push_str(&query.join("&"));
    url
}

async fn fetch_locations(
    client: &reqwest::Client,
) -> Result<HashMap<String, Location>, Box<dyn std::error::Error>> {
    let url = build_url("locations", &[]);
    let resp: ApiResponse<HashMap<String, Location>> = client.get(&url).send().await?.json().await?;
    Ok(resp.payload)
}

async fn fetch_parameters(
    client: &reqwest::Client,
) -> Result<HashMap<String, Parameter>, Box<dyn std::error::Error>> {
    let url = build_url("parameters", &[]);
    let resp: ApiResponse<HashMap<String, Parameter>> =
        client.get(&url).send().await?.json().await?;
    Ok(resp.payload)
}

async fn fetch_latest(
    client: &reqwest::Client,
    locations: &str,
    parameters: &str,
) -> Result<Vec<Measurement>, Box<dyn std::error::Error>> {
    let url = build_url(
        "latest",
        &[("locations", locations), ("parameters", parameters)],
    );
    let resp: ApiResponse<Vec<Measurement>> = client.get(&url).send().await?.json().await?;
    Ok(resp.payload)
}

fn format_timestamp(ts: i64) -> String {
    DateTime::from_timestamp(ts, 0)
        .unwrap_or(DateTime::<Utc>::MIN_UTC)
        .format("%d.%m.%Y %H:%M UTC")
        .to_string()
}

fn par_label(par: &str) -> &str {
    match par {
        "height" => "Pegel",
        "flow" => "Abfluss",
        "temperature" => "Temperatur",
        "flow_ls" => "Abfluss",
        "height_abs" => "Pegel (abs)",
        "oxygen" => "Sauerstoff",
        "conductivity" => "Leitfähigkeit",
        "acidity" => "Säuregehalt",
        "turbidity" => "Trübung",
        _ => par,
    }
}

fn par_unit(par: &str) -> &str {
    match par {
        "height" => "m ü.M.",
        "flow" => "m³/s",
        "temperature" => "°C",
        "flow_ls" => "l/s",
        "height_abs" => "m",
        "oxygen" => "mg/l",
        "conductivity" => "µS/cm",
        "acidity" => "pH",
        "turbidity" => "BSTU",
        _ => "",
    }
}

// --- InfluxDB ---

#[derive(Debug)]
struct HistoryPoint {
    time: String,
    value: f64,
}

async fn fetch_history(
    client: &reqwest::Client,
    location: &str,
    parameter: &str,
    range: &str,
    every: &str,
) -> Result<Vec<HistoryPoint>, Box<dyn std::error::Error>> {
    let flux = format!(
        r#"from(bucket: "existenzApi")
    |> range(start: -{range})
    |> filter(fn: (r) => r["_measurement"] == "hydro")
    |> filter(fn: (r) => r["_field"] == "{parameter}")
    |> filter(fn: (r) => r["loc"] == "{location}")
    |> aggregateWindow(every: {every}, fn: mean, createEmpty: false)
    |> yield(name: "mean")"#,
        range = range,
        parameter = parameter,
        location = location,
        every = every,
    );

    let url = format!("{}/api/v2/query?org={}", INFLUX_URL, INFLUX_ORG);
    let resp = client
        .post(&url)
        .header("Authorization", format!("Token {}", INFLUX_TOKEN))
        .header("Content-Type", "application/vnd.flux")
        .header("Accept", "application/csv")
        .body(flux)
        .send()
        .await?;

    let status = resp.status();
    let body = resp.text().await?;

    if !status.is_success() {
        return Err(format!("InfluxDB Fehler ({}): {}", status, body).into());
    }

    let mut points = Vec::new();
    let mut rdr = csv::Reader::from_reader(body.as_bytes());

    // Find column indices from headers
    let headers = rdr.headers()?.clone();
    let time_idx = headers.iter().position(|h| h == "_time");
    let value_idx = headers.iter().position(|h| h == "_value");

    if let (Some(ti), Some(vi)) = (time_idx, value_idx) {
        for result in rdr.records() {
            let record = result?;
            if let (Some(time_str), Some(val_str)) = (record.get(ti), record.get(vi)) {
                if let Ok(val) = val_str.parse::<f64>() {
                    // Parse ISO time to nice format
                    let nice_time = if let Ok(dt) = time_str.parse::<DateTime<Utc>>() {
                        dt.format("%d.%m.%Y %H:%M").to_string()
                    } else {
                        time_str.to_string()
                    };
                    points.push(HistoryPoint {
                        time: nice_time,
                        value: val,
                    });
                }
            }
        }
    }

    Ok(points)
}

// --- Node.js finder ---

fn find_node() -> &'static str {
    static PATHS: &[&str] = &[
        "/home/zeno/.nvm/versions/node/v22.22.2/bin/node",
        "/opt/homebrew/opt/node/bin/node",
        "/opt/homebrew/bin/node",
        "/usr/local/bin/node",
    ];
    PATHS.iter().find(|p| std::path::Path::new(p).exists())
        .unwrap_or(&"node")
}

// --- Formatting helpers ---

fn fmt_opt_f1(v: Option<f64>) -> String {
    match v {
        Some(x) if !x.is_nan() => format!("{:.1}", x),
        _ => "-".into(),
    }
}

fn fmt_opt_f0(v: Option<f64>) -> String {
    match v {
        Some(x) if !x.is_nan() => format!("{:.0}", x),
        _ => "-".into(),
    }
}

fn wind_direction_label(deg: f64) -> &'static str {
    match ((deg + 22.5) % 360.0 / 45.0) as u32 {
        0 => "N",
        1 => "NO",
        2 => "O",
        3 => "SO",
        4 => "S",
        5 => "SW",
        6 => "W",
        7 => "NW",
        _ => "?",
    }
}

fn print_opt_src(label: &str, val: &Option<TecdottirValue>, unit: &str, decimals: u8, src: &str) {
    if let Some(v) = val {
        if let Some(x) = v.value {
            match decimals {
                0 => println!("  {:<20} {:>6.0} {}  ({})", label, x, unit, src),
                2 => println!("  {:<20} {:>6.2} {}  ({})", label, x, unit, src),
                _ => println!("  {:<20} {:>6.1} {}  ({})", label, x, unit, src),
            }
        }
    }
}



// --- Tecdottir (Zürichsee Temperatur) ---

// --- SMN (SwissMetNet) ---

const SMN_PARAMS: &str = "tt,td,rr,ss,rad,rh,dd,ff,fx,qfe";

async fn fetch_smn_latest(
    client: &reqwest::Client,
    location: &str,
) -> Result<Vec<Measurement>, Box<dyn std::error::Error>> {
    let url = format!(
        "{}/latest?locations={}&parameters={}&app={}&version={}",
        SMN_URL, location, SMN_PARAMS, APP_NAME, APP_VERSION
    );
    let resp: ApiResponse<Vec<Measurement>> = client.get(&url).send().await?.json().await?;
    Ok(resp.payload)
}

async fn fetch_smn_daterange(
    client: &reqwest::Client,
    location: &str,
    start: &str,
    end: &str,
) -> Result<Vec<Measurement>, Box<dyn std::error::Error>> {
    let url = format!(
        "{}/daterange?locations={}&parameters={}&startdate={}T00:00:00Z&enddate={}T23:59:59Z&app={}&version={}",
        SMN_URL, location, SMN_PARAMS, start, end, APP_NAME, APP_VERSION
    );
    let resp: ApiResponse<Vec<Measurement>> = client.get(&url).send().await?.json().await?;
    Ok(resp.payload)
}

/// Fetch surface water temperature from Datalakes (EAWAG) for Lake Murten.
/// Returns (unix_ts, °C) pairs at the surface depth (lowest `y`-value, ~0.5m)
/// across all monthly JSON files that overlap [start, end].
async fn fetch_datalakes_murten_temp(
    client: &reqwest::Client,
    start: &str,
    end: &str,
) -> Result<Vec<(i64, f64)>, Box<dyn std::error::Error>> {
    #[derive(serde::Deserialize)]
    struct FileEntry {
        id: i64,
        filetype: Option<String>,
        mindatetime: Option<String>,
        maxdatetime: Option<String>,
    }
    let files: Vec<FileEntry> = client
        .get("https://api.datalakes-eawag.ch/files?datasets_id=956")
        .send().await?.json().await?;

    let start_dt = format!("{}T00:00:00Z", start);
    let end_dt = format!("{}T23:59:59Z", end);
    let start_ts = chrono::NaiveDate::parse_from_str(start, "%Y-%m-%d")
        .map(|d| d.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp())
        .unwrap_or(0);
    let end_ts = chrono::NaiveDate::parse_from_str(end, "%Y-%m-%d")
        .map(|d| d.and_hms_opt(23, 59, 59).unwrap().and_utc().timestamp())
        .unwrap_or(i64::MAX);

    let mut wanted: Vec<&FileEntry> = files.iter()
        .filter(|f| f.filetype.as_deref() == Some("json"))
        .filter(|f| match (&f.mindatetime, &f.maxdatetime) {
            (Some(mn), Some(mx)) => mn.as_str() <= end_dt.as_str() && mx.as_str() >= start_dt.as_str(),
            _ => false,
        })
        .collect();
    wanted.sort_by(|a, b| a.mindatetime.cmp(&b.mindatetime));

    #[derive(serde::Deserialize)]
    struct Raw {
        x: Vec<Option<f64>>,             // unix seconds
        y: Vec<f64>,                     // depths
        z: Vec<Vec<Option<f64>>>,        // [depth_idx][time_idx]; null = missing
    }

    let mut out: Vec<(i64, f64)> = Vec::new();
    for f in wanted {
        let url = format!("https://api.datalakes-eawag.ch/files/{}?get=raw", f.id);
        let raw: Raw = client.get(&url).send().await?.json().await?;
        let surf_idx = (0..raw.y.len())
            .min_by(|&a, &b| raw.y[a].partial_cmp(&raw.y[b]).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or(0);
        if surf_idx >= raw.z.len() { continue; }
        let surf = &raw.z[surf_idx];
        for (i, t_opt) in raw.x.iter().enumerate() {
            let (Some(t), Some(Some(v))) = (t_opt, surf.get(i)) else { continue };
            let ts = *t as i64;
            if ts < start_ts || ts > end_ts { continue; }
            if v.is_finite() && *v > -50.0 && *v < 60.0 {
                out.push((ts, *v));
            }
        }
    }
    Ok(out)
}

async fn fetch_hydro_daterange(
    client: &reqwest::Client,
    location: &str,
    parameter: &str,
    start: &str,
    end: &str,
) -> Result<Vec<Measurement>, Box<dyn std::error::Error>> {
    let url = format!(
        "{}/daterange?locations={}&parameters={}&startdate={}T00:00:00Z&enddate={}T23:59:59Z&app={}&version={}",
        BASE_URL, location, parameter, start, end, APP_NAME, APP_VERSION
    );
    let resp: ApiResponse<Vec<Measurement>> = client.get(&url).send().await?.json().await?;
    Ok(resp.payload)
}

fn smn_label(par: &str) -> &str {
    match par {
        "tt" => "Temperatur",
        "td" => "Taupunkt",
        "rr" => "Niederschlag",
        "ss" => "Sonne",
        "rad" => "Strahlung",
        "rh" => "Feuchtigkeit",
        "dd" => "Windrichtung",
        "ff" => "Wind",
        "fx" => "Böen",
        "qfe" => "Luftdruck",
        _ => par,
    }
}

fn smn_unit(par: &str) -> &str {
    match par {
        "tt" | "td" => "°C",
        "rr" => "mm",
        "ss" => "min",
        "rad" => "W/m²",
        "rh" => "%",
        "dd" => "°",
        "ff" | "fx" => "km/h",
        "qfe" => "hPa",
        _ => "",
    }
}

// --- Open-Meteo (Ermioni) ---

#[derive(Debug, Deserialize)]
struct OpenMeteoResponse {
    #[serde(default)]
    current: Option<OpenMeteoCurrent>,
    #[serde(default)]
    hourly: Option<OpenMeteoHourly>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoCurrent {
    #[serde(default)]
    temperature_2m: Option<f64>,
    #[serde(default)]
    wind_speed_10m: Option<f64>,
    #[serde(default)]
    wind_direction_10m: Option<f64>,
    #[serde(default)]
    wind_gusts_10m: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoHourly {
    time: Vec<String>,
    #[serde(default)]
    temperature_2m: Option<Vec<Option<f64>>>,
    #[serde(default)]
    wind_speed_10m: Option<Vec<Option<f64>>>,
    #[serde(default)]
    wind_direction_10m: Option<Vec<Option<f64>>>,
    #[serde(default)]
    wind_gusts_10m: Option<Vec<Option<f64>>>,
    #[serde(default)]
    relative_humidity_2m: Option<Vec<Option<f64>>>,
    #[serde(default)]
    pressure_msl: Option<Vec<Option<f64>>>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoMarineResponse {
    #[serde(default)]
    hourly: Option<OpenMeteoMarineHourly>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoMarineHourly {
    #[allow(dead_code)]
    time: Vec<String>,
    #[serde(default)]
    wave_height: Option<Vec<Option<f64>>>,
    #[serde(default)]
    wind_wave_direction: Option<Vec<Option<f64>>>,
    #[serde(default)]
    wind_wave_period: Option<Vec<Option<f64>>>,
}

const ERMIONI_LAT: f64 = 37.38;
const ERMIONI_LON: f64 = 23.25;

async fn fetch_open_meteo_current(
    client: &reqwest::Client,
) -> Result<OpenMeteoResponse, Box<dyn std::error::Error>> {
    let url = format!(
        "{}?latitude={}&longitude={}&current=temperature_2m,wind_speed_10m,wind_direction_10m,wind_gusts_10m&timezone=Europe/Athens",
        OPEN_METEO_URL, ERMIONI_LAT, ERMIONI_LON
    );
    let resp: OpenMeteoResponse = client.get(&url).send().await?.json().await?;
    Ok(resp)
}

async fn fetch_open_meteo_hourly(
    client: &reqwest::Client,
    start: &str,
    end: &str,
    is_archive: bool,
) -> Result<OpenMeteoResponse, Box<dyn std::error::Error>> {
    let base = if is_archive { OPEN_METEO_ARCHIVE } else { OPEN_METEO_URL };
    let mut url = format!(
        "{}?latitude={}&longitude={}&hourly=temperature_2m,wind_speed_10m,wind_direction_10m,wind_gusts_10m,relative_humidity_2m,pressure_msl&timezone=Europe/Athens",
        base, ERMIONI_LAT, ERMIONI_LON
    );
    if is_archive {
        url.push_str(&format!("&start_date={}&end_date={}", start, end));
    } else {
        url.push_str(&format!("&start_date={}&end_date={}", start, end));
    }
    let resp: OpenMeteoResponse = client.get(&url).send().await?.json().await?;
    Ok(resp)
}

async fn fetch_open_meteo_marine(
    client: &reqwest::Client,
    start: &str,
    end: &str,
) -> Result<OpenMeteoMarineResponse, Box<dyn std::error::Error>> {
    let url = format!(
        "{}?latitude={}&longitude={}&hourly=wave_height,wind_wave_direction,wind_wave_period&timezone=Europe/Athens&start_date={}&end_date={}",
        OPEN_METEO_MARINE, ERMIONI_LAT, ERMIONI_LON, start, end
    );
    let resp: OpenMeteoMarineResponse = client.get(&url).send().await?.json().await?;
    Ok(resp)
}

// --- Poseidon API (HCMR) ---

async fn fetch_poseidon_token(
    client: &reqwest::Client,
    username: &str,
    password: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    // Try password grant first (username/password login)
    let params = [
        ("grant_type", "password"),
        ("username", username),
        ("password", password),
    ];
    let resp: serde_json::Value = client
        .post(POSEIDON_TOKEN_URL)
        .form(&params)
        .send()
        .await?
        .json()
        .await?;

    if let Some(token) = resp["access_token"].as_str() {
        return Ok(token.to_string());
    }

    // Fallback: try client_credentials grant
    let params2 = [
        ("grant_type", "client_credentials"),
        ("client_id", username),
        ("client_secret", password),
    ];
    let resp2: serde_json::Value = client
        .post(POSEIDON_TOKEN_URL)
        .form(&params2)
        .send()
        .await?
        .json()
        .await?;

    resp2["access_token"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| format!("Poseidon token error: password={}, client_credentials={}", resp, resp2).into())
}

async fn fetch_poseidon_platforms(
    client: &reqwest::Client,
    token: &str,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let url = format!("{}/platforms/", POSEIDON_API);
    let resp: serde_json::Value = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await?
        .json()
        .await?;
    Ok(resp)
}

async fn fetch_poseidon_data(
    client: &reqwest::Client,
    token: &str,
    platform: &str,
    params: &str,
    start: &str,
    end: &str,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let url = format!(
        "{}/data/{}/?param__pname__in={}&dt__gte={} 00:00:00&dt__lte={} 23:59:59&limit=1000&ordering=-dt",
        POSEIDON_API, platform, params, start, end
    );
    let resp: serde_json::Value = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await?
        .json()
        .await?;
    Ok(resp)
}

// --- Main ---

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let client = reqwest::Client::new();

    match cli.command {
        Commands::Locations { filter } => {
            let locations = fetch_locations(&client).await?;
            let mut entries: Vec<_> = locations.iter().collect();
            entries.sort_by_key(|(k, _)| k.to_string());

            println!(
                "{:<6} {:<25} {:<25} {:<8} {:>9} {:>9}",
                "ID", "Name", "Gewässer", "Typ", "Lat", "Lon"
            );
            println!("{}", "-".repeat(85));

            for (id, loc) in &entries {
                let d = &loc.details;
                if let Some(ref f) = filter {
                    let f_lower = f.to_lowercase();
                    if !d.water_body_name.to_lowercase().contains(&f_lower)
                        && !d.name.to_lowercase().contains(&f_lower)
                    {
                        continue;
                    }
                }
                println!(
                    "{:<6} {:<25} {:<25} {:<8} {:>9.4} {:>9.4}",
                    id, d.name, d.water_body_name, d.water_body_type, d.lat, d.lon
                );
            }
        }

        Commands::Parameters => {
            let params = fetch_parameters(&client).await?;
            let mut entries: Vec<_> = params.iter().collect();
            entries.sort_by_key(|(k, _)| k.to_string());

            println!(
                "{:<15} {:<30} {:<10}",
                "Parameter", "Beschreibung", "Einheit"
            );
            println!("{}", "-".repeat(55));
            for (_, p) in &entries {
                println!("{:<15} {:<30} {:<10}", p.name, p.details.name, p.unit);
            }
        }

        Commands::Latest {
            locations,
            parameters,
        } => {
            let locations_map = fetch_locations(&client).await?;
            let measurements = fetch_latest(&client, &locations, &parameters).await?;

            if measurements.is_empty() {
                println!("Keine Messwerte gefunden.");
                return Ok(());
            }

            // Group by location
            let mut by_loc: HashMap<String, Vec<&Measurement>> = HashMap::new();
            for m in &measurements {
                by_loc.entry(m.loc.clone()).or_default().push(m);
            }

            let mut loc_ids: Vec<_> = by_loc.keys().cloned().collect();
            loc_ids.sort();

            for loc_id in &loc_ids {
                let measures = &by_loc[loc_id];
                let loc_name = locations_map
                    .get(loc_id.as_str())
                    .map(|l| format!("{} ({})", l.details.name, l.details.water_body_name))
                    .unwrap_or_else(|| loc_id.clone());

                println!("\n Station {}: {}", loc_id, loc_name);
                if let Some(m) = measures.first() {
                    println!("  Zeitpunkt: {}", format_timestamp(m.timestamp));
                }
                println!("  {}", "-".repeat(40));
                for m in measures {
                    println!(
                        "  {:<15} {:>10.2} {}",
                        par_label(&m.par),
                        m.val,
                        par_unit(&m.par)
                    );
                }
            }
            println!();
        }

        Commands::History {
            location,
            parameter,
            range,
            every,
        } => {
            let locations_map = fetch_locations(&client).await?;
            let loc_name = locations_map
                .get(location.as_str())
                .map(|l| format!("{} ({})", l.details.name, l.details.water_body_name))
                .unwrap_or_else(|| location.clone());

            println!(
                "\n Historische Daten — Station {}: {}",
                location, loc_name
            );
            println!(
                "  Parameter: {}  |  Zeitraum: {}  |  Aggregation: {} (Mittelwert)",
                parameter, range, every
            );
            println!("  Quelle: BAFU via InfluxDB\n");

            let points = fetch_history(&client, &location, &parameter, &range, &every).await?;

            if points.is_empty() {
                println!("  Keine Daten gefunden.");
                return Ok(());
            }

            let unit = par_unit(&parameter);
            println!("  {:<18} {:>10} {}", "Datum", "Wert", unit);
            println!("  {}", "-".repeat(35));

            let min = points
                .iter()
                .map(|p| p.value)
                .fold(f64::INFINITY, f64::min);
            let max = points
                .iter()
                .map(|p| p.value)
                .fold(f64::NEG_INFINITY, f64::max);
            let avg = points.iter().map(|p| p.value).sum::<f64>() / points.len() as f64;

            for p in &points {
                println!("  {:<18} {:>10.2} {}", p.time, p.value, unit);
            }

            println!("\n  {}", "-".repeat(35));
            println!("  {:<18} {:>10.2} {}", "Minimum", min, unit);
            println!("  {:<18} {:>10.2} {}", "Maximum", max, unit);
            println!("  {:<18} {:>10.2} {}", "Durchschnitt", avg, unit);
            println!("  Datenpunkte: {}", points.len());
            println!();
        }

        Commands::Zurichsee => {
            let measurements =
                fetch_latest(&client, "2209", "height,temperature,flow").await?;

            let now = Utc::now();
            let monat = now.format("%m").to_string().parse::<u32>().unwrap_or(1);

            println!("\n Zürichsee — Pegel Zürich (Station 2209)");
            println!("  Quelle: BAFU / api.existenz.ch");

            if let Some(m) = measurements.first() {
                println!("  Zeitpunkt: {}", format_timestamp(m.timestamp));
            }
            println!("  {}", "-".repeat(45));

            let mut pegel_wert: Option<f64> = None;
            for m in &measurements {
                if m.par == "height" {
                    pegel_wert = Some(m.val);
                }
                println!(
                    "  {:<15} {:>10.2} {}",
                    par_label(&m.par),
                    m.val,
                    par_unit(&m.par)
                );
            }

            if let Some(pegel) = pegel_wert {
                let bewertung = bewerte_zurichsee_pegel(pegel, monat);
                println!();
                println!("  Reglement 1977: [{}]", bewertung.status);
                println!("  {}", bewertung.beschreibung);
            }
            println!();
        }

        Commands::Temperaturen { sort, filter } => {
            let (locations_map, measurements) = tokio::try_join!(
                fetch_locations(&client),
                fetch_latest(&client, "", "temperature"),
            )?;

            if measurements.is_empty() {
                println!("Keine Temperaturdaten gefunden.");
                return Ok(());
            }

            // Build display rows: (station_name, water_body, water_type, temp, timestamp)
            let mut rows: Vec<(String, String, String, f64, i64)> = Vec::new();
            for m in &measurements {
                let (name, water, wtype) = locations_map
                    .get(m.loc.as_str())
                    .map(|l| {
                        (
                            l.details.name.clone(),
                            l.details.water_body_name.clone(),
                            l.details.water_body_type.clone(),
                        )
                    })
                    .unwrap_or_else(|| (m.loc.clone(), "?".into(), "?".into()));

                if let Some(ref f) = filter {
                    let f_lower = f.to_lowercase();
                    if !water.to_lowercase().contains(&f_lower)
                        && !name.to_lowercase().contains(&f_lower)
                    {
                        continue;
                    }
                }

                rows.push((name, water, wtype, m.val, m.timestamp));
            }

            match sort.as_str() {
                "name" => rows.sort_by(|a, b| a.0.cmp(&b.0)),
                "gewaesser" => rows.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0))),
                _ => rows.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal)),
            }

            println!(
                "\n Wassertemperaturen — {} Stationen",
                rows.len()
            );
            if let Some(m) = measurements.first() {
                println!("  Zeitpunkt: {}", format_timestamp(m.timestamp));
            }
            println!("  Quelle: BAFU / api.existenz.ch\n");

            println!(
                "  {:<25} {:<25} {:<8} {:>8}",
                "Station", "Gewässer", "Typ", "°C"
            );
            println!("  {}", "-".repeat(70));

            for (name, water, wtype, temp, _) in &rows {
                println!(
                    "  {:<25} {:<25} {:<8} {:>8.1}",
                    name, water, wtype, temp
                );
            }
            println!();
        }

        Commands::Seetemperatur {
            station,
            start,
            end,
            aktuell,
            datum,
        } => {
            let now = Utc::now();
            let end_date = end.unwrap_or_else(|| now.format("%Y-%m-%d").to_string());

            if let Some(ref tag) = datum {
                // All 10-minute data points for a single day — merge both stations
                let next_day = chrono::NaiveDate::parse_from_str(tag, "%Y-%m-%d")
                    .map(|d| d.succ_opt().unwrap_or(d).format("%Y-%m-%d").to_string())
                    .unwrap_or_else(|_| tag.clone());

                let url_tb = format!(
                    "{}/measurements/tiefenbrunnen?startDate={}&endDate={}&sort=timestamp_cet%20asc&limit=1000",
                    TECDOTTIR_URL, tag, next_day
                );
                let url_mq = format!(
                    "{}/measurements/mythenquai?startDate={}&endDate={}&sort=timestamp_cet%20asc&limit=1000",
                    TECDOTTIR_URL, tag, next_day
                );

                let (resp_tb, resp_mq) = tokio::try_join!(
                    async { client.get(&url_tb).send().await?.json::<TecdottirResponse>().await },
                    async { client.get(&url_mq).send().await?.json::<TecdottirResponse>().await },
                )?;

                // Index mythenquai by timestamp for merging
                let mq_by_time: HashMap<String, &TecdottirMeasurement> = resp_mq
                    .result
                    .iter()
                    .map(|m| {
                        let key = if m.timestamp.len() >= 16 {
                            m.timestamp[11..16].to_string()
                        } else {
                            m.timestamp.clone()
                        };
                        (key, m)
                    })
                    .collect();

                println!(
                    "\n Zürichsee — alle Messwerte {}",
                    tag
                );
                println!("  Quellen: Tiefenbrunnen (T) + Mythenquai (M) — Wasserschutzpolizei Zürich");
                println!("  Felder: Wasser/Luft/Chill/Tau/Feuchte/Wind/Böen/Bft/Richtung = T, Regen/Sonne/Pegel = M\n");

                if resp_tb.result.is_empty() {
                    println!("  Keine Daten für diesen Tag.");
                    return Ok(());
                }

                println!(
                    "  {:<6} {:>6} {:>6} {:>6} {:>5} {:>5} {:>5} {:>4} {:>4} {:>6} {:>6} {:>5} {:>5} {:>7}",
                    "Zeit", "Wass.", "Luft", "Chill", "Tau", "Feu%", "Wind", "Böen", "Bft", "Ri°", "Druck", "Regen", "Sonn", "Pegel"
                );
                println!(
                    "  {:<6} {:>6} {:>6} {:>6} {:>5} {:>5} {:>5} {:>4} {:>4} {:>6} {:>6} {:>5} {:>5} {:>7}",
                    "", "T °C", "T °C", "T °C", "T°C", "T %", "T m/s", "T", "T", "T", "T hPa", "M mm", "M W/m²", "M m"
                );
                println!("  {}", "-".repeat(102));

                let mut min_w = f64::INFINITY;
                let mut max_w = f64::NEG_INFINITY;
                let mut sum_w = 0.0;
                let mut count = 0usize;

                for m in &resp_tb.result {
                    let time = if m.timestamp.len() >= 16 {
                        m.timestamp[11..16].to_string()
                    } else {
                        m.timestamp.clone()
                    };

                    let v = &m.values;
                    let wt = v.water_temperature.value.unwrap_or(f64::NAN);
                    let at = v.air_temperature.value.unwrap_or(f64::NAN);
                    let wc = v.windchill.as_ref().and_then(|x| x.value);
                    let dp = v.dew_point.as_ref().and_then(|x| x.value);
                    let hu = v.humidity.as_ref().and_then(|x| x.value);
                    let ws = v.wind_speed_avg_10min.as_ref().and_then(|x| x.value);
                    let wg = v.wind_gust_max_10min.as_ref().and_then(|x| x.value);
                    let wf = v.wind_force_avg_10min.as_ref().and_then(|x| x.value);
                    let wd = v.wind_direction.as_ref().and_then(|x| x.value);
                    let bp = v.barometric_pressure_qfe.as_ref().and_then(|x| x.value);

                    // Precipitation, radiation, water_level from Mythenquai
                    let (pr, gr, wl) = if let Some(mq) = mq_by_time.get(&time) {
                        let mv = &mq.values;
                        (
                            mv.precipitation.as_ref().and_then(|x| x.value),
                            mv.global_radiation.as_ref().and_then(|x| x.value),
                            mv.water_level.as_ref().and_then(|x| x.value),
                        )
                    } else {
                        (None, None, None)
                    };

                    println!(
                        "  {:<6} {:>6} {:>6} {:>6} {:>5} {:>5} {:>5} {:>4} {:>4} {:>6} {:>6} {:>5} {:>5} {:>7}",
                        time,
                        fmt_opt_f1(Some(wt)),
                        fmt_opt_f1(Some(at)),
                        fmt_opt_f1(wc),
                        fmt_opt_f1(dp),
                        fmt_opt_f0(hu),
                        fmt_opt_f1(ws),
                        fmt_opt_f1(wg),
                        fmt_opt_f0(wf),
                        fmt_opt_f0(wd),
                        fmt_opt_f0(bp),
                        fmt_opt_f1(pr),
                        fmt_opt_f0(gr),
                        fmt_opt_f1(wl),
                    );

                    if !wt.is_nan() {
                        if wt < min_w { min_w = wt; }
                        if wt > max_w { max_w = wt; }
                        sum_w += wt;
                        count += 1;
                    }
                }

                if count > 0 {
                    let avg_w = sum_w / count as f64;
                    println!("\n  {}", "-".repeat(102));
                    println!(
                        "  Wassertemperatur (T): Min {:.1}°C | Max {:.1}°C | Durchschnitt {:.1}°C",
                        min_w, max_w, avg_w
                    );
                    println!("  Messpunkte: {} (alle 10 Minuten)", count);
                    println!("  T = Tiefenbrunnen, M = Mythenquai");
                }
                println!();
            } else if aktuell {
                // Fetch latest from both stations
                let start_date = (now - chrono::Duration::days(2))
                    .format("%Y-%m-%d")
                    .to_string();
                let url_tb = format!(
                    "{}/measurements/tiefenbrunnen?startDate={}&endDate={}&sort=timestamp_cet%20desc&limit=1",
                    TECDOTTIR_URL, start_date, end_date
                );
                let url_mq = format!(
                    "{}/measurements/mythenquai?startDate={}&endDate={}&sort=timestamp_cet%20desc&limit=1",
                    TECDOTTIR_URL, start_date, end_date
                );

                let (resp_tb, resp_mq) = tokio::try_join!(
                    async { client.get(&url_tb).send().await?.json::<TecdottirResponse>().await },
                    async { client.get(&url_mq).send().await?.json::<TecdottirResponse>().await },
                )?;

                println!("\n Zürichsee — aktuelle Messwerte");
                println!("  Quellen: Tiefenbrunnen (T) + Mythenquai (M)\n");

                if let Some(tb) = resp_tb.result.last() {
                    let v = &tb.values;
                    println!("  Zeitpunkt:          {}", &tb.timestamp[..19]);
                    println!("  {}", "-".repeat(45));
                    println!("  {:<20} {:>6.1} °C  (T)", "Wassertemp:", v.water_temperature.value.unwrap_or(f64::NAN));
                    println!("  {:<20} {:>6.1} °C  (T)", "Lufttemp:", v.air_temperature.value.unwrap_or(f64::NAN));
                    print_opt_src("Windchill:", &v.windchill, "°C", 1, "T");
                    print_opt_src("Taupunkt:", &v.dew_point, "°C", 1, "T");
                    print_opt_src("Feuchtigkeit:", &v.humidity, "%", 0, "T");
                    print_opt_src("Wind (10min):", &v.wind_speed_avg_10min, "m/s", 1, "T");
                    print_opt_src("Böen (max):", &v.wind_gust_max_10min, "m/s", 1, "T");
                    print_opt_src("Windstärke:", &v.wind_force_avg_10min, "bft", 0, "T");
                    if let Some(x) = &v.wind_direction {
                        if let Some(deg) = x.value {
                            println!("  {:<20} {:>6.0}° ({})  (T)", "Windrichtung:", deg, wind_direction_label(deg));
                        }
                    }
                    print_opt_src("Luftdruck:", &v.barometric_pressure_qfe, "hPa", 0, "T");
                }

                if let Some(mq) = resp_mq.result.last() {
                    let v = &mq.values;
                    print_opt_src("Niederschlag:", &v.precipitation, "mm", 1, "M");
                    print_opt_src("Strahlung:", &v.global_radiation, "W/m²", 0, "M");
                    print_opt_src("Pegel:", &v.water_level, "m", 2, "M");
                    println!("  {:<20} {:>6.1} °C  (M)", "Wassertemp (M):", v.water_temperature.value.unwrap_or(f64::NAN));
                }

                if resp_tb.result.is_empty() && resp_mq.result.is_empty() {
                    println!("  Keine aktuellen Daten verfügbar.");
                }
                println!();
            } else {
                // Historical: paginate through data, sample daily
                let start_date = start.unwrap_or_else(|| {
                    (now - chrono::Duration::days(90))
                        .format("%Y-%m-%d")
                        .to_string()
                });

                println!(
                    "\n Zürichsee Wassertemperatur — {}",
                    station
                );
                println!(
                    "  Zeitraum: {} bis {}",
                    start_date, end_date
                );
                println!("  Quelle: Stadt Zürich / Wasserschutzpolizei\n");

                // Fetch with high limit (API max 1000 per call)
                // For 3 months at 10-min intervals = ~13000 points
                // We paginate and sample one value per day (noon)
                let mut all_points: Vec<(String, f64, f64)> = Vec::new(); // (date, water_t, air_t)
                let mut offset = 0u32;
                let page_size = 1000u32;
                let mut last_date = String::new();

                loop {
                    let url = format!(
                        "{}/measurements/{}?startDate={}&endDate={}&sort=timestamp_cet%20asc&limit={}&offset={}",
                        TECDOTTIR_URL, station, start_date, end_date, page_size, offset
                    );
                    let resp: TecdottirResponse = client.get(&url).send().await?.json().await?;
                    let count = resp.result.len();

                    for m in &resp.result {
                        // Take one reading per day (the first one we see for each date)
                        let date = m.timestamp[..10].to_string();
                        if date != last_date {
                            let water_t = m.values.water_temperature.value.unwrap_or(f64::NAN);
                            let air_t = m.values.air_temperature.value.unwrap_or(f64::NAN);
                            if !water_t.is_nan() {
                                all_points.push((date.clone(), water_t, air_t));
                            }
                            last_date = date;
                        }
                    }

                    if count < page_size as usize {
                        break;
                    }
                    offset += page_size;

                    // Safety: don't fetch more than ~15000 records
                    if offset > 15000 {
                        break;
                    }
                }

                if all_points.is_empty() {
                    println!("  Keine Daten gefunden.");
                    return Ok(());
                }

                println!(
                    "  {:<12} {:>10} {:>10}",
                    "Datum", "Wasser °C", "Luft °C"
                );
                println!("  {}", "-".repeat(35));

                let mut min_w = f64::INFINITY;
                let mut max_w = f64::NEG_INFINITY;
                let mut sum_w = 0.0;

                for (date, water_t, air_t) in &all_points {
                    // Reformat date from YYYY-MM-DD to DD.MM.YYYY
                    let nice_date = if date.len() == 10 {
                        format!("{}.{}.{}", &date[8..10], &date[5..7], &date[0..4])
                    } else {
                        date.clone()
                    };
                    println!(
                        "  {:<12} {:>10.1} {:>10.1}",
                        nice_date, water_t, air_t
                    );
                    if *water_t < min_w {
                        min_w = *water_t;
                    }
                    if *water_t > max_w {
                        max_w = *water_t;
                    }
                    sum_w += water_t;
                }

                let avg_w = sum_w / all_points.len() as f64;
                println!("\n  {}", "-".repeat(35));
                println!("  {:<12} {:>10.1} °C", "Minimum", min_w);
                println!("  {:<12} {:>10.1} °C", "Maximum", max_w);
                println!("  {:<12} {:>10.1} °C", "Durchschnitt", avg_w);
                println!("  Datenpunkte: {} Tage", all_points.len());
                println!();
            }
        }

        Commands::Silvaplana { start, end, datum, aktuell } => {
            let now = Utc::now();
            let today = now.format("%Y-%m-%d").to_string();

            if aktuell {
                // Current values: SMN (SIA) + Hydro (2073)
                let (smn, hydro) = tokio::try_join!(
                    fetch_smn_latest(&client, "SIA"),
                    fetch_latest(&client, "2073", "height"),
                )?;

                println!("\n Silvaplana — aktuelle Messwerte");
                println!("  Quellen: MeteoSwiss SIA (Segl-Maria) + BAFU 2073\n");

                if let Some(m) = smn.first() {
                    println!("  Zeitpunkt:        {}", format_timestamp(m.timestamp));
                }
                println!("  {}", "-".repeat(45));

                // Show SMN data in a nice order
                let order = ["dd", "ff", "fx", "tt", "td", "rh", "qfe", "rr", "ss", "rad"];
                for par in &order {
                    if let Some(m) = smn.iter().find(|m| m.par == *par) {
                        if *par == "dd" {
                            println!(
                                "  {:<20} {:>6.0}{}  ({})  (SIA)",
                                "Windrichtung:", m.val, smn_unit(par), wind_direction_label(m.val)
                            );
                        } else {
                            let decimals = match *par {
                                "dd" | "ss" | "rad" => 0,
                                _ => 1,
                            };
                            match decimals {
                                0 => println!("  {:<20} {:>6.0} {}  (SIA)", smn_label(par), m.val, smn_unit(par)),
                                _ => println!("  {:<20} {:>6.1} {}  (SIA)", smn_label(par), m.val, smn_unit(par)),
                            }
                        }
                    }
                }

                // Pegel from BAFU
                if let Some(m) = hydro.first() {
                    println!("  {:<20} {:>6.2} {}  (BAFU 2073)", "Pegel:", m.val, "m ü.M.");
                }
                println!();

            } else if let Some(ref tag) = datum {
                // All 10-minute values for a single day
                let next_day = chrono::NaiveDate::parse_from_str(tag, "%Y-%m-%d")
                    .map(|d| d.succ_opt().unwrap_or(d).format("%Y-%m-%d").to_string())
                    .unwrap_or_else(|_| tag.clone());

                let smn = fetch_smn_daterange(&client, "SIA", tag, &next_day).await?;

                println!("\n Silvaplana — alle Messwerte {}", tag);
                println!("  Quelle: MeteoSwiss SIA (Segl-Maria)\n");

                if smn.is_empty() {
                    println!("  Keine Daten für diesen Tag.");
                    return Ok(());
                }

                // Group by timestamp
                let mut by_ts: std::collections::BTreeMap<i64, HashMap<String, f64>> = std::collections::BTreeMap::new();
                for m in &smn {
                    by_ts.entry(m.timestamp).or_default().insert(m.par.clone(), m.val);
                }

                println!(
                    "  {:<6} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>6} {:>5} {:>5} {:>5}",
                    "Zeit", "Wind", "Böen", "Ri°", "Temp", "Taup", "Feu%", "Druck", "Regen", "Sonne", "Strhl"
                );
                println!(
                    "  {:<6} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>6} {:>5} {:>5} {:>5}",
                    "", "km/h", "km/h", "", "°C", "°C", "%", "hPa", "mm", "min", "W/m²"
                );
                println!("  {}", "-".repeat(75));

                let mut max_ff = f64::NEG_INFINITY;
                let mut max_fx = f64::NEG_INFINITY;
                let mut max_ff_time = String::new();
                let mut max_fx_time = String::new();

                for (ts, vals) in &by_ts {
                    let time = format_timestamp(*ts);
                    let short_time = if time.len() >= 16 { &time[11..16] } else { &time };

                    let ff = vals.get("ff").copied().unwrap_or(f64::NAN);
                    let fx = vals.get("fx").copied().unwrap_or(f64::NAN);
                    let dd = vals.get("dd").copied().unwrap_or(f64::NAN);
                    let tt = vals.get("tt").copied().unwrap_or(f64::NAN);
                    let td = vals.get("td").copied().unwrap_or(f64::NAN);
                    let rh = vals.get("rh").copied().unwrap_or(f64::NAN);
                    let qfe = vals.get("qfe").copied().unwrap_or(f64::NAN);
                    let rr = vals.get("rr").copied().unwrap_or(f64::NAN);
                    let ss = vals.get("ss").copied().unwrap_or(f64::NAN);
                    let rad = vals.get("rad").copied().unwrap_or(f64::NAN);

                    let dir_str = if dd.is_nan() { "-".into() } else { format!("{:.0} {}", dd, wind_direction_label(dd)) };

                    println!(
                        "  {:<6} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>6} {:>5} {:>5} {:>5}",
                        short_time,
                        fmt_opt_f1(Some(ff)), fmt_opt_f1(Some(fx)), dir_str,
                        fmt_opt_f1(Some(tt)), fmt_opt_f1(Some(td)), fmt_opt_f0(Some(rh)),
                        fmt_opt_f1(Some(qfe)), fmt_opt_f1(Some(rr)),
                        fmt_opt_f0(Some(ss)), fmt_opt_f0(Some(rad)),
                    );

                    if !ff.is_nan() && ff > max_ff { max_ff = ff; max_ff_time = short_time.to_string(); }
                    if !fx.is_nan() && fx > max_fx { max_fx = fx; max_fx_time = short_time.to_string(); }
                }

                println!("\n  {}", "-".repeat(75));
                if max_ff > f64::NEG_INFINITY {
                    println!("  Wind max: {:.1} km/h ({}), Böen max: {:.1} km/h ({})",
                        max_ff, max_ff_time, max_fx, max_fx_time);
                }
                println!("  Messpunkte: {}", by_ts.len());
                println!();

            } else {
                // Date range: daily summary
                let start_date = start.unwrap_or_else(|| {
                    (now - chrono::Duration::days(30)).format("%Y-%m-%d").to_string()
                });
                let end_date = end.unwrap_or(today);

                let (smn, hydro_points) = tokio::try_join!(
                    fetch_smn_daterange(&client, "SIA", &start_date, &end_date),
                    fetch_history(&client, "2073", "height", "30d", "1d"),
                )?;

                println!("\n Silvaplana — Tagesübersicht");
                println!("  Zeitraum: {} bis {}", start_date, end_date);
                println!("  Quellen: MeteoSwiss SIA + BAFU 2073\n");

                // Group SMN by day, compute daily stats
                let mut by_day: std::collections::BTreeMap<String, Vec<&Measurement>> = std::collections::BTreeMap::new();
                for m in &smn {
                    let day = format_timestamp(m.timestamp);
                    let day_str = if day.len() >= 10 { day[..10].to_string() } else { day };
                    by_day.entry(day_str).or_default().push(m);
                }

                // Index hydro by date
                let pegel_by_day: HashMap<String, f64> = hydro_points.iter()
                    .map(|p| (p.time[..10].to_string(), p.value))
                    .collect();

                println!(
                    "  {:<12} {:>6} {:>6} {:>6} {:>6} {:>6} {:>8}",
                    "Datum", "Wind", "Böen", "Ri°", "Temp", "Regen", "Pegel"
                );
                println!(
                    "  {:<12} {:>6} {:>6} {:>6} {:>6} {:>6} {:>8}",
                    "", "km/h", "km/h", "avg", "°C", "mm", "m ü.M."
                );
                println!("  {}", "-".repeat(55));

                for (day, measures) in &by_day {
                    let avg = |par: &str| -> f64 {
                        let vals: Vec<f64> = measures.iter()
                            .filter(|m| m.par == par)
                            .map(|m| m.val)
                            .collect();
                        if vals.is_empty() { f64::NAN } else { vals.iter().sum::<f64>() / vals.len() as f64 }
                    };
                    let max = |par: &str| -> f64 {
                        measures.iter()
                            .filter(|m| m.par == par)
                            .map(|m| m.val)
                            .fold(f64::NEG_INFINITY, f64::max)
                    };
                    let sum = |par: &str| -> f64 {
                        measures.iter()
                            .filter(|m| m.par == par)
                            .map(|m| m.val)
                            .sum()
                    };

                    let ff_max = max("ff");
                    let fx_max = max("fx");
                    let dd_avg = avg("dd");
                    let tt_avg = avg("tt");
                    let rr_sum = sum("rr");
                    let pegel = pegel_by_day.get(day).copied().unwrap_or(f64::NAN);

                    let dir_str = if dd_avg.is_nan() { "-".into() } else {
                        wind_direction_label(dd_avg).to_string()
                    };

                    println!(
                        "  {:<12} {:>6} {:>6} {:>6} {:>6} {:>6} {:>8}",
                        day,
                        fmt_opt_f1(Some(ff_max)),
                        fmt_opt_f1(Some(fx_max)),
                        dir_str,
                        fmt_opt_f1(Some(tt_avg)),
                        fmt_opt_f1(Some(rr_sum)),
                        if pegel.is_nan() { "-".into() } else { format!("{:.2}", pegel) },
                    );
                }
                println!();
            }
        }

        Commands::Muestair { station, alle } => {
            // SLF IMIS-Messnetz (öffentliche API, kein Key): liefert immer die
            // letzten 24 h in 30-Minuten-Schritten. HS = Schneehöhe in cm.
            let base = "https://measurement-api.slf.ch/public/api/imis";
            let code = station.to_uppercase();
            let stations: Vec<serde_json::Value> = client.get(format!("{}/stations", base))
                .send().await?.error_for_status()?.json().await?;
            let meta = stations.iter().find(|s| s["code"] == code.as_str())
                .ok_or_else(|| format!("Unbekannte IMIS-Station: {}", code))?;
            let rows: Vec<serde_json::Value> = client.get(format!("{}/station/{}/measurements", base, code))
                .send().await?.error_for_status()?.json().await?;
            let f = |r: &serde_json::Value, k: &str| r[k].as_f64();
            let when = |r: &serde_json::Value| r["measure_date"].as_str()
                .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
                .map(|t| t.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M").to_string())
                .unwrap_or_default();

            println!("\n Ofenpass / Val Müstair — Schneehöhe ({} {}, {:.0} m ü.M.)",
                code, meta["label"].as_str().unwrap_or(""), meta["elevation"].as_f64().unwrap_or(0.0));
            println!("  Quelle: SLF IMIS-Messnetz");
            println!("  Station: https://maps.google.com/?q={:.4},{:.4}\n",
                meta["lat"].as_f64().unwrap_or(0.0), meta["lon"].as_f64().unwrap_or(0.0));

            let with_hs: Vec<&serde_json::Value> = rows.iter().filter(|r| f(r, "HS").is_some()).collect();
            let (Some(first), Some(last)) = (with_hs.first(), with_hs.last()) else {
                println!("  Keine Schneehöhen-Daten (HS) für diese Station.");
                return Ok(());
            };
            let hs: Vec<f64> = with_hs.iter().filter_map(|r| f(r, "HS")).collect();
            let hs_now = f(last, "HS").unwrap_or(0.0);
            let delta = hs_now - f(first, "HS").unwrap_or(hs_now);
            println!("  Zeitpunkt:           {}", when(last));
            println!("  {}", "-".repeat(45));
            println!("  {:<20} {:>6.0} cm", "Schneehöhe:", hs_now);
            println!("  {:<20} {:>+6.0} cm  (seit {})", "Änderung 24 h:", delta, when(first));
            println!("  {:<20} {:>6.0} / {:.0} cm", "Min / Max 24 h:",
                hs.iter().cloned().fold(f64::INFINITY, f64::min), hs.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
            if let Some(v) = f(last, "TA_30MIN_MEAN")   { println!("  {:<20} {:>6.1} °C", "Lufttemperatur:", v); }
            if let Some(v) = f(last, "TSS_30MIN_MEAN")  { println!("  {:<20} {:>6.1} °C", "Schneeoberfläche:", v); }
            if let Some(v) = f(last, "RH_30MIN_MEAN")   { println!("  {:<20} {:>6.0} %", "Luftfeuchtigkeit:", v); }
            if let Some(v) = f(last, "VW_30MIN_MEAN")   { println!("  {:<20} {:>6.1} m/s ({:.0} km/h)", "Wind:", v, v * 3.6); }
            if let Some(v) = f(last, "VW_30MIN_MAX")    { println!("  {:<20} {:>6.1} m/s ({:.0} km/h)", "Böen:", v, v * 3.6); }
            if let Some(v) = f(last, "DW_30MIN_MEAN")   { println!("  {:<20} {:>6.0}° ({})", "Windrichtung:", v, wind_direction_label(v)); }
            println!();

            if alle {
                println!("  {:<17} {:>8} {:>8} {:>8}", "Zeit", "HS cm", "Luft °C", "Wind m/s");
                for r in &rows {
                    let o = |v: Option<f64>, d: usize| v.map(|v| format!("{:.*}", d, v)).unwrap_or_else(|| "-".into());
                    println!("  {:<17} {:>8} {:>8} {:>8}", when(r),
                        o(f(r, "HS"), 0), o(f(r, "TA_30MIN_MEAN"), 1), o(f(r, "VW_30MIN_MEAN"), 1));
                }
                println!();
            }
        }

        Commands::Sihlsee { start, end, datum, aktuell } => {
            let now = Utc::now();
            let today = now.format("%Y-%m-%d").to_string();

            if aktuell {
                let smn = fetch_smn_latest(&client, "EIN").await?;

                println!("\n Sihlsee — aktuelle Messwerte");
                println!("  Quelle: MeteoSwiss EIN (Einsiedeln, 1.8 km vom Sihlsee)");
                println!("  Station: https://maps.google.com/?q=47.1330,8.7566\n");

                if let Some(m) = smn.first() {
                    println!("  Zeitpunkt:        {}", format_timestamp(m.timestamp));
                }
                println!("  {}", "-".repeat(45));

                let order = ["dd", "ff", "fx", "tt", "td", "rh", "qfe", "rr", "ss", "rad"];
                for par in &order {
                    if let Some(m) = smn.iter().find(|m| m.par == *par) {
                        if *par == "dd" {
                            println!("  {:<20} {:>6.0}° ({})  (EIN)", "Windrichtung:", m.val, wind_direction_label(m.val));
                        } else {
                            let decimals = match *par { "dd" | "ss" | "rad" => 0, _ => 1 };
                            match decimals {
                                0 => println!("  {:<20} {:>6.0} {}  (EIN)", smn_label(par), m.val, smn_unit(par)),
                                _ => println!("  {:<20} {:>6.1} {}  (EIN)", smn_label(par), m.val, smn_unit(par)),
                            }
                        }
                    }
                }
                println!();

            } else if let Some(ref tag) = datum {
                let next_day = chrono::NaiveDate::parse_from_str(tag, "%Y-%m-%d")
                    .map(|d| d.succ_opt().unwrap_or(d).format("%Y-%m-%d").to_string())
                    .unwrap_or_else(|_| tag.clone());

                let smn = fetch_smn_daterange(&client, "EIN", tag, &next_day).await?;

                println!("\n Sihlsee — alle Messwerte {}", tag);
                println!("  Quelle: MeteoSwiss EIN (Einsiedeln)");
                println!("  Station: https://maps.google.com/?q=47.1330,8.7566\n");

                if smn.is_empty() {
                    println!("  Keine Daten für diesen Tag.");
                    return Ok(());
                }

                let mut by_ts: std::collections::BTreeMap<i64, HashMap<String, f64>> = std::collections::BTreeMap::new();
                for m in &smn { by_ts.entry(m.timestamp).or_default().insert(m.par.clone(), m.val); }

                println!(
                    "  {:<6} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>6} {:>5} {:>5} {:>5}",
                    "Zeit", "Wind", "Böen", "Ri°", "Temp", "Taup", "Feu%", "Druck", "Regen", "Sonne", "Strhl"
                );
                println!(
                    "  {:<6} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>6} {:>5} {:>5} {:>5}",
                    "", "km/h", "km/h", "", "°C", "°C", "%", "hPa", "mm", "min", "W/m²"
                );
                println!("  {}", "-".repeat(75));

                let mut max_ff = f64::NEG_INFINITY;
                let mut max_fx = f64::NEG_INFINITY;
                let mut max_ff_time = String::new();
                let mut max_fx_time = String::new();

                for (ts, vals) in &by_ts {
                    let time = format_timestamp(*ts);
                    let short_time = if time.len() >= 16 { &time[11..16] } else { &time };

                    let ff = vals.get("ff").copied().unwrap_or(f64::NAN);
                    let fx = vals.get("fx").copied().unwrap_or(f64::NAN);
                    let dd = vals.get("dd").copied().unwrap_or(f64::NAN);
                    let tt = vals.get("tt").copied().unwrap_or(f64::NAN);
                    let td = vals.get("td").copied().unwrap_or(f64::NAN);
                    let rh = vals.get("rh").copied().unwrap_or(f64::NAN);
                    let qfe = vals.get("qfe").copied().unwrap_or(f64::NAN);
                    let rr = vals.get("rr").copied().unwrap_or(f64::NAN);
                    let ss = vals.get("ss").copied().unwrap_or(f64::NAN);
                    let rad = vals.get("rad").copied().unwrap_or(f64::NAN);

                    let dir_str = if dd.is_nan() { "-".into() } else { format!("{:.0} {}", dd, wind_direction_label(dd)) };

                    println!(
                        "  {:<6} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>6} {:>5} {:>5} {:>5}",
                        short_time, fmt_opt_f1(Some(ff)), fmt_opt_f1(Some(fx)), dir_str,
                        fmt_opt_f1(Some(tt)), fmt_opt_f1(Some(td)), fmt_opt_f0(Some(rh)),
                        fmt_opt_f1(Some(qfe)), fmt_opt_f1(Some(rr)), fmt_opt_f0(Some(ss)), fmt_opt_f0(Some(rad)),
                    );

                    if !ff.is_nan() && ff > max_ff { max_ff = ff; max_ff_time = short_time.to_string(); }
                    if !fx.is_nan() && fx > max_fx { max_fx = fx; max_fx_time = short_time.to_string(); }
                }

                println!("\n  {}", "-".repeat(75));
                if max_ff > f64::NEG_INFINITY {
                    println!("  Wind max: {:.1} km/h ({}), Böen max: {:.1} km/h ({})", max_ff, max_ff_time, max_fx, max_fx_time);
                }
                println!("  Messpunkte: {}", by_ts.len());
                println!();

            } else {
                let start_date = start.unwrap_or_else(|| {
                    (now - chrono::Duration::days(30)).format("%Y-%m-%d").to_string()
                });
                let end_date = end.unwrap_or(today);

                let smn = fetch_smn_daterange(&client, "EIN", &start_date, &end_date).await?;

                println!("\n Sihlsee — Tagesübersicht");
                println!("  Zeitraum: {} bis {}", start_date, end_date);
                println!("  Quelle: MeteoSwiss EIN (Einsiedeln)");
                println!("  Station: https://maps.google.com/?q=47.1330,8.7566\n");

                let mut by_day: std::collections::BTreeMap<String, Vec<&Measurement>> = std::collections::BTreeMap::new();
                for m in &smn {
                    let day = format_timestamp(m.timestamp);
                    let day_str = if day.len() >= 10 { day[..10].to_string() } else { day };
                    by_day.entry(day_str).or_default().push(m);
                }

                println!(
                    "  {:<12} {:>6} {:>6} {:>6} {:>6} {:>6}",
                    "Datum", "Wind", "Böen", "Ri°", "Temp", "Regen"
                );
                println!(
                    "  {:<12} {:>6} {:>6} {:>6} {:>6} {:>6}",
                    "", "km/h", "km/h", "avg", "°C", "mm"
                );
                println!("  {}", "-".repeat(48));

                for (day, measures) in &by_day {
                    let avg = |par: &str| -> f64 {
                        let vals: Vec<f64> = measures.iter().filter(|m| m.par == par).map(|m| m.val).collect();
                        if vals.is_empty() { f64::NAN } else { vals.iter().sum::<f64>() / vals.len() as f64 }
                    };
                    let max = |par: &str| -> f64 {
                        measures.iter().filter(|m| m.par == par).map(|m| m.val).fold(f64::NEG_INFINITY, f64::max)
                    };
                    let sum = |par: &str| -> f64 {
                        measures.iter().filter(|m| m.par == par).map(|m| m.val).sum()
                    };

                    let ff_max = max("ff");
                    let fx_max = max("fx");
                    let dd_avg = avg("dd");
                    let tt_avg = avg("tt");
                    let rr_sum = sum("rr");

                    let dir_str = if dd_avg.is_nan() { "-".into() } else { wind_direction_label(dd_avg).to_string() };

                    println!(
                        "  {:<12} {:>6} {:>6} {:>6} {:>6} {:>6}",
                        day, fmt_opt_f1(Some(ff_max)), fmt_opt_f1(Some(fx_max)),
                        dir_str, fmt_opt_f1(Some(tt_avg)), fmt_opt_f1(Some(rr_sum)),
                    );
                }
                println!();
            }
        }

        Commands::Ermioni { start, end, aktuell, svg, output, png, whatsapp, bg } => {
            let now = Utc::now();
            let today = now.format("%Y-%m-%d").to_string();

            let want_graph = svg || png || whatsapp.is_some();

            if want_graph {
                // SVG/PNG/WhatsApp pipeline
                let start_date = start.clone().unwrap_or_else(|| {
                    (now - chrono::Duration::days(7)).format("%Y-%m-%d").to_string()
                });
                let end_date = end.clone().unwrap_or_else(|| today.clone());
                let archive_cutoff = (now - chrono::Duration::days(2)).format("%Y-%m-%d").to_string();
                let is_archive = start_date < archive_cutoff && end_date < archive_cutoff;

                let start_fmt = chrono::NaiveDate::parse_from_str(&start_date, "%Y-%m-%d")
                    .map(|d| d.format("%d.%m.%Y").to_string())
                    .unwrap_or_else(|_| start_date.clone());
                let end_fmt = chrono::NaiveDate::parse_from_str(&end_date, "%Y-%m-%d")
                    .map(|d| d.format("%d.%m.%Y").to_string())
                    .unwrap_or_else(|_| end_date.clone());

                println!("\n Ermioni SVG — {} bis {}", start_fmt, end_fmt);
                println!("  Lade Daten Open-Meteo + Marine...");

                let (meteo, marine) = tokio::try_join!(
                    fetch_open_meteo_hourly(&client, &start_date, &end_date, is_archive),
                    fetch_open_meteo_marine(&client, &start_date, &end_date),
                )?;

                let h = meteo.hourly.ok_or("Keine Wetterdaten")?;
                let mh = marine.hourly;
                let ff_v = h.wind_speed_10m.as_ref();
                let fx_v = h.wind_gusts_10m.as_ref();
                let dd_v = h.wind_direction_10m.as_ref();
                let tt_v = h.temperature_2m.as_ref();
                let pr_v = h.pressure_msl.as_ref();
                let wh_v = mh.as_ref().and_then(|m| m.wave_height.as_ref());

                let mut data: Vec<(String, f64, f64, f64, f64, f64, f64)> = Vec::with_capacity(h.time.len());
                for (i, time) in h.time.iter().enumerate() {
                    // Open-Meteo format: "2026-04-17T00:00"
                    let label = if time.len() >= 16 {
                        format!("{}.{}.{} {}", &time[8..10], &time[5..7], &time[0..4], &time[11..16])
                    } else {
                        time.clone()
                    };
                    let ff = ff_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let fx = fx_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let dd = dd_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let tt = tt_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let pr = pr_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let wh = wh_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    data.push((label, ff, fx, dd, tt, wh, pr));
                }

                if data.is_empty() {
                    println!("  Keine Daten gefunden.");
                    return Ok(());
                }

                let output_path = output.unwrap_or_else(|| {
                    format!("svg/ermioni_{}_{}.svg", start_date, end_date)
                });
                if let Some(parent) = std::path::Path::new(&output_path).parent() {
                    std::fs::create_dir_all(parent)?;
                }

                let bg_uri = if let Some(ref p) = bg {
                    println!("  Hintergrundbild: {}", p);
                    Some(prepare_bg_image(p)?)
                } else { None };

                let mut f = std::fs::File::create(&output_path)?;
                svg_report::write_ermioni_svg(&mut f, &start_fmt, &end_fmt, &data, bg_uri.as_deref())?;
                println!("  SVG:   {}", output_path);

                if png {
                    let svg_data = std::fs::read(&output_path)?;
                    let mut opt = resvg::usvg::Options::default();
                    opt.fontdb_mut().load_system_fonts();
                    let tree = resvg::usvg::Tree::from_data(&svg_data, &opt)?;
                    let size = tree.size();
                    let scale = 2.0_f32;
                    let pw = (size.width() * scale) as u32;
                    let ph = (size.height() * scale) as u32;
                    let mut pixmap = resvg::tiny_skia::Pixmap::new(pw, ph)
                        .ok_or("Pixmap-Erstellung fehlgeschlagen")?;
                    pixmap.fill(resvg::tiny_skia::Color::WHITE);
                    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
                    resvg::render(&tree, transform, &mut pixmap.as_mut());
                    let png_path = format!("png/ermioni_{}_{}.png", start_date, end_date);
                    std::fs::create_dir_all("png")?;
                    pixmap.save_png(&png_path)?;
                    println!("  PNG:   {}", png_path);

                    if let Some(ref group_jid) = whatsapp {
                        let abs_png = std::fs::canonicalize(&png_path)?;
                        let script_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("whatsapp");
                        let caption = format!("Ermioni — {} bis {}", start_fmt, end_fmt);
                        println!("  WhatsApp: sende an {}...", group_jid);
                        let node = find_node();
                        let status = std::process::Command::new(node)
                            .args(["send.mjs", group_jid, &abs_png.to_string_lossy(), &caption])
                            .current_dir(&script_dir)
                            .status()?;
                        if status.success() {
                            println!("  WhatsApp: gesendet!");
                        } else {
                            eprintln!("  WhatsApp: Fehler (exit code {:?})", status.code());
                        }
                    }
                } else if whatsapp.is_some() {
                    eprintln!("  --whatsapp benötigt --png");
                }

                println!();
                return Ok(());
            }

            if aktuell {
                let meteo = fetch_open_meteo_current(&client).await?;

                println!("\n Ermioni — aktuelle Messwerte");
                println!("  Quelle: Open-Meteo (37.38°N, 23.25°E)\n");

                if let Some(c) = &meteo.current {
                    println!("  {}", "-".repeat(40));
                    if let Some(v) = c.wind_speed_10m { println!("  {:<20} {:>6.1} km/h", "Wind:", v); }
                    if let Some(v) = c.wind_gusts_10m { println!("  {:<20} {:>6.1} km/h", "Böen:", v); }
                    if let Some(v) = c.wind_direction_10m {
                        println!("  {:<20} {:>6.0}° ({})", "Windrichtung:", v, wind_direction_label(v));
                    }
                    if let Some(v) = c.temperature_2m { println!("  {:<20} {:>6.1} °C", "Temperatur:", v); }
                }

                // Try Poseidon (username/password or client_id/secret)
                let poseidon_creds = std::env::var("POSEIDON_USER")
                    .and_then(|u| std::env::var("POSEIDON_PASS").map(|p| (u, p)))
                    .or_else(|_| {
                        std::env::var("POSEIDON_CLIENT_ID")
                            .and_then(|u| std::env::var("POSEIDON_CLIENT_SECRET").map(|p| (u, p)))
                    });

                if let Ok((user, pass)) = poseidon_creds {
                    match fetch_poseidon_token(&client, &user, &pass).await {
                        Ok(token) => {
                            println!("\n  Poseidon — Login OK!");
                            match fetch_poseidon_platforms(&client, &token).await {
                                Ok(platforms) => {
                                    println!("  Plattformen: {}", platforms);
                                }
                                Err(e) => println!("  Plattformen-Fehler: {}", e),
                            }
                        }
                        Err(e) => println!("\n  Poseidon Token-Fehler: {}", e),
                    }
                } else {
                    println!("\n  Poseidon: POSEIDON_USER / POSEIDON_PASS nicht gesetzt.");
                    println!("  Registrieren: https://auth.poseidon.hcmr.gr/auth/register/");
                }
                println!();

            } else {
                // Date range with hourly data
                let start_date = start.unwrap_or_else(|| {
                    (now - chrono::Duration::days(7)).format("%Y-%m-%d").to_string()
                });
                let end_date = end.unwrap_or(today);

                // Determine if archive API needed
                let is_archive = start_date < (now - chrono::Duration::days(2)).format("%Y-%m-%d").to_string();

                println!("\n Ermioni — Stündliche Werte");
                println!("  Zeitraum: {} bis {}", start_date, end_date);
                println!("  Quelle: Open-Meteo\n");

                let (meteo, marine) = tokio::try_join!(
                    fetch_open_meteo_hourly(&client, &start_date, &end_date, is_archive),
                    fetch_open_meteo_marine(&client, &start_date, &end_date),
                )?;

                if let Some(h) = &meteo.hourly {
                    let ff = h.wind_speed_10m.as_ref();
                    let fx = h.wind_gusts_10m.as_ref();
                    let dd = h.wind_direction_10m.as_ref();
                    let tt = h.temperature_2m.as_ref();
                    let waves = marine.hourly.as_ref();
                    let wh = waves.and_then(|w| w.wave_height.as_ref());

                    println!(
                        "  {:<18} {:>6} {:>6} {:>6} {:>6} {:>6}",
                        "Zeit", "Wind", "Böen", "Ri°", "Temp", "Welle"
                    );
                    println!(
                        "  {:<18} {:>6} {:>6} {:>6} {:>6} {:>6}",
                        "", "km/h", "km/h", "", "°C", "m"
                    );
                    println!("  {}", "-".repeat(55));

                    let mut max_ff = f64::NEG_INFINITY;
                    let mut max_fx = f64::NEG_INFINITY;

                    for (i, time) in h.time.iter().enumerate() {
                        let w = ff.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                        let g = fx.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                        let d = dd.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                        let t = tt.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                        let wave = wh.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);

                        let dir_str = if d.is_nan() { "-".into() } else {
                            format!("{:.0} {}", d, wind_direction_label(d))
                        };

                        // Short time label
                        let label = if time.len() >= 13 { &time[5..13] } else { time };

                        println!(
                            "  {:<18} {:>6} {:>6} {:>6} {:>6} {:>6}",
                            label,
                            fmt_opt_f1(Some(w)), fmt_opt_f1(Some(g)), dir_str,
                            fmt_opt_f1(Some(t)), fmt_opt_f1(Some(wave)),
                        );

                        if !w.is_nan() && w > max_ff { max_ff = w; }
                        if !g.is_nan() && g > max_fx { max_fx = g; }
                    }

                    println!("\n  {}", "-".repeat(55));
                    if max_ff > f64::NEG_INFINITY {
                        println!("  Wind max: {:.1} km/h, Böen max: {:.1} km/h", max_ff, max_fx);
                    }
                    println!("  Datenpunkte: {}", h.time.len());
                } else {
                    println!("  Keine Daten gefunden.");
                }
                println!();
            }
        }

        Commands::Svg { start, end, output, png, whatsapp, bg } => {
            let now = chrono::Local::now();
            let end_date = end.unwrap_or_else(|| now.format("%Y-%m-%d").to_string());
            let start_date = start.unwrap_or_else(|| {
                (now - chrono::Duration::days(5)).format("%Y-%m-%d").to_string()
            });
            let end_date_next = chrono::NaiveDate::parse_from_str(&end_date, "%Y-%m-%d")
                .map(|d| d.succ_opt().unwrap_or(d).format("%Y-%m-%d").to_string())
                .unwrap_or_else(|_| end_date.clone());

            // Format dates as dd.mm.yyyy for display
            let start_fmt = chrono::NaiveDate::parse_from_str(&start_date, "%Y-%m-%d")
                .map(|d| d.format("%d.%m.%Y").to_string())
                .unwrap_or_else(|_| start_date.clone());
            let end_fmt = chrono::NaiveDate::parse_from_str(&end_date, "%Y-%m-%d")
                .map(|d| d.format("%d.%m.%Y").to_string())
                .unwrap_or_else(|_| end_date.clone());

            println!("\n  Zürichsee SVG — {} bis {}", start_fmt, end_fmt);
            println!("  Lade Daten Tiefenbrunnen + Mythenquai...");

            let mut tb_all: Vec<TecdottirMeasurement> = Vec::new();
            let mut mq_all: Vec<TecdottirMeasurement> = Vec::new();

            for (station, dest) in [("tiefenbrunnen", &mut tb_all), ("mythenquai", &mut mq_all)] {
                let mut offset = 0u32;
                loop {
                    let url = format!(
                        "{}/measurements/{}?startDate={}&endDate={}&sort=timestamp_cet%20asc&limit=1000&offset={}",
                        TECDOTTIR_URL, station, start_date, end_date_next, offset
                    );
                    let resp: TecdottirResponse = client.get(&url).send().await?.json().await?;
                    let count = resp.result.len();
                    dest.extend(resp.result);
                    if count < 1000 { break; }
                    offset += 1000;
                    if offset > 50000 { break; }
                }
            }

            let mq_by_time: std::collections::HashMap<String, &TecdottirMeasurement> = mq_all
                .iter()
                .map(|m| {
                    let key = if m.timestamp.len() >= 16 { m.timestamp[..16].to_string() } else { m.timestamp.clone() };
                    (key, m)
                })
                .collect();

            // Build data: (label, water_temp, air_temp, water_level, wind_speed, wind_gust, pressure, wind_dir)
            let mut data: Vec<(String, f64, f64, f64, f64, f64, f64, f64)> = Vec::new();
            for m in &tb_all {
                let ts = if m.timestamp.len() >= 16 { &m.timestamp[..16] } else { &m.timestamp };
                let label = if ts.len() >= 16 {
                    let date_part = &ts[..10];
                    let time_part = &ts[11..16];
                    if let Ok(d) = chrono::NaiveDate::parse_from_str(date_part, "%Y-%m-%d") {
                        format!("{} {}", d.format("%d.%m.%Y"), time_part)
                    } else {
                        ts.to_string()
                    }
                } else {
                    ts.to_string()
                };

                let v = &m.values;
                let wt = v.water_temperature.value.unwrap_or(f64::NAN);
                let at = v.air_temperature.value.unwrap_or(f64::NAN);
                let ws = v.wind_speed_avg_10min.as_ref().and_then(|x| x.value).unwrap_or(f64::NAN);
                let wg = v.wind_gust_max_10min.as_ref().and_then(|x| x.value).unwrap_or(f64::NAN);
                let bp = v.barometric_pressure_qfe.as_ref().and_then(|x| x.value).unwrap_or(f64::NAN);
                let wd = v.wind_direction.as_ref().and_then(|x| x.value).unwrap_or(f64::NAN);
                let time_key = if m.timestamp.len() >= 16 { m.timestamp[..16].to_string() } else { m.timestamp.clone() };
                let wl = mq_by_time.get(&time_key)
                    .and_then(|mq| mq.values.water_level.as_ref())
                    .and_then(|x| x.value)
                    .unwrap_or(f64::NAN);

                data.push((label, wt, at, wl, ws, wg, bp, wd));
            }

            if data.is_empty() {
                println!("  Keine Daten gefunden.");
                return Ok(());
            }

            let output_path = output.unwrap_or_else(|| {
                format!("svg/zurichsee_{}_{}.svg", start_date, end_date)
            });
            if let Some(parent) = std::path::Path::new(&output_path).parent() {
                std::fs::create_dir_all(parent)?;
            }

            let bg_uri = if let Some(ref p) = bg {
                println!("  Hintergrundbild: {}", p);
                Some(prepare_bg_image(p)?)
            } else { None };

            let mut f = std::fs::File::create(&output_path)?;
            svg_report::write_standalone_svg(&mut f, &start_fmt, &end_fmt, &data, bg_uri.as_deref())?;

            println!("  {} Datenpunkte.", data.len());
            println!("  Datei: {}", output_path);

            if png {
                let svg_data = std::fs::read(&output_path)?;
                let mut opt = resvg::usvg::Options::default();
                opt.fontdb_mut().load_system_fonts();
                let tree = resvg::usvg::Tree::from_data(&svg_data, &opt)?;
                let size = tree.size();
                let scale = 2.0_f32; // 2x for retina / sharp text
                let pw = (size.width() * scale) as u32;
                let ph = (size.height() * scale) as u32;
                let mut pixmap = resvg::tiny_skia::Pixmap::new(pw, ph)
                    .ok_or("Pixmap-Erstellung fehlgeschlagen")?;
                pixmap.fill(resvg::tiny_skia::Color::WHITE);
                let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
                resvg::render(&tree, transform, &mut pixmap.as_mut());
                let png_path = format!("png/zurichsee_{}_{}.png", start_date, end_date);
                std::fs::create_dir_all("png")?;
                pixmap.save_png(&png_path)?;
                println!("  PNG:   {}", png_path);

                if let Some(ref group_jid) = whatsapp {
                    let abs_png = std::fs::canonicalize(&png_path)?;
                    let script_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("whatsapp");
                    let caption = format!("Zürichsee — {} bis {}", start_fmt, end_fmt);
                    println!("  WhatsApp: sende an {}...", group_jid);
                    let node = find_node();
                    let status = std::process::Command::new(node)
                        .args(["send.mjs", group_jid, &abs_png.to_string_lossy(), &caption])
                        .current_dir(&script_dir)
                        .status()?;
                    if status.success() {
                        println!("  WhatsApp: gesendet!");
                    } else {
                        eprintln!("  WhatsApp: Fehler (exit code {:?})", status.code());
                    }
                }
            } else if whatsapp.is_some() {
                eprintln!("  --whatsapp benötigt --png");
            }

            println!();
        }

        Commands::Report { start, end, output, svg, silvaplana: silv, neuenburgersee: neuen, urnersee: urner, greifensee: greif, sihlsee: sihl, murtensee: murt, ermioni: erm } => {

            // --- Ermioni report (Open-Meteo based) ---
            if erm {
                println!("  Lade Daten Open-Meteo + Marine ({} bis {})...", start, end);

                let is_archive = start < (Utc::now() - chrono::Duration::days(2)).format("%Y-%m-%d").to_string();

                let (meteo, marine) = tokio::try_join!(
                    fetch_open_meteo_hourly(&client, &start, &end, is_archive),
                    fetch_open_meteo_marine(&client, &start, &end),
                )?;

                let h = meteo.hourly.ok_or("Keine Wetterdaten")?;
                let mh = marine.hourly;

                // Build JSON rows: [label, ff, fx, dd, tt, rh, pressure, wave_h, wave_dir, wave_period]
                let mut json_rows: Vec<String> = Vec::new();
                let mut max_ff = f64::NEG_INFINITY;
                let mut max_ff_time = String::new();
                let mut max_fx = f64::NEG_INFINITY;
                let mut max_fx_time = String::new();
                let mut min_tt = f64::INFINITY;
                let mut min_tt_time = String::new();
                let mut max_tt = f64::NEG_INFINITY;
                let mut max_tt_time = String::new();
                let mut max_wh = f64::NEG_INFINITY;
                let mut max_wh_time = String::new();

                let ff_v = h.wind_speed_10m.as_ref();
                let fx_v = h.wind_gusts_10m.as_ref();
                let dd_v = h.wind_direction_10m.as_ref();
                let tt_v = h.temperature_2m.as_ref();
                let rh_v = h.relative_humidity_2m.as_ref();
                let pr_v = h.pressure_msl.as_ref();
                let wh_v = mh.as_ref().and_then(|m| m.wave_height.as_ref());
                let wd_v = mh.as_ref().and_then(|m| m.wind_wave_direction.as_ref());
                let wp_v = mh.as_ref().and_then(|m| m.wind_wave_period.as_ref());

                for (i, time) in h.time.iter().enumerate() {
                    let label = if time.len() >= 13 {
                        let d = &time[8..10];
                        let m = &time[5..7];
                        let t = &time[11..13];
                        format!("{}.{}. {}:00", d.trim_start_matches('0'), m.trim_start_matches('0'), t)
                    } else {
                        time.clone()
                    };

                    let ff = ff_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let fx = fx_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let dd = dd_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let tt = tt_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let rh = rh_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let pr = pr_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let wh = wh_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let wdir = wd_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);
                    let wp = wp_v.and_then(|v| v.get(i).copied().flatten()).unwrap_or(f64::NAN);

                    fn jv(v: f64) -> String { if v.is_nan() { "null".into() } else { format!("{}", v) } }

                    json_rows.push(format!(
                        "[\"{}\",{},{},{},{},{},{},{},{},{}]",
                        label, jv(ff), jv(fx), jv(dd), jv(tt), jv(rh), jv(pr), jv(wh), jv(wdir), jv(wp)
                    ));

                    if !ff.is_nan() && ff > max_ff { max_ff = ff; max_ff_time = label.clone(); }
                    if !fx.is_nan() && fx > max_fx { max_fx = fx; max_fx_time = label.clone(); }
                    if !tt.is_nan() && tt < min_tt { min_tt = tt; min_tt_time = label.clone(); }
                    if !tt.is_nan() && tt > max_tt { max_tt = tt; max_tt_time = label.clone(); }
                    if !wh.is_nan() && wh > max_wh { max_wh = wh; max_wh_time = label.clone(); }
                }

                if json_rows.is_empty() {
                    println!("  Keine Daten gefunden.");
                    return Ok(());
                }

                let output_path = output.unwrap_or_else(|| {
                    format!("html/ermioni_{}_{}.html", start, end)
                });
                if let Some(parent) = std::path::Path::new(&output_path).parent() {
                    std::fs::create_dir_all(parent)?;
                }

                let chartjs = include_str!("chartjs.min.js");
                let mut f = std::fs::File::create(&output_path)?;

                write!(f, r#"<!DOCTYPE html>
<html lang="de">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>Ermioni — {start} bis {end}</title>
<script>
{chartjs}
</script>
<style>
  :root {{ --bg: #f8f9fa; --card: #fff; --text: #212529; --muted: #6c757d; --border: #dee2e6; --blue: #0d6efd; --red: #dc3545; --green: #198754; --cyan: #0dcaf0; --orange: #fd7e14; --purple: #6f42c1; }}
  * {{ margin: 0; padding: 0; box-sizing: border-box; }}
  body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; background: var(--bg); color: var(--text); line-height: 1.6; padding: 1rem; }}
  .container {{ max-width: 1400px; margin: 0 auto; }}
  h1 {{ font-size: 1.5rem; margin-bottom: 0.25rem; }}
  .subtitle {{ color: var(--muted); margin-bottom: 0.5rem; font-size: 0.9rem; }}
  .sources {{ color: var(--muted); margin-bottom: 1rem; font-size: 0.8rem; background: var(--card); border: 1px solid var(--border); border-radius: 8px; padding: 0.5rem 1rem; }}
  .sources strong {{ color: var(--text); }}
  .sources a {{ color: var(--blue); }}
  .stats {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 0.75rem; margin-bottom: 1.5rem; }}
  .stat {{ background: var(--card); border: 1px solid var(--border); border-radius: 8px; padding: 0.75rem 1rem; }}
  .stat .label {{ font-size: 0.7rem; color: var(--muted); text-transform: uppercase; letter-spacing: 0.05em; }}
  .stat .value {{ font-size: 1.4rem; font-weight: 700; }}
  .stat .unit {{ font-size: 0.8rem; color: var(--muted); }}
  .chart-card {{ background: var(--card); border: 1px solid var(--border); border-radius: 8px; padding: 1rem; margin-bottom: 1rem; }}
  .chart-card h2 {{ font-size: 1rem; margin-bottom: 0.75rem; }}
  .chart-card .src-note {{ font-size: 0.7rem; color: var(--muted); margin-bottom: 0.5rem; }}
  .chart-wrap {{ position: relative; height: 300px; }}
  .charts-grid {{ display: grid; grid-template-columns: 1fr 1fr; gap: 1rem; }}
  @media (max-width: 900px) {{ .charts-grid {{ grid-template-columns: 1fr; }} }}
  table {{ width: 100%; border-collapse: collapse; font-size: 0.75rem; font-variant-numeric: tabular-nums; }}
  th, td {{ padding: 3px 6px; text-align: right; border-bottom: 1px solid var(--border); white-space: nowrap; }}
  th {{ background: var(--bg); position: sticky; top: 0; font-weight: 600; z-index: 1; }}
  td:first-child, th:first-child {{ text-align: left; }}
  .table-wrap {{ max-height: 600px; overflow: auto; border: 1px solid var(--border); border-radius: 8px; }}
  .day-header {{ background: #e9ecef; font-weight: 700; }}
  footer {{ margin-top: 2rem; padding-top: 1rem; border-top: 1px solid var(--border); font-size: 0.75rem; color: var(--muted); }}
</style>
</head>
<body>
<div class="container">

<h1>Ermioni — Argolischer Golf</h1>
<p class="subtitle">{start} bis {end}</p>
<div class="sources">
  <strong>Open-Meteo:</strong> Wind, Temperatur, Feuchtigkeit, Luftdruck (Modell-Daten für 37.38°N, 23.25°E)<br>
  <strong>Open-Meteo Marine:</strong> Wellenhöhe, Wellenrichtung, Wellenperiode
</div>
<div class="sources">
  <strong>Messstationen:</strong><br>
  <a href="https://maps.google.com/?q=37.38,23.25" target="_blank" rel="noopener">Ermioni — Modell-Gitterpunkt (Open-Meteo)</a><br>
  <a href="https://maps.google.com/?q=37.611,23.564" target="_blank" rel="noopener">Saronikos-Boje (Poseidon/HCMR) — ~30 km NE</a>
</div>

<div class="sources">
  <strong>Webcams:</strong><br>
  <a href="https://www.webcamgreece.com/webcam-hydra-live.html" target="_blank" rel="noopener">Hydra Live (Argolischer Golf)</a><br>
  <a href="https://city-webcams.com/live?streaming=greece-v&amp;webcam=Ermioni" target="_blank" rel="noopener">Ermioni Webcam</a>
</div>

<div class="stats">
  <div class="stat"><div class="label">Wind Max</div><div class="value" style="color:var(--green)">{max_ff:.1} <span class="unit">km/h</span></div><div class="label">{max_ff_time}</div></div>
  <div class="stat"><div class="label">Böen Max</div><div class="value" style="color:var(--orange)">{max_fx:.1} <span class="unit">km/h</span></div><div class="label">{max_fx_time}</div></div>
  <div class="stat"><div class="label">Temp Min</div><div class="value" style="color:var(--blue)">{min_tt:.1} <span class="unit">&deg;C</span></div><div class="label">{min_tt_time}</div></div>
  <div class="stat"><div class="label">Temp Max</div><div class="value" style="color:var(--red)">{max_tt:.1} <span class="unit">&deg;C</span></div><div class="label">{max_tt_time}</div></div>
  <div class="stat"><div class="label">Welle Max</div><div class="value" style="color:var(--cyan)">{max_wh:.1} <span class="unit">m</span></div><div class="label">{max_wh_time}</div></div>
</div>

<div class="chart-card">
  <h2>Wind &amp; Böen</h2>
  <div class="chart-wrap"><canvas id="chartWind"></canvas></div>
</div>

<div class="charts-grid">
  <div class="chart-card"><h2>Windrichtung</h2><div class="chart-wrap"><canvas id="chartWindDir"></canvas></div></div>
  <div class="chart-card"><h2>Temperatur</h2><div class="chart-wrap"><canvas id="chartTemp"></canvas></div></div>
</div>

<div class="charts-grid">
  <div class="chart-card"><h2>Wellenhöhe</h2><div class="chart-wrap"><canvas id="chartWave"></canvas></div></div>
  <div class="chart-card"><h2>Luftdruck &amp; Feuchtigkeit</h2><div class="chart-wrap"><canvas id="chartPressure"></canvas></div></div>
</div>

<div class="chart-card">
  <h2>Alle Messwerte — {count} Datenpunkte</h2>
  <div class="table-wrap">
    <table><thead><tr>
      <th>Zeit</th><th>Wind km/h</th><th>Böen km/h</th><th>Richtung</th><th>Temp &deg;C</th>
      <th>Feuchte %</th><th>Druck hPa</th><th>Welle m</th><th>Wellen-Ri</th><th>Periode s</th>
    </tr></thead><tbody id="tableBody"></tbody></table>
  </div>
</div>

<footer>Open-Meteo (open-meteo.com) + Poseidon/HCMR (Saronikos-Boje) &middot; Generiert mit <strong>pegelstand</strong> CLI v{version}</footer>
</div>

<script>
const data = [
{json_data}
];
const labels = data.map(d => d[0]);
const wind = data.map(d => d[1]);
const gusts = data.map(d => d[2]);
const windDir = data.map(d => d[3]);
const temp = data.map(d => d[4]);
const humidity = data.map(d => d[5]);
const pressure = data.map(d => d[6]);
const waveH = data.map(d => d[7]);
const waveDir = data.map(d => d[8]);
const wavePer = data.map(d => d[9]);

function dirLabel(deg) {{
  if (deg === null) return '-';
  const dirs = ['N','NO','O','SO','S','SW','W','NW'];
  return dirs[Math.round(((deg % 360) + 360) % 360 / 45) % 8];
}}

const co = {{
  responsive: true, maintainAspectRatio: false,
  interaction: {{ mode: 'index', intersect: false }},
  plugins: {{ legend: {{ position: 'top', labels: {{ usePointStyle: true, boxWidth: 8, font: {{ size: 11 }} }} }} }},
  scales: {{ x: {{ ticks: {{ maxTicksLimit: 20, maxRotation: 45, font: {{ size: 10 }} }} }} }},
  elements: {{ point: {{ radius: 0 }}, line: {{ borderWidth: 1.5 }} }},
}};

new Chart(document.getElementById('chartWind'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Wind', data: wind, borderColor: '#198754', fill: false }},
    {{ label: 'Böen', data: gusts, borderColor: '#fd7e14', backgroundColor: 'rgba(253,126,20,0.1)', fill: true }},
  ] }}, options: {{ ...co, scales: {{ ...co.scales, y: {{ title: {{ display: true, text: 'km/h' }} }} }} }}
}});

new Chart(document.getElementById('chartWindDir'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Windrichtung', data: windDir, borderColor: '#6f42c1', fill: false, pointRadius: 2, pointBackgroundColor: '#6f42c1', showLine: false }},
  ] }}, options: {{ ...co, elements: {{ point: {{ radius: 2 }}, line: {{ borderWidth: 0 }} }},
    scales: {{ ...co.scales, y: {{ min: 0, max: 360, title: {{ display: true, text: 'Grad' }},
      ticks: {{ stepSize: 45, callback: function(v) {{ const d = {{0:'N',45:'NO',90:'O',135:'SO',180:'S',225:'SW',270:'W',315:'NW',360:'N'}}; return d[v] || v+'°'; }} }} }} }} }}
}});

new Chart(document.getElementById('chartTemp'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Temperatur', data: temp, borderColor: '#dc3545', fill: false }},
  ] }}, options: {{ ...co, scales: {{ ...co.scales, y: {{ title: {{ display: true, text: '°C' }} }} }} }}
}});

new Chart(document.getElementById('chartWave'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Wellenhöhe', data: waveH, borderColor: '#0dcaf0', backgroundColor: 'rgba(13,202,240,0.1)', fill: true }},
  ] }}, options: {{ ...co, scales: {{ ...co.scales, y: {{ title: {{ display: true, text: 'm' }}, min: 0 }} }} }}
}});

new Chart(document.getElementById('chartPressure'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Luftdruck', data: pressure, borderColor: '#6f42c1', yAxisID: 'y', fill: false }},
    {{ label: 'Feuchtigkeit', data: humidity, borderColor: '#0dcaf0', yAxisID: 'y1', fill: false, borderDash: [4,4] }},
  ] }}, options: {{ ...co, scales: {{ ...co.scales, y: {{ position: 'left', title: {{ display: true, text: 'hPa' }} }}, y1: {{ position: 'right', title: {{ display: true, text: '%' }}, grid: {{ drawOnChartArea: false }} }} }} }}
}});

const tbody = document.getElementById('tableBody');
let lastDay = '';
const fmt = (v, d) => v === null ? '-' : d === 0 ? Math.round(v).toString() : v.toFixed(d);
data.forEach(d => {{
  const day = d[0].split(' ')[0];
  if (day !== lastDay) {{
    const tr = document.createElement('tr');
    tr.className = 'day-header';
    tr.innerHTML = '<td colspan="10">' + day + '</td>';
    tbody.appendChild(tr);
    lastDay = day;
  }}
  const tr = document.createElement('tr');
  const dirStr = d[3] !== null ? Math.round(d[3]) + '° ' + dirLabel(d[3]) : '-';
  const wdirStr = d[8] !== null ? Math.round(d[8]) + '° ' + dirLabel(d[8]) : '-';
  tr.innerHTML = '<td>' + d[0].split(' ')[1] + '</td>'
    + '<td>' + fmt(d[1],1) + '</td><td>' + fmt(d[2],1) + '</td><td>' + dirStr + '</td>'
    + '<td>' + fmt(d[4],1) + '</td><td>' + fmt(d[5],0) + '</td><td>' + fmt(d[6],0) + '</td>'
    + '<td>' + fmt(d[7],1) + '</td><td>' + wdirStr + '</td><td>' + fmt(d[9],1) + '</td>';
  tbody.appendChild(tr);
}});
</script>
</body>
</html>"#,
                    start = start, end = end, chartjs = chartjs,
                    max_ff = max_ff, max_ff_time = max_ff_time,
                    max_fx = max_fx, max_fx_time = max_fx_time,
                    min_tt = min_tt, min_tt_time = min_tt_time,
                    max_tt = max_tt, max_tt_time = max_tt_time,
                    max_wh = max_wh, max_wh_time = max_wh_time,
                    count = json_rows.len(), version = APP_VERSION,
                    json_data = json_rows.join(",\n"),
                )?;

                println!("  {} Datenpunkte geschrieben.", json_rows.len());
                println!("  Datei: {}", output_path);
                return Ok(());
            }

            // Determine lake-specific report config
            struct LakeConfig {
                name: &'static str,
                smn_station: &'static str,
                smn_desc: &'static str,
                smn_lat: f64,
                smn_lon: f64,
                bafu_id: &'static str,
                bafu_desc: &'static str,
                bafu_lat: f64,
                bafu_lon: f64,
                webcams: &'static [(&'static str, &'static str)], // (label, url)
            }

            let lake_config: Option<LakeConfig> = if silv {
                Some(LakeConfig {
                    name: "Silvaplana", smn_station: "SIA",
                    smn_desc: "Segl-Maria, 1823 m ü.M., ~3 km vom Silvaplanersee",
                    smn_lat: 46.4323, smn_lon: 9.7623,
                    bafu_id: "2073", bafu_desc: "Silvaplanersee",
                    bafu_lat: 46.4601, bafu_lon: 9.8024,
                    webcams: &[
                        ("Kitespot Webcam", "https://www.kitesailing.ch/en/spot/webcam"),
                        ("Skyline Surfcenter", "https://www.skylinewebcams.com/en/webcam/schweiz/graubunden/silvaplana/silvaplana-surfcenter.html"),
                        ("Roundshot Sils", "https://sils.roundshot.com/"),
                    ],
                })
            } else if neuen {
                Some(LakeConfig {
                    name: "Neuenburgersee", smn_station: "PAY",
                    smn_desc: "Payerne, 491 m ü.M., ~10 km vom Neuenburgersee",
                    smn_lat: 46.8116, smn_lon: 6.9425,
                    bafu_id: "2154", bafu_desc: "Lac de Neuchâtel (Grandson)",
                    bafu_lat: 46.8058, bafu_lon: 6.6424,
                    webcams: &[
                        ("Roundshot Lac de Neuchâtel", "https://lacdeneuchatel.roundshot.com/"),
                        ("Roundshot Neuchâtel", "https://neuchatel.roundshot.com/"),
                    ],
                })
            } else if urner {
                Some(LakeConfig {
                    name: "Urnersee", smn_station: "ALT",
                    smn_desc: "Altdorf, 449 m ü.M., direkt am Urnersee",
                    smn_lat: 46.8871, smn_lon: 8.6219,
                    bafu_id: "2025", bafu_desc: "Vierwaldstättersee (Brunnen)",
                    bafu_lat: 46.9935, bafu_lon: 8.6038,
                    webcams: &[
                        ("Foto-Webcam Brunnen", "https://www.foto-webcam.eu/webcam/brunnen/"),
                        ("Roundshot SGV", "https://sgv.roundshot.com/"),
                        ("Roundshot Morschach", "https://shp.roundshot.com/"),
                    ],
                })
            } else if greif {
                Some(LakeConfig {
                    name: "Greifensee", smn_station: "PFA",
                    smn_desc: "Pfaffikon ZH, 537 m ü.M., ~8 km östlich",
                    smn_lat: 47.3768, smn_lon: 8.7549,
                    bafu_id: "2082", bafu_desc: "Greifensee",
                    bafu_lat: 47.3652, bafu_lon: 8.6735,
                    webcams: &[
                        ("Greifenseewetter.ch", "https://greifenseewetter.ch/webcam2.htm"),
                    ],
                })
            } else if murt {
                Some(LakeConfig {
                    name: "Murtensee", smn_station: "PAY",
                    smn_desc: "Payerne, 491 m ü.M., ~10 km vom Murtensee",
                    smn_lat: 46.8116, smn_lon: 6.9425,
                    bafu_id: "2004", bafu_desc: "Murtensee (Murten)",
                    bafu_lat: 46.9308, bafu_lon: 7.1169,
                    webcams: &[
                        ("Roundshot Murten", "https://murten.roundshot.com/"),
                    ],
                })
            } else if sihl {
                Some(LakeConfig {
                    name: "Sihlsee", smn_station: "EIN",
                    smn_desc: "Einsiedeln, 910 m ü.M., ~1.8 km vom Sihlsee",
                    smn_lat: 47.1330, smn_lon: 8.7566,
                    bafu_id: "2609", bafu_desc: "Alp (Einsiedeln, Zufluss)",
                    bafu_lat: 47.1508, bafu_lon: 8.7393,
                    webcams: &[
                        ("Segelclub Sihlsee", "https://wetter.segelclub-sihlsee.ch/scsws/wetter/webcam.html"),
                        ("Bergfex Willerzell", "https://www.bergfex.ch/sommer/einsiedeln-ybrig-zuerichsee/webcams/c25544/"),
                    ],
                })
            } else {
                None
            };

            if let Some(lc) = lake_config {
            let (lake_name, smn_station, smn_desc, bafu_id, bafu_desc) =
                (lc.name, lc.smn_station, lc.smn_desc, lc.bafu_id, lc.bafu_desc);
                println!("  Lade Daten {} (MeteoSwiss) + BAFU {} ({} bis {})...", smn_station, bafu_id, start, end);

                // Try daterange API first, fall back to InfluxDB for older data
                let smn = fetch_smn_daterange(&client, smn_station, &start, &end).await?;

                let mut by_ts: std::collections::BTreeMap<i64, HashMap<String, f64>> = std::collections::BTreeMap::new();

                if !smn.is_empty() {
                    println!("  {} Messwerte via SMN API.", smn.len());
                    for m in &smn {
                        by_ts.entry(m.timestamp).or_default().insert(m.par.clone(), m.val);
                    }
                } else {
                    // InfluxDB fallback — aggregate hourly for long ranges
                    println!("  SMN API leer, lade via InfluxDB (stündlich aggregiert)...");

                    let _fields = ["ff", "fx", "dd", "tt", "td", "rh", "qfe", "rr", "ss", "rad"];
                    let flux = format!(
                        r#"from(bucket: "existenzApi")
    |> range(start: {start}T00:00:00Z, stop: {end}T23:59:59Z)
    |> filter(fn: (r) => r["_measurement"] == "smn")
    |> filter(fn: (r) => r["loc"] == "{smn_station}")
    |> filter(fn: (r) => r["_field"] == "ff" or r["_field"] == "fx" or r["_field"] == "dd" or r["_field"] == "tt" or r["_field"] == "td" or r["_field"] == "rh" or r["_field"] == "qfe" or r["_field"] == "rr" or r["_field"] == "ss" or r["_field"] == "rad")
    |> aggregateWindow(every: 1h, fn: mean, createEmpty: false)
    |> yield(name: "hourly")"#,
                        start = start, end = end,
                    );

                    let url = format!("{}/api/v2/query?org={}", INFLUX_URL, INFLUX_ORG);
                    let resp = client
                        .post(&url)
                        .header("Authorization", format!("Token {}", INFLUX_TOKEN))
                        .header("Content-Type", "application/vnd.flux")
                        .header("Accept", "application/csv")
                        .body(flux)
                        .send()
                        .await?;

                    let status = resp.status();
                    let body = resp.text().await?;
                    if !status.is_success() {
                        return Err(format!("InfluxDB Fehler ({}): {}", status, &body[..200.min(body.len())]).into());
                    }

                    let mut rdr = csv::Reader::from_reader(body.as_bytes());
                    let headers = rdr.headers()?.clone();
                    let time_idx = headers.iter().position(|h| h == "_time");
                    let value_idx = headers.iter().position(|h| h == "_value");
                    let field_idx = headers.iter().position(|h| h == "_field");

                    if let (Some(ti), Some(vi), Some(fi)) = (time_idx, value_idx, field_idx) {
                        for result in rdr.records() {
                            let record = result?;
                            if let (Some(time_str), Some(val_str), Some(field)) = (record.get(ti), record.get(vi), record.get(fi)) {
                                if let Ok(val) = val_str.parse::<f64>() {
                                    if let Ok(dt) = time_str.parse::<DateTime<Utc>>() {
                                        let ts = dt.timestamp();
                                        by_ts.entry(ts).or_default().insert(field.to_string(), val);
                                    }
                                }
                            }
                        }
                    }

                    println!("  {} Stunden-Datenpunkte via InfluxDB.", by_ts.len());
                }

                if by_ts.is_empty() {
                    println!("  Keine Daten gefunden.");
                    return Ok(());
                }

                // Build JSON rows: [label, ff, fx, dd, tt, td, rh, qfe, rr, ss, rad]
                let mut json_rows: Vec<String> = Vec::new();
                let mut max_ff = f64::NEG_INFINITY;
                let mut max_ff_time = String::new();
                let mut max_fx = f64::NEG_INFINITY;
                let mut max_fx_time = String::new();
                let mut min_tt = f64::INFINITY;
                let mut min_tt_time = String::new();
                let mut max_tt = f64::NEG_INFINITY;
                let mut max_tt_time = String::new();

                for (ts, vals) in &by_ts {
                    let dt = DateTime::from_timestamp(*ts, 0).unwrap_or(DateTime::<Utc>::MIN_UTC);
                    let label = dt.format("%-d.%-m. %H:%M").to_string();

                    let ff = vals.get("ff").copied().unwrap_or(f64::NAN);
                    let fx = vals.get("fx").copied().unwrap_or(f64::NAN);
                    let dd = vals.get("dd").copied().unwrap_or(f64::NAN);
                    let tt = vals.get("tt").copied().unwrap_or(f64::NAN);
                    let td = vals.get("td").copied().unwrap_or(f64::NAN);
                    let rh = vals.get("rh").copied().unwrap_or(f64::NAN);
                    let qfe = vals.get("qfe").copied().unwrap_or(f64::NAN);
                    let rr = vals.get("rr").copied().unwrap_or(f64::NAN);
                    let ss = vals.get("ss").copied().unwrap_or(f64::NAN);
                    let rad = vals.get("rad").copied().unwrap_or(f64::NAN);

                    fn jv(v: f64) -> String {
                        if v.is_nan() { "null".into() } else { format!("{}", v) }
                    }

                    json_rows.push(format!(
                        "[\"{}\",{},{},{},{},{},{},{},{},{},{}]",
                        label, jv(ff), jv(fx), jv(dd), jv(tt), jv(td), jv(rh), jv(qfe), jv(rr), jv(ss), jv(rad)
                    ));

                    if !ff.is_nan() && ff > max_ff { max_ff = ff; max_ff_time = label.clone(); }
                    if !fx.is_nan() && fx > max_fx { max_fx = fx; max_fx_time = label.clone(); }
                    if !tt.is_nan() && tt < min_tt { min_tt = tt; min_tt_time = label.clone(); }
                    if !tt.is_nan() && tt > max_tt { max_tt = tt; max_tt_time = label.clone(); }
                }

                let output_path = output.unwrap_or_else(|| {
                    format!("html/{}_{}_{}.html", lake_name.to_lowercase(), start, end)
                });
                if let Some(parent) = std::path::Path::new(&output_path).parent() {
                    std::fs::create_dir_all(parent)?;
                }

                let chartjs = include_str!("chartjs.min.js");
                let mut f = std::fs::File::create(&output_path)?;

                write!(f, r#"<!DOCTYPE html>
<html lang="de">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>{lake_name} — {start} bis {end}</title>
<script>
{chartjs}
</script>
<style>
  :root {{ --bg: #f8f9fa; --card: #fff; --text: #212529; --muted: #6c757d; --border: #dee2e6; --blue: #0d6efd; --red: #dc3545; --green: #198754; --cyan: #0dcaf0; --orange: #fd7e14; --purple: #6f42c1; }}
  * {{ margin: 0; padding: 0; box-sizing: border-box; }}
  body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; background: var(--bg); color: var(--text); line-height: 1.6; padding: 1rem; }}
  .container {{ max-width: 1400px; margin: 0 auto; }}
  h1 {{ font-size: 1.5rem; margin-bottom: 0.25rem; }}
  .subtitle {{ color: var(--muted); margin-bottom: 0.5rem; font-size: 0.9rem; }}
  .sources {{ color: var(--muted); margin-bottom: 1.5rem; font-size: 0.8rem; background: var(--card); border: 1px solid var(--border); border-radius: 8px; padding: 0.5rem 1rem; }}
  .sources strong {{ color: var(--text); }}
  .stats {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 0.75rem; margin-bottom: 1.5rem; }}
  .stat {{ background: var(--card); border: 1px solid var(--border); border-radius: 8px; padding: 0.75rem 1rem; }}
  .stat .label {{ font-size: 0.7rem; color: var(--muted); text-transform: uppercase; letter-spacing: 0.05em; }}
  .stat .value {{ font-size: 1.4rem; font-weight: 700; }}
  .stat .unit {{ font-size: 0.8rem; color: var(--muted); }}
  .chart-card {{ background: var(--card); border: 1px solid var(--border); border-radius: 8px; padding: 1rem; margin-bottom: 1rem; }}
  .chart-card h2 {{ font-size: 1rem; margin-bottom: 0.75rem; }}
  .chart-card .src-note {{ font-size: 0.7rem; color: var(--muted); margin-bottom: 0.5rem; }}
  .chart-wrap {{ position: relative; height: 300px; }}
  .charts-grid {{ display: grid; grid-template-columns: 1fr 1fr; gap: 1rem; }}
  @media (max-width: 900px) {{ .charts-grid {{ grid-template-columns: 1fr; }} }}
  table {{ width: 100%; border-collapse: collapse; font-size: 0.75rem; font-variant-numeric: tabular-nums; }}
  th, td {{ padding: 3px 6px; text-align: right; border-bottom: 1px solid var(--border); white-space: nowrap; }}
  th {{ background: var(--bg); position: sticky; top: 0; font-weight: 600; z-index: 1; }}
  td:first-child, th:first-child {{ text-align: left; }}
  .table-wrap {{ max-height: 600px; overflow: auto; border: 1px solid var(--border); border-radius: 8px; }}
  .day-header {{ background: #e9ecef; font-weight: 700; }}
  footer {{ margin-top: 2rem; padding-top: 1rem; border-top: 1px solid var(--border); font-size: 0.75rem; color: var(--muted); }}
</style>
</head>
<body>
<div class="container">

<h1>{lake_name} — {bafu_desc}</h1>
<p class="subtitle">{start} bis {end}</p>
<div class="sources">
  <strong>MeteoSwiss {smn_station}</strong> ({smn_desc}): Wind, Temperatur, Feuchtigkeit, Druck, Niederschlag, Sonne, Strahlung
</div>

<div class="sources">
  <strong>Messstationen:</strong><br>
  <a href="https://maps.google.com/?q={smn_lat},{smn_lon}" target="_blank" rel="noopener">MeteoSwiss {smn_station} — {smn_desc}</a><br>
  <a href="https://maps.google.com/?q={bafu_lat},{bafu_lon}" target="_blank" rel="noopener">BAFU {bafu_id} — Pegel {bafu_desc}</a>
</div>
{webcams_html}
<div class="stats">
  <div class="stat"><div class="label">Wind Max</div><div class="value" style="color:var(--green)">{max_ff:.1} <span class="unit">km/h</span></div><div class="label">{max_ff_time}</div></div>
  <div class="stat"><div class="label">Böen Max</div><div class="value" style="color:var(--orange)">{max_fx:.1} <span class="unit">km/h</span></div><div class="label">{max_fx_time}</div></div>
  <div class="stat"><div class="label">Temp Min</div><div class="value" style="color:var(--blue)">{min_tt:.1} <span class="unit">&deg;C</span></div><div class="label">{min_tt_time}</div></div>
  <div class="stat"><div class="label">Temp Max</div><div class="value" style="color:var(--red)">{max_tt:.1} <span class="unit">&deg;C</span></div><div class="label">{max_tt_time}</div></div>
</div>

<div class="chart-card">
  <h2>Wind &amp; Böen</h2>
  <div class="src-note">MeteoSwiss {smn_station}</div>
  <div class="chart-wrap"><canvas id="chartWind"></canvas></div>
</div>

<div class="charts-grid">
  <div class="chart-card"><h2>Windrichtung</h2><div class="src-note">{smn_station}</div><div class="chart-wrap"><canvas id="chartWindDir"></canvas></div></div>
  <div class="chart-card"><h2>Temperatur &amp; Taupunkt</h2><div class="src-note">{smn_station}</div><div class="chart-wrap"><canvas id="chartTemp"></canvas></div></div>
</div>

<div class="charts-grid">
  <div class="chart-card"><h2>Luftdruck &amp; Feuchtigkeit</h2><div class="src-note">{smn_station}</div><div class="chart-wrap"><canvas id="chartPressure"></canvas></div></div>
  <div class="chart-card"><h2>Sonnenstrahlung</h2><div class="src-note">{smn_station}</div><div class="chart-wrap"><canvas id="chartRad"></canvas></div></div>
</div>

<div class="chart-card">
  <h2>Alle Messwerte — {count} Datenpunkte</h2>
  <div class="table-wrap">
    <table><thead><tr>
      <th>Zeit</th><th>Wind km/h</th><th>Böen km/h</th><th>Richtung</th><th>Temp &deg;C</th>
      <th>Taupkt &deg;C</th><th>Feuchte %</th><th>Druck hPa</th><th>Regen mm</th><th>Sonne min</th><th>Strahl. W/m&sup2;</th>
    </tr></thead><tbody id="tableBody"></tbody></table>
  </div>
</div>

<footer>MeteoSwiss {smn_station} ({smn_desc}) &middot; Generiert mit <strong>pegelstand</strong> CLI v{version}</footer>
</div>

<script>
// [label, ff, fx, dd, tt, td, rh, qfe, rr, ss, rad]
const data = [
{json_data}
];
"#,
                    start = start, end = end, chartjs = chartjs,
                    lake_name = lake_name, bafu_desc = bafu_desc,
                    smn_station = smn_station, smn_desc = smn_desc,
                    smn_lat = lc.smn_lat, smn_lon = lc.smn_lon,
                    bafu_lat = lc.bafu_lat, bafu_lon = lc.bafu_lon,
                    webcams_html = if lc.webcams.is_empty() { String::new() } else {
                        let mut wh = String::from("<div class=\"sources\">\n  <strong>Webcams:</strong><br>\n");
                        for (label, url) in lc.webcams {
                            wh.push_str(&format!("  <a href=\"{}\" target=\"_blank\" rel=\"noopener\">{}</a><br>\n", url, label));
                        }
                        wh.push_str("</div>\n");
                        wh
                    },
                    max_ff = max_ff, max_ff_time = max_ff_time,
                    max_fx = max_fx, max_fx_time = max_fx_time,
                    min_tt = min_tt, min_tt_time = min_tt_time,
                    max_tt = max_tt, max_tt_time = max_tt_time,
                    count = json_rows.len(), version = APP_VERSION,
                    json_data = json_rows.join(",\n"),
                )?;

                write!(f, r#"
const labels = data.map(d => d[0]);
const wind = data.map(d => d[1]);
const gusts = data.map(d => d[2]);
const windDir = data.map(d => d[3]);
const temp = data.map(d => d[4]);
const dewpt = data.map(d => d[5]);
const humidity = data.map(d => d[6]);
const pressure = data.map(d => d[7]);
const precip = data.map(d => d[8]);
const sun = data.map(d => d[9]);
const radiation = data.map(d => d[10]);

function dirLabel(deg) {{
  if (deg === null) return '-';
  const dirs = ['N','NO','O','SO','S','SW','W','NW'];
  return dirs[Math.round(((deg % 360) + 360) % 360 / 45) % 8];
}}

const co = {{
  responsive: true, maintainAspectRatio: false,
  interaction: {{ mode: 'index', intersect: false }},
  plugins: {{ legend: {{ position: 'top', labels: {{ usePointStyle: true, boxWidth: 8, font: {{ size: 11 }} }} }} }},
  scales: {{ x: {{ ticks: {{ maxTicksLimit: 20, maxRotation: 45, font: {{ size: 10 }} }} }} }},
  elements: {{ point: {{ radius: 0 }}, line: {{ borderWidth: 1.5 }} }},
}};

new Chart(document.getElementById('chartWind'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Wind', data: wind, borderColor: '#198754', fill: false }},
    {{ label: 'Böen', data: gusts, borderColor: '#fd7e14', backgroundColor: 'rgba(253,126,20,0.1)', fill: true }},
  ] }}, options: {{ ...co, scales: {{ ...co.scales, y: {{ title: {{ display: true, text: 'km/h' }} }} }} }}
}});

new Chart(document.getElementById('chartWindDir'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Windrichtung', data: windDir, borderColor: '#6f42c1', fill: false, pointRadius: 2, pointBackgroundColor: '#6f42c1', showLine: false }},
  ] }}, options: {{ ...co, elements: {{ point: {{ radius: 2 }}, line: {{ borderWidth: 0 }} }},
    scales: {{ ...co.scales, y: {{ min: 0, max: 360, title: {{ display: true, text: 'Grad' }},
      ticks: {{ stepSize: 45, callback: function(v) {{ const d = {{0:'N',45:'NO',90:'O',135:'SO',180:'S',225:'SW',270:'W',315:'NW',360:'N'}}; return d[v] || v+'°'; }} }} }} }} }}
}});

new Chart(document.getElementById('chartTemp'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Temperatur', data: temp, borderColor: '#dc3545', fill: false }},
    {{ label: 'Taupunkt', data: dewpt, borderColor: '#6c757d', borderDash: [4,4], fill: false }},
  ] }}, options: {{ ...co, scales: {{ ...co.scales, y: {{ title: {{ display: true, text: '°C' }} }} }} }}
}});

new Chart(document.getElementById('chartPressure'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Luftdruck', data: pressure, borderColor: '#6f42c1', yAxisID: 'y', fill: false }},
    {{ label: 'Feuchtigkeit', data: humidity, borderColor: '#0dcaf0', yAxisID: 'y1', fill: false, borderDash: [4,4] }},
  ] }}, options: {{ ...co, scales: {{ ...co.scales, y: {{ position: 'left', title: {{ display: true, text: 'hPa' }} }}, y1: {{ position: 'right', title: {{ display: true, text: '%' }}, grid: {{ drawOnChartArea: false }} }} }} }}
}});

new Chart(document.getElementById('chartRad'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Strahlung', data: radiation, borderColor: '#ffc107', backgroundColor: 'rgba(255,193,7,0.1)', fill: true }},
  ] }}, options: {{ ...co, scales: {{ ...co.scales, y: {{ title: {{ display: true, text: 'W/m²' }}, min: 0 }} }} }}
}});

const tbody = document.getElementById('tableBody');
let lastDay = '';
const fmt = (v, d) => v === null ? '-' : d === 0 ? Math.round(v).toString() : v.toFixed(d);
data.forEach(d => {{
  const day = d[0].split(' ')[0];
  if (day !== lastDay) {{
    const tr = document.createElement('tr');
    tr.className = 'day-header';
    tr.innerHTML = '<td colspan="11">' + day + '</td>';
    tbody.appendChild(tr);
    lastDay = day;
  }}
  const tr = document.createElement('tr');
  const dirStr = d[3] !== null ? Math.round(d[3]) + '° ' + dirLabel(d[3]) : '-';
  tr.innerHTML = '<td>' + d[0].split(' ')[1] + '</td>'
    + '<td>' + fmt(d[1],1) + '</td><td>' + fmt(d[2],1) + '</td><td>' + dirStr + '</td>'
    + '<td>' + fmt(d[4],1) + '</td><td>' + fmt(d[5],1) + '</td><td>' + fmt(d[6],0) + '</td>'
    + '<td>' + fmt(d[7],1) + '</td><td>' + fmt(d[8],1) + '</td><td>' + fmt(d[9],0) + '</td>'
    + '<td>' + fmt(d[10],0) + '</td>';
  tbody.appendChild(tr);
}});
</script>
</body>
</html>"#)?;

                println!("  {} Datenpunkte geschrieben.", json_rows.len());
                println!("  Datei: {}", output_path);
                return Ok(());
            }

            let start_date = &start;
            let end_date_next = chrono::NaiveDate::parse_from_str(&end, "%Y-%m-%d")
                .map(|d| d.succ_opt().unwrap_or(d).format("%Y-%m-%d").to_string())
                .unwrap_or_else(|_| end.clone());

            // Fetch both stations for the full range, paginating
            println!("  Lade Daten Tiefenbrunnen + Mythenquai ({} bis {})...", start, end);

            let mut tb_all: Vec<TecdottirMeasurement> = Vec::new();
            let mut mq_all: Vec<TecdottirMeasurement> = Vec::new();

            for (station, dest) in [("tiefenbrunnen", &mut tb_all), ("mythenquai", &mut mq_all)] {
                let mut offset = 0u32;
                loop {
                    let url = format!(
                        "{}/measurements/{}?startDate={}&endDate={}&sort=timestamp_cet%20asc&limit=1000&offset={}",
                        TECDOTTIR_URL, station, start_date, end_date_next, offset
                    );
                    let resp: TecdottirResponse = client.get(&url).send().await?.json().await?;
                    let count = resp.result.len();
                    dest.extend(resp.result);
                    if count < 1000 { break; }
                    offset += 1000;
                    if offset > 50000 { break; }
                }
            }

            // Index mythenquai by time key
            let mq_by_time: HashMap<String, &TecdottirMeasurement> = mq_all
                .iter()
                .map(|m| {
                    let key = if m.timestamp.len() >= 16 { m.timestamp[..16].to_string() } else { m.timestamp.clone() };
                    (key, m)
                })
                .collect();

            // Build JSON data array
            let mut json_rows: Vec<String> = Vec::new();
            let mut min_w = f64::INFINITY;
            let mut max_w = f64::NEG_INFINITY;
            let mut min_w_time = String::new();
            let mut max_w_time = String::new();
            let mut min_chill = f64::INFINITY;
            let mut min_chill_time = String::new();
            let mut max_gust = f64::NEG_INFINITY;
            let mut max_gust_time = String::new();
            let mut max_bft = 0u32;
            let mut max_bft_time = String::new();
            let mut min_press = f64::INFINITY;
            let mut min_press_time = String::new();

            for m in &tb_all {
                let ts = if m.timestamp.len() >= 16 { &m.timestamp[..16] } else { &m.timestamp };
                // Format: DD.M. HH:MM
                let label = if ts.len() >= 16 {
                    let date_part = &ts[..10]; // YYYY-MM-DD
                    let time_part = &ts[11..16]; // HH:MM
                    if let Ok(d) = chrono::NaiveDate::parse_from_str(date_part, "%Y-%m-%d") {
                        format!("{}.{}. {}", d.format("%d").to_string().trim_start_matches('0'), d.format("%m").to_string().trim_start_matches('0'), time_part)
                    } else {
                        ts.to_string()
                    }
                } else {
                    ts.to_string()
                };

                let v = &m.values;
                let wt = v.water_temperature.value.unwrap_or(f64::NAN);
                let at = v.air_temperature.value.unwrap_or(f64::NAN);
                let wc = v.windchill.as_ref().and_then(|x| x.value);
                let dp = v.dew_point.as_ref().and_then(|x| x.value);
                let hu = v.humidity.as_ref().and_then(|x| x.value);
                let ws = v.wind_speed_avg_10min.as_ref().and_then(|x| x.value);
                let wg = v.wind_gust_max_10min.as_ref().and_then(|x| x.value);
                let wf = v.wind_force_avg_10min.as_ref().and_then(|x| x.value);
                let wd = v.wind_direction.as_ref().and_then(|x| x.value);
                let bp = v.barometric_pressure_qfe.as_ref().and_then(|x| x.value);

                let time_key = if m.timestamp.len() >= 16 { m.timestamp[..16].to_string() } else { m.timestamp.clone() };
                let (pr, gr, wl) = if let Some(mq) = mq_by_time.get(&time_key) {
                    let mv = &mq.values;
                    (
                        mv.precipitation.as_ref().and_then(|x| x.value),
                        mv.global_radiation.as_ref().and_then(|x| x.value),
                        mv.water_level.as_ref().and_then(|x| x.value),
                    )
                } else {
                    (None, None, None)
                };

                fn jv(v: Option<f64>) -> String {
                    match v { Some(x) if !x.is_nan() => format!("{}", x), _ => "null".into() }
                }
                fn jvf(v: f64) -> String {
                    if v.is_nan() { "null".into() } else { format!("{}", v) }
                }

                json_rows.push(format!(
                    "[\"{}\",{},{},{},{},{},{},{},{},{},{},{},{},{},\"{}\"]",
                    label, jvf(wt), jvf(at), jv(wc), jv(dp), jv(hu), jv(ws), jv(wg), jv(wf), jv(wd), jv(bp), jv(pr), jv(gr), jv(wl),
                    m.station
                ));

                // Track stats
                if !wt.is_nan() {
                    if wt < min_w { min_w = wt; min_w_time = label.clone(); }
                    if wt > max_w { max_w = wt; max_w_time = label.clone(); }
                }
                if let Some(c) = wc { if c < min_chill { min_chill = c; min_chill_time = label.clone(); } }
                if let Some(g) = wg { if g > max_gust { max_gust = g; max_gust_time = label.clone(); } }
                if let Some(b) = wf { let bi = b as u32; if bi > max_bft { max_bft = bi; max_bft_time = label.clone(); } }
                if let Some(p) = bp { if p < min_press { min_press = p; min_press_time = label.clone(); } }
            }

            if json_rows.is_empty() {
                println!("  Keine Daten gefunden.");
                return Ok(());
            }

            let suffix = if svg { "_svg" } else { "" };
            let output_path = output.unwrap_or_else(|| {
                format!("html/{}_{}{}.html", start, end, suffix)
            });

            if let Some(parent) = std::path::Path::new(&output_path).parent() {
                std::fs::create_dir_all(parent)?;
            }

            let mut f = std::fs::File::create(&output_path)?;

            if svg {
                svg_report::write_svg_report(
                    &mut f, &start, &end, &json_rows,
                    min_w, &min_w_time, max_w, &max_w_time,
                    min_chill, &min_chill_time, max_gust, &max_gust_time,
                    max_bft, &max_bft_time, min_press, &min_press_time,
                    APP_VERSION,
                )?;
                println!("  {} Datenpunkte geschrieben (SVG).", json_rows.len());
                println!("  Datei: {}", output_path);
                return Ok(());
            }

            let chartjs = include_str!("chartjs.min.js");

            write!(f, r#"<!DOCTYPE html>
<html lang="de">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>Zürichsee — {start} bis {end}</title>
<script>
{chartjs}
</script>
<style>
  :root {{ --bg: #f8f9fa; --card: #fff; --text: #212529; --muted: #6c757d; --border: #dee2e6; --blue: #0d6efd; --red: #dc3545; --green: #198754; --cyan: #0dcaf0; --orange: #fd7e14; --purple: #6f42c1; }}
  * {{ margin: 0; padding: 0; box-sizing: border-box; }}
  body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; background: var(--bg); color: var(--text); line-height: 1.6; padding: 1rem; }}
  .container {{ max-width: 1400px; margin: 0 auto; }}
  h1 {{ font-size: 1.5rem; margin-bottom: 0.25rem; }}
  .subtitle {{ color: var(--muted); margin-bottom: 0.5rem; font-size: 0.9rem; }}
  .sources {{ color: var(--muted); margin-bottom: 1.5rem; font-size: 0.8rem; background: var(--card); border: 1px solid var(--border); border-radius: 8px; padding: 0.5rem 1rem; }}
  .sources strong {{ color: var(--text); }}
  .stats {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 0.75rem; margin-bottom: 1.5rem; }}
  .stat {{ background: var(--card); border: 1px solid var(--border); border-radius: 8px; padding: 0.75rem 1rem; }}
  .stat .label {{ font-size: 0.7rem; color: var(--muted); text-transform: uppercase; letter-spacing: 0.05em; }}
  .stat .value {{ font-size: 1.4rem; font-weight: 700; }}
  .stat .unit {{ font-size: 0.8rem; color: var(--muted); }}
  .stat .src {{ font-size: 0.65rem; color: var(--muted); }}
  .chart-card {{ background: var(--card); border: 1px solid var(--border); border-radius: 8px; padding: 1rem; margin-bottom: 1rem; }}
  .chart-card h2 {{ font-size: 1rem; margin-bottom: 0.75rem; }}
  .chart-card .src-note {{ font-size: 0.7rem; color: var(--muted); margin-bottom: 0.5rem; }}
  .chart-wrap {{ position: relative; height: 300px; }}
  .charts-grid {{ display: grid; grid-template-columns: 1fr 1fr; gap: 1rem; }}
  @media (max-width: 900px) {{ .charts-grid {{ grid-template-columns: 1fr; }} }}
  table {{ width: 100%; border-collapse: collapse; font-size: 0.75rem; font-variant-numeric: tabular-nums; }}
  th, td {{ padding: 3px 6px; text-align: right; border-bottom: 1px solid var(--border); white-space: nowrap; }}
  th {{ background: var(--bg); position: sticky; top: 0; font-weight: 600; z-index: 1; }}
  th .thsrc {{ font-weight: 400; color: var(--muted); font-size: 0.65rem; }}
  td:first-child, th:first-child {{ text-align: left; }}
  .table-wrap {{ max-height: 600px; overflow: auto; border: 1px solid var(--border); border-radius: 8px; }}
  .day-header {{ background: #e9ecef; font-weight: 700; }}
  footer {{ margin-top: 2rem; padding-top: 1rem; border-top: 1px solid var(--border); font-size: 0.75rem; color: var(--muted); }}
</style>
</head>
<body>
<div class="container">

<h1>Zürichsee — Kombinierte Messwerte</h1>
<p class="subtitle">{start} bis {end}</p>
<div class="sources">
  <strong>Tiefenbrunnen (T):</strong> Wassertemp, Lufttemp, Windchill, Taupunkt, Feuchtigkeit, Wind, Böen, Beaufort, Windrichtung, Luftdruck<br>
  <strong>Mythenquai (M):</strong> Niederschlag, Sonnenstrahlung, Pegel<br>
  Quelle: Wasserschutzpolizei Zürich (tecdottir.metaodi.ch) &amp; BAFU (api.existenz.ch)
</div>

<div class="sources">
  <strong>Messstationen:</strong><br>
  <a href="https://maps.google.com/?q=47.3505,8.5583" target="_blank" rel="noopener">Tiefenbrunnen (T) — Zürichsee, Wassertemp &amp; Wind</a><br>
  <a href="https://maps.google.com/?q=47.3545,8.5366" target="_blank" rel="noopener">Mythenquai (M) — Zürichsee, Niederschlag &amp; Pegel</a><br>
  <a href="https://maps.google.com/?q=47.3548,8.5505" target="_blank" rel="noopener">BAFU 2209 — Pegel Zürichsee</a>
</div>

<div class="sources">
  <strong>Webcams:</strong><br>
  <a href="https://zuerichtourismus.roundshot.com/" target="_blank" rel="noopener">Roundshot Zürich Tourismus (360°)</a><br>
  <a href="https://www.stadt-zuerich.ch/pd/de/index/stadtpolizei_zuerich/gewaesser/wetterstationen_webcam/webcam_wapo.html" target="_blank" rel="noopener">Webcam Wasserschutzpolizei Mythenquai</a>
</div>

<div class="stats">
  <div class="stat"><div class="label">Wassertemp Min</div><div class="value" style="color:var(--blue)">{min_w:.1} <span class="unit">&deg;C</span></div><div class="label">{min_w_time}</div><div class="src">Tiefenbrunnen</div></div>
  <div class="stat"><div class="label">Wassertemp Max</div><div class="value" style="color:var(--red)">{max_w:.1} <span class="unit">&deg;C</span></div><div class="label">{max_w_time}</div><div class="src">Tiefenbrunnen</div></div>
  <div class="stat"><div class="label">Windchill Min</div><div class="value" style="color:var(--cyan)">{min_chill:.1} <span class="unit">&deg;C</span></div><div class="label">{min_chill_time}</div><div class="src">Tiefenbrunnen</div></div>
  <div class="stat"><div class="label">Böen Max</div><div class="value" style="color:var(--orange)">{max_gust:.1} <span class="unit">m/s</span></div><div class="label">{max_gust_time}</div><div class="src">Tiefenbrunnen</div></div>
  <div class="stat"><div class="label">Beaufort Max</div><div class="value" style="color:var(--orange)">{max_bft} <span class="unit">bft</span></div><div class="label">{max_bft_time}</div><div class="src">Tiefenbrunnen</div></div>
  <div class="stat"><div class="label">Luftdruck Min</div><div class="value" style="color:var(--purple)">{min_press:.0} <span class="unit">hPa</span></div><div class="label">{min_press_time}</div><div class="src">Tiefenbrunnen</div></div>
</div>

<div class="chart-card">
  <h2>Temperaturverlauf</h2>
  <div class="src-note">Wassertemp / Lufttemp / Windchill / Taupunkt: Tiefenbrunnen (T)</div>
  <div class="chart-wrap"><canvas id="chartTemp"></canvas></div>
</div>

<div class="charts-grid">
  <div class="chart-card"><h2>Wind, Böen &amp; Beaufort</h2><div class="src-note">Tiefenbrunnen (T)</div><div class="chart-wrap"><canvas id="chartWind"></canvas></div></div>
  <div class="chart-card"><h2>Windrichtung</h2><div class="src-note">Tiefenbrunnen (T)</div><div class="chart-wrap"><canvas id="chartWindDir"></canvas></div></div>
</div>

<div class="charts-grid">
  <div class="chart-card"><h2>Luftdruck &amp; Feuchtigkeit</h2><div class="src-note">Tiefenbrunnen (T)</div><div class="chart-wrap"><canvas id="chartPressure"></canvas></div></div>
  <div class="chart-card"><h2>Pegel</h2><div class="src-note">Mythenquai (M)</div><div class="chart-wrap"><canvas id="chartPegel"></canvas></div></div>
</div>

<div class="chart-card">
  <h2>Alle Messwerte (10-Minuten-Intervall) — {count} Datenpunkte</h2>
  <div class="table-wrap">
    <table><thead><tr>
      <th>Zeit</th>
      <th>Wasser &deg;C <span class="thsrc">(T)</span></th>
      <th>Luft &deg;C <span class="thsrc">(T)</span></th>
      <th>Chill &deg;C <span class="thsrc">(T)</span></th>
      <th>Taupkt &deg;C <span class="thsrc">(T)</span></th>
      <th>Feuchte % <span class="thsrc">(T)</span></th>
      <th>Wind m/s <span class="thsrc">(T)</span></th>
      <th>Böen m/s <span class="thsrc">(T)</span></th>
      <th>Bft <span class="thsrc">(T)</span></th>
      <th>Ri &deg; <span class="thsrc">(T)</span></th>
      <th>Druck hPa <span class="thsrc">(T)</span></th>
      <th>Regen mm <span class="thsrc">(M)</span></th>
      <th>Strahl. W/m&sup2; <span class="thsrc">(M)</span></th>
      <th>Pegel m <span class="thsrc">(M)</span></th>
    </tr></thead><tbody id="tableBody"></tbody></table>
  </div>
</div>

<footer>
  Tiefenbrunnen (T) &amp; Mythenquai (M) — Wasserschutzpolizei Zürich (tecdottir.metaodi.ch) &middot; Generiert mit <strong>pegelstand</strong> CLI v{version}
</footer>

</div>

<script>
const data = [
{json_data}
];
"#,
                start = start,
                end = end,
                chartjs = chartjs,
                min_w = min_w,
                min_w_time = min_w_time,
                max_w = max_w,
                max_w_time = max_w_time,
                min_chill = min_chill,
                min_chill_time = min_chill_time,
                max_gust = max_gust,
                max_gust_time = max_gust_time,
                max_bft = max_bft,
                max_bft_time = max_bft_time,
                min_press = min_press,
                min_press_time = min_press_time,
                count = json_rows.len(),
                version = APP_VERSION,
                json_data = json_rows.join(",\n"),
            )?;

            write!(f, r#"
const labels = data.map(d => d[0]);
const waterTemp = data.map(d => d[1]);
const airTemp = data.map(d => d[2]);
const windchill = data.map(d => d[3]);
const dewpoint = data.map(d => d[4]);
const humidity = data.map(d => d[5]);
const wind = data.map(d => d[6]);
const gusts = data.map(d => d[7]);
const bft = data.map(d => d[8]);
const windDir = data.map(d => d[9]);
const pressure = data.map(d => d[10]);
const precip = data.map(d => d[11]);
const radiation = data.map(d => d[12]);
const waterLevel = data.map(d => d[13]);

function dirLabel(deg) {{
  if (deg === null) return '-';
  const dirs = ['N','NO','O','SO','S','SW','W','NW'];
  return dirs[Math.round(((deg % 360) + 360) % 360 / 45) % 8];
}}

const co = {{
  responsive: true, maintainAspectRatio: false,
  interaction: {{ mode: 'index', intersect: false }},
  plugins: {{ legend: {{ position: 'top', labels: {{ usePointStyle: true, boxWidth: 8, font: {{ size: 11 }} }} }} }},
  scales: {{ x: {{ ticks: {{ maxTicksLimit: 20, maxRotation: 45, font: {{ size: 10 }} }} }} }},
  elements: {{ point: {{ radius: 0 }}, line: {{ borderWidth: 1.5 }} }},
}};

new Chart(document.getElementById('chartTemp'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Wassertemp (T)', data: waterTemp, borderColor: '#0d6efd', backgroundColor: 'rgba(13,110,253,0.08)', fill: true }},
    {{ label: 'Lufttemp (T)', data: airTemp, borderColor: '#dc3545', fill: false }},
    {{ label: 'Windchill (T)', data: windchill, borderColor: '#0dcaf0', borderDash: [3,3], fill: false }},
    {{ label: 'Taupunkt (T)', data: dewpoint, borderColor: '#6c757d', borderDash: [6,3], fill: false }},
  ] }}, options: {{ ...co, scales: {{ ...co.scales, y: {{ title: {{ display: true, text: '°C' }} }} }} }}
}});

new Chart(document.getElementById('chartWind'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Wind 10min (T)', data: wind, borderColor: '#198754', yAxisID: 'y', fill: false }},
    {{ label: 'Böen max (T)', data: gusts, borderColor: '#fd7e14', backgroundColor: 'rgba(253,126,20,0.1)', yAxisID: 'y', fill: true }},
    {{ label: 'Beaufort (T)', data: bft, borderColor: '#d63384', borderDash: [4,4], yAxisID: 'y1', fill: false }},
  ] }}, options: {{ ...co, scales: {{ ...co.scales, y: {{ position: 'left', title: {{ display: true, text: 'm/s' }} }}, y1: {{ position: 'right', title: {{ display: true, text: 'bft' }}, grid: {{ drawOnChartArea: false }}, min: 0, max: 12 }} }} }}
}});

new Chart(document.getElementById('chartWindDir'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Windrichtung (T)', data: windDir, borderColor: '#6f42c1', fill: false, pointRadius: 2, pointBackgroundColor: '#6f42c1', showLine: false }},
  ] }}, options: {{ ...co, elements: {{ point: {{ radius: 2 }}, line: {{ borderWidth: 0 }} }},
    scales: {{ ...co.scales, y: {{ min: 0, max: 360, title: {{ display: true, text: 'Grad' }}, ticks: {{ stepSize: 45, callback: function(v) {{ const d = {{0:'N',45:'NO',90:'O',135:'SO',180:'S',225:'SW',270:'W',315:'NW',360:'N'}}; return d[v] || v+'°'; }} }} }} }} }}
}});

new Chart(document.getElementById('chartPressure'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Luftdruck (T)', data: pressure, borderColor: '#6f42c1', yAxisID: 'y', fill: false }},
    {{ label: 'Feuchtigkeit (T)', data: humidity, borderColor: '#0dcaf0', yAxisID: 'y1', fill: false, borderDash: [4,4] }},
  ] }}, options: {{ ...co, scales: {{ ...co.scales, y: {{ position: 'left', title: {{ display: true, text: 'hPa' }} }}, y1: {{ position: 'right', title: {{ display: true, text: '%' }}, grid: {{ drawOnChartArea: false }} }} }} }}
}});

new Chart(document.getElementById('chartPegel'), {{
  type: 'line', data: {{ labels, datasets: [
    {{ label: 'Pegel (M)', data: waterLevel, borderColor: '#198754', backgroundColor: 'rgba(25,135,84,0.1)', fill: true }},
  ] }}, options: {{ ...co, scales: {{ ...co.scales, y: {{ title: {{ display: true, text: 'm ü.M.' }} }} }} }}
}});

const tbody = document.getElementById('tableBody');
let lastDay = '';
const fmt = (v, d) => v === null ? '-' : d === 0 ? Math.round(v).toString() : v.toFixed(d);
data.forEach(d => {{
  const day = d[0].split(' ')[0];
  if (day !== lastDay) {{
    const tr = document.createElement('tr');
    tr.className = 'day-header';
    tr.innerHTML = '<td colspan="14">' + day + '</td>';
    tbody.appendChild(tr);
    lastDay = day;
  }}
  const tr = document.createElement('tr');
  const dirStr = d[9] !== null ? Math.round(d[9]) + '° ' + dirLabel(d[9]) : '-';
  tr.innerHTML = '<td>' + d[0].split(' ')[1] + '</td>'
    + '<td>' + fmt(d[1],1) + '</td><td>' + fmt(d[2],1) + '</td><td>' + fmt(d[3],1) + '</td>'
    + '<td>' + fmt(d[4],1) + '</td><td>' + fmt(d[5],0) + '</td><td>' + fmt(d[6],1) + '</td>'
    + '<td>' + fmt(d[7],1) + '</td><td>' + fmt(d[8],0) + '</td><td>' + dirStr + '</td>'
    + '<td>' + fmt(d[10],0) + '</td><td>' + fmt(d[11],1) + '</td><td>' + fmt(d[12],0) + '</td>'
    + '<td>' + fmt(d[13],1) + '</td>';
  tbody.appendChild(tr);
}});
</script>
</body>
</html>"#)?;

            println!("  {} Datenpunkte geschrieben.", json_rows.len());
            println!("  Datei: {}", output_path);
        }

        Commands::Murtensee { start, end, output, png, whatsapp, bg } => {
            let now = Utc::now();
            let today = now.format("%Y-%m-%d").to_string();
            let start_date = start.unwrap_or_else(|| {
                (now - chrono::Duration::days(5)).format("%Y-%m-%d").to_string()
            });
            let end_date = end.unwrap_or(today);

            let start_fmt = chrono::NaiveDate::parse_from_str(&start_date, "%Y-%m-%d")
                .map(|d| d.format("%d.%m.%Y").to_string())
                .unwrap_or_else(|_| start_date.clone());
            let end_fmt = chrono::NaiveDate::parse_from_str(&end_date, "%Y-%m-%d")
                .map(|d| d.format("%d.%m.%Y").to_string())
                .unwrap_or_else(|_| end_date.clone());

            println!("\n Murtensee SVG — {} bis {}", start_fmt, end_fmt);
            println!("  Lade Daten PAY (MeteoSwiss) + BAFU 2004...");

            let (smn, hydro, wtemp) = tokio::try_join!(
                fetch_smn_daterange(&client, "PAY", &start_date, &end_date),
                fetch_hydro_daterange(&client, "2004", "height", &start_date, &end_date),
                fetch_datalakes_murten_temp(&client, &start_date, &end_date),
            )?;

            // Merge by 10-min slot timestamp.
            let mut by_ts: std::collections::BTreeMap<i64, HashMap<String, f64>> =
                std::collections::BTreeMap::new();
            for m in &smn {
                by_ts.entry(m.timestamp).or_default().insert(m.par.clone(), m.val);
            }
            // BAFU height comes at 10-min steps too. Snap to nearest 10-min slot.
            for m in &hydro {
                let slot = m.timestamp - (m.timestamp % 600);
                by_ts.entry(slot).or_default().insert("height".to_string(), m.val);
            }
            // Datalakes water temperature → snap to 10-min slot.
            for &(ts, v) in &wtemp {
                let slot = ts - (ts % 600);
                by_ts.entry(slot).or_default().insert("wtemp".to_string(), v);
            }
            println!("  Wassertemperatur: {} Punkte via Datalakes (EAWAG, Dataset 956)", wtemp.len());

            if by_ts.is_empty() {
                println!("  Keine Daten gefunden.");
                return Ok(());
            }

            // Forward-fill slow series (height + water temp).
            let mut last_h: Option<f64> = None;
            let mut last_wt: Option<f64> = None;
            let mut data: Vec<(String, f64, f64, f64, f64, f64, f64, f64)> = Vec::with_capacity(by_ts.len());
            for (ts, vals) in &by_ts {
                if let Some(h) = vals.get("height") { last_h = Some(*h); }
                if let Some(w) = vals.get("wtemp") { last_wt = Some(*w); }
                let label = chrono::DateTime::<Utc>::from_timestamp(*ts, 0)
                    .map(|dt| dt.format("%d.%m.%Y %H:%M").to_string())
                    .unwrap_or_else(|| ts.to_string());
                let g = |k: &str| vals.get(k).copied().unwrap_or(f64::NAN);
                data.push((
                    label,
                    g("ff"), g("fx"), g("dd"), g("tt"),
                    last_h.unwrap_or(f64::NAN),
                    g("qfe"),
                    last_wt.unwrap_or(f64::NAN),
                ));
            }

            let output_path = output.unwrap_or_else(|| {
                format!("svg/murtensee_{}_{}.svg", start_date, end_date)
            });
            if let Some(parent) = std::path::Path::new(&output_path).parent() {
                std::fs::create_dir_all(parent)?;
            }

            let bg_uri = if let Some(ref p) = bg {
                println!("  Hintergrundbild: {}", p);
                Some(prepare_bg_image(p)?)
            } else { None };

            let mut f = std::fs::File::create(&output_path)?;
            svg_report::write_murtensee_svg(&mut f, &start_fmt, &end_fmt, &data, bg_uri.as_deref())?;
            println!("  SVG:   {}", output_path);

            if png {
                let svg_data = std::fs::read(&output_path)?;
                let mut opt = resvg::usvg::Options::default();
                opt.fontdb_mut().load_system_fonts();
                let tree = resvg::usvg::Tree::from_data(&svg_data, &opt)?;
                let size = tree.size();
                let scale = 2.0_f32;
                let pw = (size.width() * scale) as u32;
                let ph = (size.height() * scale) as u32;
                let mut pixmap = resvg::tiny_skia::Pixmap::new(pw, ph)
                    .ok_or("Pixmap-Erstellung fehlgeschlagen")?;
                pixmap.fill(resvg::tiny_skia::Color::WHITE);
                let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
                resvg::render(&tree, transform, &mut pixmap.as_mut());
                let png_path = format!("png/murtensee_{}_{}.png", start_date, end_date);
                std::fs::create_dir_all("png")?;
                pixmap.save_png(&png_path)?;
                println!("  PNG:   {}", png_path);

                if let Some(ref group_jid) = whatsapp {
                    let abs_png = std::fs::canonicalize(&png_path)?;
                    let script_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("whatsapp");
                    let caption = format!("Murtensee — {} bis {}", start_fmt, end_fmt);
                    println!("  WhatsApp: sende an {}...", group_jid);
                    let node = find_node();
                    let status = std::process::Command::new(node)
                        .args(["send.mjs", group_jid, &abs_png.to_string_lossy(), &caption])
                        .current_dir(&script_dir)
                        .status()?;
                    if status.success() {
                        println!("  WhatsApp: gesendet!");
                    } else {
                        eprintln!("  WhatsApp: Fehler (exit code {:?})", status.code());
                    }
                }
            } else if whatsapp.is_some() {
                eprintln!("  --whatsapp benötigt --png");
            }
            println!();
        }

        Commands::Paleafokea { file, output, png, whatsapp } => {
            // Find NetCDF file
            let nc_path = if let Some(ref f) = file {
                f.clone()
            } else {
                // Find newest .nc file in poseidon_data/
                let mut entries: Vec<_> = std::fs::read_dir("poseidon_data")
                    .map(|rd| rd.filter_map(|e| e.ok())
                        .filter(|e| e.path().extension().map_or(false, |x| x == "nc"))
                        .collect())
                    .unwrap_or_default();
                entries.sort_by_key(|e| e.path());
                entries.last()
                    .map(|e| e.path().to_string_lossy().to_string())
                    .ok_or("Keine .nc Datei in poseidon_data/ gefunden. Verwende --file <pfad>.")?
            };

            println!("\n  Palea Fokea — lade {}", nc_path);

            let nc = netcdf3::Nc3File::open(&nc_path)?;
            let time_var = nc.read_var("TIME")?;
            let dryt = nc.read_var("DRYT")?;
            let wspd = nc.read_var("WSPD")?;
            let wdir = nc.read_var("WDIR")?;
            let atms = nc.read_var("ATMS")?;
            let slev = nc.read_var("SLEV")?;

            // TIME is days since 1950-01-01
            let base = chrono::NaiveDate::from_ymd_opt(1950, 1, 1).unwrap()
                .and_hms_opt(0, 0, 0).unwrap();

            let n = time_var.values.len();
            let mut data: Vec<(String, f64, f64, f64, f64, f64)> = Vec::with_capacity(n);

            for i in 0..n {
                let days = time_var.values[i];
                let secs = (days * 86400.0) as i64;
                let ts = base + chrono::Duration::seconds(secs);
                let label = ts.format("%d.%m.%Y %H:%M").to_string();

                // Variables have shape (N, 1) — flatten index
                let dryt_val = if i < dryt.values.len() { dryt.values[i] } else { f64::NAN };
                let wspd_val = if i < wspd.values.len() { wspd.values[i] } else { f64::NAN };
                let wdir_val = if i < wdir.values.len() { wdir.values[i] } else { f64::NAN };
                let atms_val = if i < atms.values.len() { atms.values[i] } else { f64::NAN };
                let slev_val = if i < slev.values.len() { slev.values[i] } else { f64::NAN };

                data.push((label, dryt_val, wspd_val, wdir_val, atms_val, slev_val));
            }

            if data.is_empty() {
                println!("  Keine Daten gefunden.");
                return Ok(());
            }

            // Date range for filename
            let first_ts = &data[0].0;
            let last_ts = &data[data.len() - 1].0;
            let start_fmt = &first_ts[..10]; // dd.mm.yyyy
            let end_fmt = &last_ts[..10];
            let start_file = format!("{}-{}-{}", &first_ts[6..10], &first_ts[3..5], &first_ts[..2]);
            let end_file = format!("{}-{}-{}", &last_ts[6..10], &last_ts[3..5], &last_ts[..2]);

            let output_path = output.unwrap_or_else(|| {
                format!("svg/paleafokea_{}_{}.svg", start_file, end_file)
            });
            if let Some(parent) = std::path::Path::new(&output_path).parent() {
                std::fs::create_dir_all(parent)?;
            }

            let mut f = std::fs::File::create(&output_path)?;
            svg_report::write_paleafokea_svg(&mut f, start_fmt, end_fmt, &data)?;

            // Stats
            let valid_temps: Vec<f64> = data.iter().map(|d| d.1).filter(|v| !v.is_nan()).collect();
            let valid_wind: Vec<f64> = data.iter().map(|d| d.2).filter(|v| !v.is_nan()).collect();
            let valid_slev: Vec<f64> = data.iter().map(|d| d.5).filter(|v| !v.is_nan()).collect();
            println!("  {} Datenpunkte, {} bis {}", data.len(), start_fmt, end_fmt);
            if !valid_temps.is_empty() {
                println!("  Temperatur: {:.1}–{:.1} °C", valid_temps.iter().cloned().fold(f64::INFINITY, f64::min), valid_temps.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
            }
            if !valid_wind.is_empty() {
                println!("  Wind max: {:.1} m/s", valid_wind.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
            }
            if !valid_slev.is_empty() {
                println!("  Meeresspiegel: {:.2}–{:.2} m", valid_slev.iter().cloned().fold(f64::INFINITY, f64::min), valid_slev.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
            }
            println!("  Datei: {}", output_path);

            if png {
                let svg_data = std::fs::read(&output_path)?;
                let mut opt = resvg::usvg::Options::default();
                opt.fontdb_mut().load_system_fonts();
                let tree = resvg::usvg::Tree::from_data(&svg_data, &opt)?;
                let size = tree.size();
                let scale = 2.0_f32;
                let pw = (size.width() * scale) as u32;
                let ph = (size.height() * scale) as u32;
                let mut pixmap = resvg::tiny_skia::Pixmap::new(pw, ph)
                    .ok_or("Pixmap-Erstellung fehlgeschlagen")?;
                pixmap.fill(resvg::tiny_skia::Color::WHITE);
                let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
                resvg::render(&tree, transform, &mut pixmap.as_mut());
                let png_path = format!("png/paleafokea_{}_{}.png", start_file, end_file);
                std::fs::create_dir_all("png")?;
                pixmap.save_png(&png_path)?;
                println!("  PNG:   {}", png_path);

                if let Some(ref group_jid) = whatsapp {
                    let abs_png = std::fs::canonicalize(&png_path)?;
                    let script_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("whatsapp");
                    let caption = format!("Palea Fokea — {} bis {}", start_fmt, end_fmt);
                    println!("  WhatsApp: sende an {}...", group_jid);
                    let node = find_node();
                    let status = std::process::Command::new(node)
                        .args(["send.mjs", group_jid, &abs_png.to_string_lossy(), &caption])
                        .current_dir(&script_dir)
                        .status()?;
                    if status.success() {
                        println!("  WhatsApp: gesendet!");
                    } else {
                        eprintln!("  WhatsApp: Fehler (exit code {:?})", status.code());
                    }
                }
            } else if whatsapp.is_some() {
                eprintln!("  --whatsapp benötigt --png");
            }

            println!();
        }

        Commands::SyncContacts { variant, sheet, mobile_col, first_col, last_col, cc, welcome, db, days, no_image, dry_run, mark_existing, regen_docs, regen_rows, force_email, with_whatsapp, watch_delivery, invoice, betrag, invoice_date, invoice_email, invoice_leistung, announce, announce_group, announce_allow_nonmembers } => {
            use sync_contacts::*;

            // Strip OS-reserved chars from a filename. OneDrive / Windows are
            // strict — `< > : " / \ | ? *` and trailing dots/spaces are out.
            fn sanitize_filename(s: &str) -> String {
                let mut out: String = s.chars().map(|c| {
                    if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                        '_'
                    } else if (c as u32) < 0x20 { '_' } else { c }
                }).collect();
                out = out.trim().trim_end_matches('.').to_string();
                if out.is_empty() { out = "Empfänger".into(); }
                out
            }

            // Lektionsdatum aus einer Sheet-Zelle lesen. Das Formular liefert
            // meist "25.07.2026", gelegentlich mit Zusatz ("25.07.2026 (Sa)")
            // oder ISO — deshalb erst die ganze Zelle, dann das erste Token.
            fn parse_sheet_date(s: &str) -> Option<chrono::NaiveDate> {
                fn one(s: &str) -> Option<chrono::NaiveDate> {
                    let s = s.trim();
                    let p: Vec<&str> = s.split('.').collect();
                    if p.len() == 3 {
                        return chrono::NaiveDate::from_ymd_opt(
                            p[2].trim().parse().ok()?,
                            p[1].trim().parse().ok()?,
                            p[0].trim().parse().ok()?,
                        );
                    }
                    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
                }
                one(s).or_else(|| one(s.split_whitespace().next().unwrap_or("")))
            }

            // --announce-Wert → konkretes Datum.
            fn parse_announce_date(when: &str, today: chrono::NaiveDate) -> Option<chrono::NaiveDate> {
                match when.trim().to_lowercase().as_str() {
                    "heute" | "today" => Some(today),
                    "morgen" | "tomorrow" => today.succ_opt(),
                    "übermorgen" | "uebermorgen" => today.succ_opt()?.succ_opt(),
                    other => parse_sheet_date(other),
                }
            }

            struct WelcomePreset {
                name: &'static str,
                sheet: &'static str,
                db_file: &'static str,
                welcome: &'static str,
                /// Betreff für die E-Mail-Fallback-Nachricht (an Anmeldungen,
                /// die nicht auf WhatsApp erreichbar sind). Platzhalter {first}
                /// etc. werden wie im Welcome-Text ersetzt.
                email_subject: &'static str,
                default_image: bool,
                mobile_col: &'static str,
                first_col: &'static str,
                last_col: &'static str,
                /// Optionale Sheet-Spalte mit dem Lektions-Datum (Platzhalter {date}).
                date_col: Option<&'static str>,
                group_jid: Option<&'static str>,
                /// Ob der WhatsApp-Gruppen-Invite (whatsapp/email-wa-invite.txt)
                /// an die E-Mail angehängt wird. Für reine Info-/Anfrage-Antworten
                /// (z.B. Schnupperkurs) `false`, sonst `true`.
                append_wa_invite: bool,
                /// Frisch gemailte Teilnehmer (E-Mail-Erstkontakt, ohne
                /// --with-whatsapp) zusätzlich direkt in `group_jid` aufnehmen
                /// (add-to-group.mjs). Nur für Events, deren Gruppe das will.
                email_group_add: bool,
                /// Jede neue Formularzeile begrüssen, auch von schon bekannten
                /// Nummern (Wiederholungs-Teilnehmer eines wiederkehrenden Events).
                /// Dedup dann per gespeichertem row_index statt nur per jid.
                greet_every_row: bool,
                /// OneDrive item ID of the .docx template (Spalte F → Adresse
                /// wird ins Dokument eingesetzt, Vorname/Nachname als Dateiname).
                docx_template_id: Option<&'static str>,
                /// Sheet-Spalte mit der Postadresse (z.B. "F").
                address_col: Option<&'static str>,
                /// OneDrive-Zielordner relativ zum Drive-Root (führender Slash).
                docx_target_folder: Option<&'static str>,
                /// Preset-eigene WhatsApp-Invite-Datei unter whatsapp/ für den
                /// E-Mail-Anhang (Standard: email-wa-invite.txt = Pump
                /// Tiefenbrunnen). Varianten mit eigener Gruppe setzen eine
                /// eigene Datei — z.B. indoor → Friday Pool Pump. Nur relevant,
                /// wenn `append_wa_invite` true ist.
                wa_invite_file: Option<&'static str>,
                /// Tab, in den Zeilen mit einem Lektionsdatum vor heute vor der
                /// Verarbeitung verschoben werden (Append dort, Delete hier).
                /// Nur für Varianten mit `date_col`; `None` = kein Archiv.
                archive_tab: Option<&'static str>,
                /// Für Varianten ohne Lektionsdatum (pp): Tab, in den Zeilen
                /// verschoben werden, deren Kontakt schon in einem früheren Lauf
                /// begrüsst wurde (oder nie erreichbar ist: ungültige Nummer
                /// ohne E-Mail). So zeigt das Formular-Tab nur die neuesten
                /// Einträge. `None` = aus.
                greeted_archive_tab: Option<&'static str>,
            }

            const PRESET_PUMPER: WelcomePreset = WelcomePreset {
                name: "pumper",
                sheet: "https://docs.google.com/spreadsheets/d/1En0cqdGl_0F-1Eb8RVtpJcFmdFHgBZI0YlA8S5Y2xbo/edit?gid=1549669382",
                db_file: "contacts.db",
                wa_invite_file: None,
                archive_tab: Some("Vergangene Lektionen"),
                greeted_archive_tab: None,
                welcome: "Hallo {first}! Willkommen bei Pump Tsüri! Deine Lektion ist am {date}. Wir beginnen um 7 Uhr in der früh! Ort: https://maps.app.goo.gl/gCBLZUbzhEigRo3i7 — Anbei die Wassertemperatur vom Zürichsee der letzten 3 Tage. Übrigens: Vom Freitag, 23.10.2026 bis 23.04.2027 schulen wir auch indoor im warmen Pool (SSA Riedtli, Zürich, jeden Freitag 12.15–13.15 Uhr). Anmeldung: https://forms.gle/14gFPR3HzJcJtLEE6",
                email_subject: "Willkommen bei Pump Tsüri, {first}!",
                default_image: true,
                mobile_col: "C", first_col: "J", last_col: "D",
                date_col: Some("H"),
                group_jid: Some("120363400052892699@g.us"), // Pump Tiefenbrunnen
                append_wa_invite: true,
                email_group_add: false,
                greet_every_row: false,
                docx_template_id: None,
                address_col: None,
                docx_target_folder: None,
            };
            const PRESET_PP: WelcomePreset = WelcomePreset {
                name: "pp",
                sheet: "https://docs.google.com/spreadsheets/d/1WF9erGVuTkTN3niugfEMDTqzjPGCvjIulZGiyteANk8/edit?gid=1039642355",
                db_file: "contacts_pp.db",
                wa_invite_file: None,
                archive_tab: None,
                greeted_archive_tab: Some("Versendet"),
                welcome: "Herzliche Gratulation zur erreichten Minute {first}! Bitte twinte mir noch CHF 10.- dann lege ich dir die Mütze auf die Post. Gruss Zeno",
                email_subject: "Gratulation zur erreichten Minute, {first}!",
                default_image: false,
                mobile_col: "D", first_col: "B", last_col: "C",
                date_col: None,
                group_jid: None,
                // Kein Gruppen-Invite: der Invite-Text ist nur für die Schulung
                // (pumper/schnupper). Beim Power Pumper geht es um die erreichte
                // Minute + Mützen-Versand, nicht ums Beitreten der Lektions-Gruppe.
                append_wa_invite: false,
                email_group_add: false,
                greet_every_row: false,
                // Template "Vorname Nachname.docx" in /Dokumente/wakethief.
                // OneDrive-Personal-Item-ID (nicht die resid-GUID aus der Web-URL —
                // die ist über Graph /items/ nicht adressierbar).
                docx_template_id: Some("8DB8718F73B2D606!s01bed751b63047b0931a8998fc80c746"),
                address_col: Some("F"),
                docx_target_folder: Some("/Dokumente/wakethief"),
            };

            const PRESET_BUILD: WelcomePreset = WelcomePreset {
                name: "build",
                sheet: "https://docs.google.com/spreadsheets/d/1rJ5CzK23VTzmgkg3HrwUdzebZX1VbcOCqwlu5eaxiYw/edit?gid=1322462533",
                db_file: "contacts_build.db",
                wa_invite_file: None,
                archive_tab: None,
                greeted_archive_tab: None,
                welcome: "Welcome to the build and pump event {first}.",
                email_subject: "Build and pump event — welcome, {first}!",
                default_image: false,
                mobile_col: "E", first_col: "C", last_col: "D",
                date_col: None,
                group_jid: None,
                docx_template_id: None,
                address_col: None,
                docx_target_folder: None,
                append_wa_invite: true,
                email_group_add: false,
                greet_every_row: false,
            };

            const PRESET_HITACHI: WelcomePreset = WelcomePreset {
                name: "hitachi",
                sheet: "https://docs.google.com/spreadsheets/d/14NTjNb3b8YMEAY2chNdlXE8TsWbDTiBubI4eB1Z7Yiw/edit?gid=100204615",
                db_file: "contacts_hitachi.db",
                wa_invite_file: None,
                archive_tab: None,
                greeted_archive_tab: None,
                welcome: "Hallo {first}, deine Anmeldung zum Hitachi Pumpfoil Event am Mittwoch, 16.9.2026 um 18:00 Uhr ist bestätigt. Wir freuen uns auf dich!",
                email_subject: "Hitachi Pumpfoil Event — Anmeldung bestätigt, {first}!",
                default_image: false,
                // Sheet-Spalten: A=Zeitstempel, B=E-Mail, C=Vorname, D=Nachname, E=Mobile.
                mobile_col: "E", first_col: "C", last_col: "D",
                date_col: None,
                group_jid: None,
                docx_template_id: None,
                address_col: None,
                docx_target_folder: None,
                append_wa_invite: true,
                email_group_add: false,
                greet_every_row: false,
            };

            const PRESET_WORKSHOP: WelcomePreset = WelcomePreset {
                name: "workshop",
                sheet: "https://docs.google.com/spreadsheets/d/1KsJWqcNGeJFOCzOfER2XqY2tVfeLkg99J4b-WaOccDw/edit?gid=1428207370",
                db_file: "contacts_workshop.db",
                wa_invite_file: Some("email-wa-invite-onix.txt"), // ONIX Builders
                archive_tab: None,
                greeted_archive_tab: None,
                // ONIX Foil Repair Workshop (Formular "Foil Repair Workshop ONIX"),
                // englisch wie das Formular. Datum/Ort pro Workshop anpassen.
                welcome: "Hi {first}! Thanks for signing up for the ONIX Foil Repair Workshop on Saturday, 9.1.2027 at 12pm at the Spielbaracke in Zürich: https://maps.app.goo.gl/T16tvRYZPU5q9TKo9 The workshop takes 2-3 hours and costs CHF 100.- per person (credited if you buy ONIX equipment). Bring your own foil, stabilizer or board, any brand is welcome. Sam brings everything needed for the repair. Details: https://pump.zuerich/foil-repair-workshop-zuerich-9-1-2027/ See you there!",
                email_subject: "ONIX Foil Repair Workshop 9.1.2027 — see you there, {first}!",
                default_image: false,
                // Sheet-Spalten: A=Zeitstempel, B=E-Mail, C=Nachname, D=Vorname,
                // E=Mobile, F=Stadt, G=Raum, H=Kommentar.
                mobile_col: "E", first_col: "D", last_col: "C",
                date_col: None,
                group_jid: Some("120363386310660269@g.us"), // ONIX Builders
                append_wa_invite: true,
                email_group_add: true,
                greet_every_row: true,
                docx_template_id: None,
                address_col: None,
                docx_target_folder: None,
            };

            const PRESET_SCHNUPPER: WelcomePreset = WelcomePreset {
                name: "schnupper",
                sheet: "https://docs.google.com/spreadsheets/d/1d1CMpfpnW7sRfEhMzDOxOG-pAU6D2g4LoueNNyGAwsE/edit?gid=249748995",
                db_file: "contacts_schnupper.db",
                wa_invite_file: None,
                archive_tab: None,
                greeted_archive_tab: None,
                welcome: "Hallo {first}\n\nDie erste Lektion schulen wir ab sofort bis April 2027 nur indoor im warmen Pool: vom Freitag, 23.10.2026 bis 23.04.2027, jeden Freitag 12.15–13.15 Uhr in der SSA Riedtli, Zürich (ausser in den Zürcher Schulferien). Anmeldung: https://forms.gle/14gFPR3HzJcJtLEE6",
                email_subject: "Pumpfoil Schnupperkurs — Terminwahl",
                default_image: false,
                // Sheet-Spalten: A=Zeitstempel, B=Vorname, C=Nachname, D=Mobil,
                // E=Alter, F=Gewicht, G=gewünschter Schulungstag (Freitext), H=E-Mail.
                mobile_col: "D", first_col: "B", last_col: "C",
                date_col: None,
                group_jid: None,
                append_wa_invite: false,
                email_group_add: false,
                greet_every_row: false,
                docx_template_id: None,
                address_col: None,
                docx_target_folder: None,
            };

            const PRESET_INDOOR: WelcomePreset = WelcomePreset {
                name: "indoor",
                sheet: "https://docs.google.com/spreadsheets/d/1yKwM8bVVzlgEiUm1kRVLehUdlmeVCercEQlNaSdPcqo/edit?gid=553656932",
                db_file: "contacts_indoor.db",
                wa_invite_file: Some("email-wa-invite-indoor.txt"), // Friday Pool Pump
                archive_tab: Some("Vergangene Lektionen"),
                greeted_archive_tab: None,
                // Indoor Pool-Pumpen, SSA Riedtli. Immer Freitag 12.15–13.15 Uhr,
                // keine Sessions in den Schulferien (Saisonstart nach den
                // Zürcher Herbstferien). {date} kommt aus Spalte H (Teilnahmedatum).
                welcome: "Hallo {first}! Willkommen beim Indoor Pool-Pumpen in der SSA Riedtli, Zürich! Deine Lektion ist am {date} von 12.15 bis 13.15 Uhr. Die Indoor-Saison läuft vom Freitag, 23.10.2026 bis 23.04.2027, immer am Freitag, ausser in den Zürcher Schulferien. Ort: SSA Riedtli, Riedtlistrasse 41, 8006 Zürich. Das Wasser ist 30 °C warm. Bring Badehose und Handtuch mit — ein Foil kannst du selber mitbringen, musst du aber nicht. Wir freuen uns auf dich!",
                email_subject: "Willkommen beim Indoor Pumpen in der SSA Riedtli, {first}!",
                default_image: false,
                // Sheet-Spalten: A=Zeitstempel, B=E-Mail, C=Vorname, D=Nachname,
                // E=Mobile, F=Alter, G=Gewicht, H=Datum der Teilnahme, I=empfohlen durch.
                mobile_col: "E", first_col: "C", last_col: "D",
                date_col: Some("H"),
                group_jid: Some("120363406067038458@g.us"), // Friday Pool Pump
                append_wa_invite: true,
                email_group_add: false,
                greet_every_row: false,
                docx_template_id: None,
                address_col: None,
                docx_target_folder: None,
            };

            // Welche Presets ein Lauf abarbeitet. Ohne Variante ("welcome")
            // werden beide Anmelde-Sheets in einem Durchgang durchsucht — die
            // Pump-Tsüri-Lektionen (contacts.db) und die Schnupperkurs-Anfragen
            // (contacts_schnupper.db) —, jedes mit seiner eigenen Nachricht/DB.
            // Sonderläufe (--invoice/--announce/--regen-docs/--mark-existing) und
            // die übrigen Varianten laufen weiterhin gegen genau ein Preset.
            let is_special = regen_docs || invoice.is_some() || announce.is_some() || mark_existing;
            let presets: Vec<&WelcomePreset> = match variant.as_deref() {
                None | Some("") if !is_special => vec![&PRESET_PUMPER, &PRESET_SCHNUPPER],
                None | Some("") | Some("pumper") => vec![&PRESET_PUMPER],
                Some("pp") => vec![&PRESET_PP],
                Some("build") => vec![&PRESET_BUILD],
                Some("hitachi") => vec![&PRESET_HITACHI],
                Some("schnupper") => vec![&PRESET_SCHNUPPER],
                Some("wr") | Some("workshop") => vec![&PRESET_WORKSHOP],
                Some("in") | Some("indoor") => vec![&PRESET_INDOOR],
                Some(other) => return Err(format!("Unbekannte Variante: '{}'. Erlaubt: '' (Pumper + Schnupper zusammen), 'pumper', 'pp' (Power Pumper), 'build' (Build & Pump Event), 'hitachi' (Hitachi Pumpfoil Event), 'schnupper' (Schnupperkurs-Anfragen), 'wr'/'workshop' (Foil Repair Workshop) oder 'in'/'indoor' (Indoor Pool-Pumpen, SSA Riedtli)", other).into()),
            };

            for preset in presets {

            let sheet      = sheet.clone().unwrap_or_else(|| preset.sheet.to_string());
            // Indoor-Saison 2026/27: bis und mit 23.04.2027 verweist die allgemeine
            // Anfrage (schnupper) auf das Indoor-Formular und der Pumper-Text
            // trägt den "Übrigens … indoor"-Zusatz. Danach automatisch zurück
            // auf die See-Texte (Schnupper: Terminwahl-Link, Pumper: ohne Zusatz).
            const SCHNUPPER_LAKE_WELCOME: &str = "Hallo {first}\n\nDanke für deine Anfrage! Bitte such dir deinen gewünschten Schulungstag und die Zeit direkt hier aus:\nhttps://docs.google.com/forms/d/e/1FAIpQLScYsGWmMLLQvbUhC07f1vpuaEbMR6RtZsXKi4mwtIyFXK1ZOg/viewform\n\nSobald du dich einträgst, bestätigen wir dir den Termin.";
            let indoor_season_over = chrono::Local::now().date_naive()
                > chrono::NaiveDate::from_ymd_opt(2027, 4, 23).expect("valid date");
            let preset_welcome: String = match (indoor_season_over, preset.name) {
                (true, "schnupper") => SCHNUPPER_LAKE_WELCOME.to_string(),
                (true, "pumper") => preset.welcome.split(" Übrigens:").next()
                    .unwrap_or(preset.welcome).to_string(),
                _ => preset.welcome.to_string(),
            };
            let welcome    = welcome.clone().unwrap_or(preset_welcome);
            // Lektionen/Workshops sind auf pump.zuerich/book buchbar: wer noch
            // übers alte Formular kommt, bekommt den Hinweis.
            const BOOK_HINT: &str = "\n\nBitte buche deine nächsten Lektionen direkt auf https://pump.zuerich/book/ – dort siehst du die freien Plätze und bekommst die Rechnung gleich mit.";
            let book_hint_preset = matches!(preset.name, "pumper" | "indoor" | "workshop");
            let db_file    = db.clone().unwrap_or_else(|| preset.db_file.to_string());
            let mobile_col = mobile_col.clone().unwrap_or_else(|| preset.mobile_col.to_string());
            let first_col  = first_col.clone().unwrap_or_else(|| preset.first_col.to_string());
            let last_col   = last_col.clone().unwrap_or_else(|| preset.last_col.to_string());
            let no_image_effective = no_image || !preset.default_image;

            println!("  Variante: {}  →  DB: whatsapp/{}", preset.name, db_file);

            let mc = col_to_idx(&mobile_col).ok_or_else(|| format!("Spalte ungültig: {}", mobile_col))?;
            let fc = col_to_idx(&first_col).ok_or_else(|| format!("Spalte ungültig: {}", first_col))?;
            let lc = col_to_idx(&last_col).ok_or_else(|| format!("Spalte ungültig: {}", last_col))?;
            let dc = match preset.date_col {
                Some(c) => Some(col_to_idx(c).ok_or_else(|| format!("Datum-Spalte ungültig: {}", c))?),
                None => None,
            };

            let (sheet_id, gid_str) = parse_sheet_id_and_gid(&sheet);
            let gid: u64 = gid_str.parse().map_err(|_| format!("Ungültige gid: {}", gid_str))?;
            println!("  Sheet: {} (gid {})", sheet_id, gid);

            // Service-account auth → Sheets API. No public sharing required;
            // the sheet must be shared with the SA's email as Viewer.
            let key = google_sheets::key_path();
            if !key.exists() {
                eprintln!("  Service-Account-Key fehlt: {}", key.display());
                eprintln!();
                eprintln!("  Einmalige Einrichtung:");
                eprintln!("   1. https://console.cloud.google.com → Projekt 'pegelstand'");
                eprintln!("   2. APIs & Services → Library → Google Sheets API → Enable");
                eprintln!("   3. APIs & Services → Credentials → Create credentials → Service account");
                eprintln!("      → Name z.B. 'pegelstand-sync' → Create");
                eprintln!("   4. Service-Account anklicken → Keys → Add Key → JSON → herunterladen");
                eprintln!("   5. Datei nach {} kopieren", key.display());
                eprintln!("   6. E-Mail aus der JSON (\"client_email\") im Sheet → Share → Viewer eintragen");
                return Ok(());
            }
            let sa_email = google_sheets::key_client_email(&key).unwrap_or_else(|| "<unbekannt>".into());
            println!("  Service-Account: {}", sa_email);
            println!("  Hole Access-Token...");
            // Write scope: `welcome` archiviert vergangene Lektionen (siehe
            // archive_tab); Lesen funktioniert damit unverändert.
            let token = google_sheets::fetch_access_token(
                &client, &key,
                "https://www.googleapis.com/auth/spreadsheets",
            ).await?;

            let sheet_title = google_sheets::resolve_sheet_title(&client, &token, &sheet_id, gid).await?;
            // Buchungen von pump.zuerich/book als neue Zeilen übernehmen (indoor,
            // pumper = See, workshop), dann laufen sie durch denselben Ablauf
            // wie Formularanmeldungen. Ohne ~/.config/pegelstand/ptbook-token.txt: nichts.
            if !dry_run && !is_special {
                match book_import::import(&client, &token, &sheet_id, &sheet_title, preset.name, Some("2027-01-09")).await {
                    Ok(0) => {}
                    Ok(n) => println!("  pump.zuerich/book: {} Buchung(en) übernommen.", n),
                    Err(e) => eprintln!("  pump.zuerich/book: Import fehlgeschlagen: {}", e),
                }
            }
            println!("  Tab: '{}' — lade Werte...", sheet_title);
            let range = format!("{}!A:Z", sheet_title);
            let mut rows = google_sheets::fetch_values(&client, &token, &sheet_id, &range).await?;
            if rows.is_empty() {
                println!("  Tab ist leer.");
                continue;
            }

            // -------- Vergangene Lektionen archivieren --------
            // Zeilen mit Lektionsdatum < heute wandern in den Archiv-Tab und
            // werden hier gelöscht, damit 'Antwort' nur kommende Lektionen
            // enthält. Nicht bei --dry-run und nicht bei Sonderläufen
            // (--invoice sucht die Lektion von gestern noch in 'Antwort').
            // Dedup der Begrüssung hängt an der jid, nicht an der Zeile —
            // gelöschte Zeilen lösen keine erneute Begrüssung aus.
            if let (Some(archive), Some(dcol)) = (preset.archive_tab, preset.date_col) {
                if !dry_run && !is_special {
                    let didx = col_to_idx(dcol).ok_or_else(|| format!("Datum-Spalte ungültig: {}", dcol))?;
                    let today = chrono::Local::now().date_naive();
                    let past: Vec<usize> = rows.iter().enumerate().skip(1)
                        .filter(|(_, r)| r.get(didx).and_then(|c| parse_sheet_date(c)).map_or(false, |d| d < today))
                        .map(|(i, _)| i + 1) // 1-basierte Sheet-Zeile
                        .collect();
                    if !past.is_empty() {
                        let width = rows.iter().map(|r| r.len()).max().unwrap_or(0);
                        let values: Vec<Vec<String>> = past.iter().map(|&rn| {
                            let mut r = rows[rn - 1].clone();
                            r.resize(width, String::new());
                            r
                        }).collect();
                        let mut ranges: Vec<(usize, usize)> = Vec::new();
                        for &rn in &past {
                            match ranges.last_mut() {
                                Some(last) if last.1 + 1 == rn => last.1 = rn,
                                _ => ranges.push((rn, rn)),
                            }
                        }
                        let arch_range = format!("'{}'!A:Z", archive);
                        match google_sheets::append_values(&client, &token, &sheet_id, &arch_range, &values).await {
                            Ok(()) => {
                                match google_sheets::delete_rows(&client, &token, &sheet_id, gid, &ranges).await {
                                    Ok(()) => {
                                        println!("  Archiv: {} vergangene Lektion(en) nach '{}' verschoben.", past.len(), archive);
                                        rows = google_sheets::fetch_values(&client, &token, &sheet_id, &range).await?;
                                    }
                                    Err(e) => eprintln!("  Archiv: kopiert nach '{}', aber Löschen in '{}' fehlgeschlagen: {} — bitte manuell prüfen (Duplikate!).", archive, sheet_title, e),
                                }
                            }
                            Err(e) => eprintln!("  Archiv: Kopieren nach '{}' fehlgeschlagen: {} — nichts verschoben.", archive, e),
                        }
                    }
                }
            }

            let mut conn = open_db(&db_file)?;
            let stats = store_submissions(&mut conn, &rows)?;
            println!("  Submissions:     {} (neu) / {} (geändert) → {} gesamt",
                     stats.inserted, stats.updated, stats.total);
            if !stats.new_columns.is_empty() {
                println!("  Neue Spalten:    {}", stats.new_columns.join(", "));
            }
            let known = load_known_jids(&conn)?;
            let known_greeted = if preset.greet_every_row { load_known_greeted(&conn)? } else { HashMap::new() };
            // Schon begrüsst für DIESE Zeile? Normal: Nummer bekannt. Bei
            // greet_every_row zählt eine Zeile, die NACH der letzten Begrüssung
            // abgeschickt wurde (Zeitstempel Spalte A), als neue Anmeldung —
            // stabil auch wenn Zeilen ins Archiv wandern. Unlesbarer
            // Zeitstempel → als begrüsst behandeln (lieber still als doppelt).
            let greeted_for_row = |jid: &str, row: &Vec<String>| -> bool {
                if !known.contains(jid) { return false; }
                if !preset.greet_every_row { return true; }
                let greeted_at = known_greeted.get(jid)
                    .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                    .map(|t| t.with_timezone(&chrono::Local).naive_local());
                let submitted = row.first()
                    .and_then(|ts| chrono::NaiveDateTime::parse_from_str(ts.trim(), "%d.%m.%Y %H:%M:%S").ok());
                match (greeted_at, submitted) {
                    (Some(g), Some(sub)) => sub <= g,
                    _ => true,
                }
            };

            // -------- OneDrive: Mütze-Dokumente für bereits registrierte Kontakte neu erzeugen --------
            // Kein WhatsApp-Versand. Nützlich, wenn der OneDrive-Login beim ursprünglichen
            // Run fehlschlug (Dokument wurde nie erstellt) oder zum Nachgenerieren.
            if regen_docs {
                let (Some(item_id), Some(addr_col), Some(folder)) =
                    (preset.docx_template_id, preset.address_col, preset.docx_target_folder)
                else {
                    eprintln!("  --regen-docs: Variante '{}' hat keine OneDrive-Dokument-Konfiguration.", preset.name);
                    return Ok(());
                };
                let addr_idx = col_to_idx(addr_col)
                    .ok_or_else(|| format!("Adress-Spalte ungültig: {}", addr_col))?;

                // Optionaler Filter auf Zeilen-Indizes.
                let row_filter: Option<std::collections::HashSet<i64>> = regen_rows.as_ref().map(|s| {
                    s.split(',').filter_map(|t| t.trim().parse::<i64>().ok()).collect()
                });

                // Registrierte Kontakte aus der DB (jid, first, last, row_index).
                let contacts: Vec<(String, String, i64)> = {
                    let mut stmt = conn.prepare(
                        "SELECT first_name, last_name, row_index FROM contacts WHERE row_index IS NOT NULL ORDER BY row_index")?;
                    let it = stmt.query_map([], |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))
                    })?;
                    let mut v = Vec::new();
                    for c in it { let (f, l, ri) = c?; v.push((format!("{} {}", f, l).trim().to_string(), l, ri)); }
                    v
                };
                let targets: Vec<(String, i64)> = contacts.into_iter()
                    .filter(|(_, _l, ri)| row_filter.as_ref().map_or(true, |f| f.contains(ri)))
                    .map(|(name, _l, ri)| (name, ri))
                    .collect();

                if targets.is_empty() {
                    println!("  --regen-docs: keine passenden Kontakte gefunden.");
                    return Ok(());
                }
                println!("  OneDrive: Mütze-Dokumente für {} Kontakt(e) neu erzeugen (kein WhatsApp-Versand)...", targets.len());
                let od_token = onedrive::get_access_token(&client).await?;
                let template = onedrive::download_item_by_id(&client, &od_token, item_id).await?;
                let (mut made, mut skipped, mut failed) = (0usize, 0usize, 0usize);
                for (name, row_index) in &targets {
                    let row = match rows.get(*row_index as usize - 1) {
                        Some(r) => r,
                        None => { eprintln!("    ! {}: Zeile {} nicht im Sheet.", name, row_index); skipped += 1; continue; }
                    };
                    // Seit dem Versendet-Archiv verschieben sich die Zeilen: die
                    // gespeicherte row_index kann inzwischen einer anderen Person
                    // gehören. Nur weiter, wenn der Name in der Zeile passt.
                    let norm_name = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
                    let row_name = format!("{} {}",
                        row.get(fc).map(|s| s.trim()).unwrap_or(""),
                        row.get(lc).map(|s| s.trim()).unwrap_or(""));
                    if norm_name(&row_name) != norm_name(name) {
                        eprintln!("    ! {}: Zeile {} gehört inzwischen '{}' (Zeile verschoben, z.B. ins Archiv-Tab) — überspringe.", name, row_index, row_name.trim());
                        skipped += 1; continue;
                    }
                    let raw_addr = row.get(addr_idx).map(|s| s.as_str()).unwrap_or("");
                    let (street, city, note) = match parse_address(raw_addr) {
                        AddressParse::Parsed { street, city } => (street, city, None),
                        AddressParse::AlreadyReceived(_) => {
                            println!("    – {}: Mütze bereits erhalten — überspringe.", name); skipped += 1; continue;
                        }
                        AddressParse::Empty => {
                            println!("    – {}: keine Adresse — überspringe.", name); skipped += 1; continue;
                        }
                        AddressParse::Unparsable(raw) => {
                            println!("    ! {}: Adresse unklar, roh eingesetzt: {:?}", name, raw);
                            (raw, String::new(), Some("unparsable"))
                        }
                    };
                    let repls: [(&str, &str); 3] = [
                        ("{{NAME}}", name.as_str()),
                        ("{{STRASSE}}", &street),
                        ("{{ORT}}", &city),
                    ];
                    let new_doc = match docx_label::replace_placeholders(&template, &repls) {
                        Ok(d) => d,
                        Err(e) => { eprintln!("    ✗ {}: DOCX-Erzeugung fehlgeschlagen: {}", name, e); failed += 1; continue; }
                    };
                    let filename = format!("{}.docx", sanitize_filename(name));
                    match onedrive::upload_to_folder(&client, &od_token, folder, &filename, &new_doc).await {
                        Ok(_url) => {
                            let tag = note.map(|n| format!(" ({})", n)).unwrap_or_default();
                            println!("    ✓ {} → OneDrive: {}{}", name, filename, tag); made += 1;
                        }
                        Err(e) => { eprintln!("    ✗ {}: Upload fehlgeschlagen: {}", name, e); failed += 1; }
                    }
                }
                println!("  OneDrive: {} erstellt, {} übersprungen, {} fehlgeschlagen.", made, skipped, failed);
                return Ok(());
            }

            // E-Mail-Spalte automatisch anhand der Kopfzeile erkennen (Header
            // enthält "mail", z.B. "Email" / "E-Mail"). Wird für den
            // E-Mail-Fallback genutzt, wenn eine Nummer nicht auf WhatsApp ist.
            let email_idx: Option<usize> = rows.first().and_then(|hdr| {
                hdr.iter().position(|h| h.to_lowercase().contains("mail"))
            });

            // -------- Rechnung (PDF) für einen bestimmten Teilnehmer --------
            // --invoice "<Vorname Nachname>": passende Zeile im Sheet suchen,
            // PDF nach rechnungen/ erzeugen (Datum = Lektionsdatum, Empfänger =
            // Name + Mobile) und — ausser --dry-run — per E-Mail von
            // zdavatz@gmail.com an den Teilnehmer schicken (PDF als Anhang).
            if let Some(query_name) = invoice.as_deref() {
                let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
                let want = norm(query_name);
                if want.is_empty() {
                    return Err("--invoice: bitte einen Namen angeben, z.B. --invoice \"Vorname Nachname\"".into());
                }

                // Wer öfter kommt, steht mehrfach im Sheet — dann grenzt
                // --invoice-date auf die richtige Lektion ein.
                let want_date: Option<chrono::NaiveDate> = match invoice_date.as_deref() {
                    Some(d) => Some(parse_announce_date(d, chrono::Local::now().date_naive())
                        .ok_or_else(|| format!(
                            "--invoice-date: Datum '{}' nicht verstanden. Erlaubt: heute, morgen, \
                             übermorgen, 25.07.2026 oder 2026-07-25", d))?),
                    None => None,
                };

                // Kandidaten: exakte Namensgleichheit bevorzugt, sonst Teilstring.
                let mut exact: Vec<usize> = Vec::new();
                let mut fuzzy: Vec<usize> = Vec::new();
                for (i, row) in rows.iter().enumerate().skip(1) {
                    let first = row.get(fc).map(|s| s.trim()).unwrap_or("");
                    let last  = row.get(lc).map(|s| s.trim()).unwrap_or("");
                    if first.is_empty() && last.is_empty() { continue; }
                    if let Some(target) = want_date {
                        let cell = dc.and_then(|d| row.get(d)).map(|s| s.trim()).unwrap_or("");
                        if parse_sheet_date(cell) != Some(target) { continue; }
                    }
                    let full = norm(&format!("{} {}", first, last));
                    if full == want { exact.push(i); }
                    else if full.contains(&want) || want.contains(&full) { fuzzy.push(i); }
                }
                let candidates = if !exact.is_empty() { exact } else { fuzzy };
                let row_i = match candidates.as_slice() {
                    [one] => *one,
                    [] => return Err(match want_date {
                        Some(t) => format!("--invoice: keine Anmeldung von '{}' am {}.",
                            query_name, t.format("%d.%m.%Y")),
                        None => format!("--invoice: kein Teilnehmer '{}' im Sheet gefunden.", query_name),
                    }.into()),
                    many => {
                        // Mit Datum, damit man sofort sieht, welche Lektion gemeint ist.
                        let names: Vec<String> = many.iter().map(|&i| {
                            let r = &rows[i];
                            format!("{} {} — {} (Zeile {})",
                                r.get(fc).map(|s| s.trim()).unwrap_or(""),
                                r.get(lc).map(|s| s.trim()).unwrap_or(""),
                                dc.and_then(|d| r.get(d)).map(|s| s.trim()).filter(|s| !s.is_empty())
                                    .unwrap_or("kein Datum"),
                                i + 1)
                        }).collect();
                        return Err(format!(
                            "--invoice: mehrere Treffer für '{}':\n    {}\n  \
                             Bitte die Lektion wählen, z.B. --invoice-date morgen",
                            query_name, names.join("\n    ")).into());
                    }
                };

                let row = &rows[row_i];
                let first  = row.get(fc).map(|s| s.trim()).unwrap_or("").to_string();
                let last   = row.get(lc).map(|s| s.trim()).unwrap_or("").to_string();
                let name   = format!("{} {}", first, last).trim().to_string();
                let mobile = row.get(mc).map(|s| s.trim()).unwrap_or("").to_string();
                let date = match dc.and_then(|d| row.get(d)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                    Some(d) => d,
                    None => return Err(format!(
                        "--invoice: kein Lektionsdatum für '{}' (Variante '{}' hat keine Datum-Spalte, oder das Feld ist leer).",
                        name, preset.name).into()),
                };
                let sheet_email = email_idx.and_then(|e| row.get(e)).map(|s| s.trim().to_string()).unwrap_or_default();
                // Zahlt jemand anderes (Partner:in, Eltern, Firma), geht die
                // Rechnung an --invoice-email statt an die Anmelde-Adresse.
                let email = invoice_email.as_deref().map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| sheet_email.clone());
                let betrag_str = format!("CHF {}.-", betrag);

                // Rechnungssteller/Zahlung/Ort aus gitignorter Config (private Nummer
                // liegt NICHT im Quellcode — das Repo ist öffentlich).
                let sender = invoice::load_sender()?;

                // PDF erzeugen.
                let leistung = invoice_leistung.trim();
                let inv = invoice::Invoice {
                    datum: &date,
                    leistung,
                    betrag: &betrag_str,
                    empfaenger_name: &name,
                    empfaenger_mobile: if mobile.is_empty() { "—" } else { &mobile },
                };
                let out_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("rechnungen");
                let file_name = format!("Rechnung_{}_{}.pdf",
                    sanitize_filename(&name).replace(' ', "_"), sanitize_filename(&date));
                let out_path = out_dir.join(&file_name);
                invoice::render_invoice_pdf(&inv, &sender, &out_path)?;
                println!("  Rechnung erzeugt: rechnungen/{}", file_name);
                println!("    Empfänger: {} / {}", name,
                    if mobile.is_empty() { "(keine Mobilnummer)" } else { &mobile });
                println!("    Datum: {}   Leistung: {}   Betrag: {}", date, leistung, betrag_str);
                if email.is_empty() {
                    println!("    E-Mail an: (keine Adresse)");
                } else if email != sheet_email {
                    println!("    E-Mail an: {}  ⚠ abweichend von der Anmeldung ({})",
                        email, if sheet_email.is_empty() { "keine Adresse" } else { &sheet_email });
                } else {
                    println!("    E-Mail an: {}", email);
                }

                if dry_run {
                    println!("  --dry-run: kein E-Mail-Versand.");
                    return Ok(());
                }
                if email.is_empty() {
                    println!("  Keine E-Mail-Adresse im Sheet — Rechnung nur als Datei erzeugt, kein Versand.");
                    return Ok(());
                }

                // Rechnung per E-Mail von zdavatz@gmail.com an den Teilnehmer.
                let pdf_bytes = std::fs::read(&out_path)?;
                let signature: Option<String> = std::fs::read_to_string(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("whatsapp/email-signature.txt"),
                ).ok().map(|s| s.trim_end().to_string()).filter(|s| !s.is_empty());

                let mut body = format!(
                    "Hallo {}\n\nIm Anhang findest du die Rechnung für deine Pumpfoil-Lektion am {}.\n\nLeistung: {}\nBetrag: {}\nZahlung: {}\n",
                    first, date, leistung, betrag_str, sender.zahlung);
                if let Some(sig) = &signature {
                    body.push('\n');
                    body.push_str(sig);
                }
                let subject = format!("Rechnung Pumpfoilen — {}", date);

                let mailer = gmail::Mailer::autodetect(&client).await
                    .map_err(|e| format!("Kein Mail-Transport verfügbar: {}", e))?;
                println!("  Transport: {}", mailer.transport());
                let from = "Zeno Davatz <zdavatz@gmail.com>";
                let att = Some((file_name.as_str(), pdf_bytes.as_slice(), "application/pdf"));
                mailer.send(&client, from, &email, &subject, &body, att).await
                    .map_err(|e| format!("Rechnungs-E-Mail an {} fehlgeschlagen: {}", email, e))?;
                println!("    ✓ Rechnung per E-Mail an {} <{}> gesendet.", name, email);
                return Ok(());
            }

            // -------- Angemeldete eines Tages in die Gruppe posten --------
            // --announce [morgen|heute|übermorgen|<Datum>]: alle Anmeldungen mit
            // diesem Lektionsdatum sammeln und als eine Nachricht mit
            // @-Erwähnungen in die WhatsApp-Gruppe posten.
            if let Some(when) = announce.as_deref() {
                let Some(dci) = dc else {
                    return Err(format!(
                        "--announce: Variante '{}' hat keine Datum-Spalte — ohne Lektionsdatum \
                         lässt sich nicht bestimmen, wer angemeldet ist.", preset.name).into());
                };
                let today = chrono::Local::now().date_naive();
                let target = parse_announce_date(when, today).ok_or_else(|| format!(
                    "--announce: Datum '{}' nicht verstanden. Erlaubt: heute, morgen, \
                     übermorgen, 25.07.2026 oder 2026-07-25", when))?;

                let group = announce_group.clone()
                    .or_else(|| preset.group_jid.map(|s| s.to_string()))
                    .ok_or_else(|| format!(
                        "--announce: Variante '{}' hat keine Gruppe — bitte --announce-group <JID> angeben.",
                        preset.name))?;

                // Zeilen mit passendem Lektionsdatum einsammeln (Sheet-Reihenfolge).
                // Pro Nummer nur eine Erwähnung: WhatsApp kann zwei Personen, die
                // sich eine Nummer teilen, nicht getrennt taggen.
                let mut mentioned: Vec<(String, String)> = Vec::new(); // (Name, JID)
                let mut extra_names: Vec<String> = Vec::new();         // Nummer geteilt
                let mut ohne_nummer: Vec<String> = Vec::new();         // nicht taggbar
                let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

                for row in rows.iter().skip(1) {
                    let cell = row.get(dci).map(|s| s.trim()).unwrap_or("");
                    if cell.is_empty() || parse_sheet_date(cell) != Some(target) { continue; }

                    let first = row.get(fc).map(|s| s.trim()).unwrap_or("");
                    let last  = row.get(lc).map(|s| s.trim()).unwrap_or("");
                    let name  = format!("{} {}", first, last).trim().to_string();
                    if name.is_empty() { continue; }

                    let raw = row.get(mc).map(|s| s.trim()).unwrap_or("");
                    match normalize_phone(raw, &cc) {
                        Some(number) => {
                            let jid = format!("{}@s.whatsapp.net", number.trim_start_matches('+'));
                            if seen.insert(jid.clone()) { mentioned.push((name, jid)); }
                            else { extra_names.push(name); }
                        }
                        None => ohne_nummer.push(name),
                    }
                }

                // when_label geht in die Nachricht ("für morgen"), head nur auf die
                // Konsole — dort steht bei relativen Angaben das Datum in Klammern.
                let date_str = target.format("%d.%m.%Y").to_string();
                let (when_label, head) = if target == today {
                    ("für heute".to_string(), format!("für heute ({})", date_str))
                } else if Some(target) == today.succ_opt() {
                    ("für morgen".to_string(), format!("für morgen ({})", date_str))
                } else {
                    (format!("für {}", date_str), format!("für {}", date_str))
                };

                if mentioned.is_empty() && ohne_nummer.is_empty() {
                    println!("  Keine Anmeldungen {}.", head);
                    return Ok(());
                }

                // Der Rohtext enthält "@<Nummer>"; WhatsApp rendert daraus den
                // Anzeigenamen. Leute ohne gültige Nummer hängen wir als Klartext
                // an, damit sie in der Liste nicht fehlen.
                let mut parts: Vec<String> = mentioned.iter()
                    .map(|(_, jid)| format!("@{}", jid.split('@').next().unwrap_or("")))
                    .collect();
                parts.extend(ohne_nummer.iter().cloned());
                let text = format!("{} angemeldet sind: {}", when_label, parts.join(" "));

                println!();
                println!("  Anmeldungen {}: {}", head, mentioned.len() + ohne_nummer.len());
                for (n, jid) in &mentioned {
                    println!("    @ {:<28} +{}", n, jid.split('@').next().unwrap_or(""));
                }
                for n in &extra_names {
                    println!("      {:<28} (teilt sich eine Nummer — nicht separat taggbar)", n);
                }
                for n in &ohne_nummer {
                    println!("      {:<28} (keine gültige Nummer — als Klartext im Post)", n);
                }
                println!("  Gruppe: {}", group);
                println!("  Nachricht (Rohtext, WhatsApp zeigt statt der Nummern die Namen):");
                println!("    {}", text);

                if dry_run {
                    println!("  --dry-run: nichts gesendet.");
                    return Ok(());
                }

                let pid = std::process::id();
                let job_path = std::env::temp_dir().join(format!("pegelstand-announce-{}.json", pid));
                let job = serde_json::json!({
                    "groupJid": group,
                    "text": text,
                    "mentions": mentioned.iter().map(|(_, j)| j.clone()).collect::<Vec<_>>(),
                });
                std::fs::write(&job_path, serde_json::to_string(&job)?)?;

                let script_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("whatsapp");
                let mut cmd = std::process::Command::new(find_node());
                cmd.arg("send-group-mention.mjs")
                    .arg(&job_path)
                    .current_dir(&script_dir);
                if announce_allow_nonmembers {
                    cmd.env("WA_ALLOW_NONMEMBER_MENTIONS", "1");
                }
                let status = cmd.status()?;
                let _ = std::fs::remove_file(&job_path);
                if status.code() == Some(2) {
                    // Helper hat wegen Nicht-Mitgliedern abgebrochen und die
                    // betroffenen Nummern bereits aufgelistet.
                    return Err("--announce: abgebrochen (siehe oben) — nichts gepostet.".into());
                }
                if !status.success() {
                    return Err(format!("--announce: Node-Helper fehlgeschlagen (exit {:?})", status.code()).into());
                }
                println!("  ✓ In die Gruppe gepostet.");
                return Ok(());
            }

            // -------- Bereits begrüsste Zeilen archivieren (pp: "Versendet") --------
            // Varianten ohne Lektionsdatum: Zeilen, deren Kontakt schon in einem
            // FRÜHEREN Lauf begrüsst wurde (jid in `known`, das vor diesem Lauf
            // geladen wurde) oder die nie erreichbar sind (ungültige Nummer ohne
            // E-Mail), wandern in den Archiv-Tab. Die in diesem Lauf neu
            // Begrüssten bleiben bis zum nächsten Lauf sichtbar.
            if let Some(archive) = preset.greeted_archive_tab {
                if !dry_run && !is_special {
                    let done_rows: Vec<usize> = rows.iter().enumerate().skip(1).filter(|(_, row)| {
                        let raw = row.get(mc).map(|s| s.trim()).unwrap_or("");
                        let email = email_idx.and_then(|e| row.get(e)).map(|s| s.trim().to_lowercase()).unwrap_or_default();
                        match normalize_phone(raw, &cc) {
                            Some(n) => greeted_for_row(&jid_for(&n), row),
                            None if email.contains('@') => greeted_for_row(&format!("email:{}", email), row),
                            // Ungültige Nummer ohne E-Mail: nie erreichbar. Erst nach
                            // 14 Tagen archivieren, damit eine frische Fehl-Anmeldung
                            // noch im Bericht auftaucht (Zeitstempel in Spalte A).
                            None => row.first().and_then(|ts| parse_sheet_date(ts))
                                .map_or(false, |d| d < chrono::Local::now().date_naive() - chrono::Duration::days(14)),
                        }
                    }).map(|(i, _)| i + 1).collect();
                    if !done_rows.is_empty() {
                        let width = rows.iter().map(|r| r.len()).max().unwrap_or(0);
                        let values: Vec<Vec<String>> = done_rows.iter().map(|&rn| {
                            let mut r = rows[rn - 1].clone(); r.resize(width, String::new()); r
                        }).collect();
                        let mut ranges: Vec<(usize, usize)> = Vec::new();
                        for &rn in &done_rows {
                            match ranges.last_mut() {
                                Some(last) if last.1 + 1 == rn => last.1 = rn,
                                _ => ranges.push((rn, rn)),
                            }
                        }
                        let arch_range = format!("'{}'!A:Z", archive);
                        match google_sheets::append_values(&client, &token, &sheet_id, &arch_range, &values).await {
                            Ok(()) => match google_sheets::delete_rows(&client, &token, &sheet_id, gid, &ranges).await {
                                Ok(()) => {
                                    println!("  Archiv: {} bereits begrüsste Zeile(n) nach '{}' verschoben.", done_rows.len(), archive);
                                    rows = google_sheets::fetch_values(&client, &token, &sheet_id, &range).await?;
                                }
                                Err(e) => eprintln!("  Archiv: kopiert nach '{}', aber Löschen fehlgeschlagen: {} — bitte manuell prüfen (Duplikate!).", archive, e),
                            },
                            Err(e) => eprintln!("  Archiv: Kopieren nach '{}' fehlgeschlagen: {} — nichts verschoben.", archive, e),
                        }
                    }
                }
            }

            struct Pending { number: String, jid: String, first: String, last: String, date: String, email: String, row_index: i64, email_only: bool, from_book: bool }
            let mut pending: Vec<Pending> = Vec::new();
            let mut repeat_lessons: Vec<calendar::LessonTarget> = Vec::new();
            let mut skipped_invalid = 0usize;

            // Sheets API: row 0 is the header, data starts at index 1.
            // Empty trailing cells are omitted, so .get() may return None.
            for (i, row) in rows.iter().enumerate().skip(1) {
                let raw = row.get(mc).map(|s| s.trim()).unwrap_or("");
                if raw.is_empty() { continue; }
                let email = email_idx.and_then(|e| row.get(e)).map(|s| s.trim().to_string()).unwrap_or_default();
                // Nummer normalisieren. Schlägt das fehl (z. B. eine Ziffer zu
                // kurz), verwerfen wir die Zeile NICHT mehr still: hat sie eine
                // gültige E-Mail, erreichen wir die Person trotzdem — als
                // E-Mail-only-Kontakt mit Bitte um die korrekte WhatsApp-Nummer.
                // Ohne E-Mail bleibt (wie bisher) nur der Hinweis.
                let (number, jid, email_only) = match normalize_phone(raw, &cc) {
                    Some(n) => { let j = jid_for(&n); (n, j, false) }
                    None => {
                        if !email.contains('@') {
                            eprintln!("  Zeile {}: ungültige Nummer '{}' (keine E-Mail — übersprungen)", i + 1, raw);
                            skipped_invalid += 1;
                            continue;
                        }
                        // Stabiler Synthetik-JID, damit die Zeile bei künftigen
                        // Runs als 'begrüsst' erkannt und nicht erneut gemailt wird.
                        (String::new(), format!("email:{}", email.to_lowercase()), true)
                    }
                };
                if greeted_for_row(&jid, row) {
                    // Wiederbucher: schon begrüsst, aber neues Lektionsdatum →
                    // nur ein Kalendertermin, keine erneute Begrüssung.
                    if let Some(day) = dc.and_then(|d| row.get(d))
                        .and_then(|s| chrono::NaiveDate::parse_from_str(s.trim(), "%d.%m.%Y").ok())
                    {
                        let phone = if number.is_empty() { jid.clone() } else { number.clone() };
                        if day >= chrono::Local::now().date_naive()
                            && !repeat_lessons.iter().any(|t| t.phone == phone && t.day == day)
                        {
                            repeat_lessons.push(calendar::LessonTarget {
                                first: row.get(fc).map(|s| s.trim().to_string()).unwrap_or_default(),
                                last:  row.get(lc).map(|s| s.trim().to_string()).unwrap_or_default(),
                                phone,
                                day,
                            });
                        }
                    }
                    continue;
                }
                if pending.iter().any(|p| p.jid == jid) { continue; }
                // Erst NACH dem Bekannt-Abgleich melden: der Nummerncheck
                // 'handelt' nur bei wirklich neuen Anmeldungen — bereits
                // begrüsste Ungültig-Zeilen bleiben still.
                if email_only {
                    eprintln!("  Zeile {}: ungültige Nummer '{}' → E-Mail-Fallback ({})", i + 1, raw, email);
                }
                pending.push(Pending {
                    number,
                    jid,
                    first: row.get(fc).map(|s| s.trim().to_string()).unwrap_or_default(),
                    last:  row.get(lc).map(|s| s.trim().to_string()).unwrap_or_default(),
                    date:  dc.and_then(|d| row.get(d)).map(|s| s.trim().to_string()).unwrap_or_default(),
                    email,
                    row_index: (i + 1) as i64,
                    email_only,
                    from_book: row.iter().any(|c| c.contains(book_import::MARKER)),
                });
            }

            let email_only_count = pending.iter().filter(|p| p.email_only).count();
            println!("  Bereits bekannt: {}", count_contacts(&conn)?);
            println!("  Neue Nummern:    {}", pending.len() - email_only_count);
            if email_only_count > 0 {
                println!("  Ungültige Nr. → E-Mail: {}", email_only_count);
            }
            if skipped_invalid > 0 {
                println!("  Ungültig (ohne E-Mail): {}", skipped_invalid);
            }
            // -------- Kalender (Wiederbucher) --------
            // Bekannte Nummern mit kommendem Lektionsdatum im Formular-Tab
            // bekommen ihren Termin auch ohne neue Begrüssung — und auch
            // wenn sonst "Nichts zu tun" ist. Bereits vorhandene Termine
            // (gleiche Nummer, gleicher Tag) werden still übersprungen.
            if !dry_run && !is_special && !repeat_lessons.is_empty()
                && calendar::lesson_spec(preset.name).is_some()
            {
                match google_sheets::fetch_access_token(
                    &client, &key, "https://www.googleapis.com/auth/calendar.events",
                ).await {
                    Ok(cal_token) => {
                        let (made, _) = calendar::create_lesson_events(
                            &client, &cal_token, preset.name, &repeat_lessons).await;
                        if made > 0 {
                            println!("  Kalender (Wiederbucher): {} Termin(e) eingetragen.", made);
                        }
                    }
                    Err(e) => eprintln!("  Kalender-Token fehlgeschlagen: {} — Wiederbucher-Termine nicht eingetragen.", e),
                }
            }
            if pending.is_empty() {
                println!("  Nichts zu tun.");
                continue;
            }
            for p in &pending {
                if p.email_only {
                    println!("    + [E-Mail] {} {} <{}>", p.first, p.last, p.email);
                } else {
                    println!("    + {} {} {}", p.number, p.first, p.last);
                }
            }
            if dry_run {
                println!("  --dry-run: kein Aufruf an WhatsApp, nichts gespeichert.");
                continue;
            }

            if mark_existing {
                let now = chrono::Utc::now().to_rfc3339();
                for p in &pending {
                    insert_contact(&conn, &p.jid, &p.number, &p.first, &p.last,
                                   Some(p.row_index), &now)?;
                }
                println!("  Markiert: {} Einträge als 'schon begrüsst' — KEIN WhatsApp-Versand.", pending.len());
                println!("  Künftige Runs senden nur an echte Neu-Anmeldungen.");
                return Ok(());
            }

            // Generate the last-N-days Zürichsee PNG by invoking our own binary's `svg --png`.
            // Reuses the existing chart pipeline rather than duplicating it.
            let image_path: Option<String> = if no_image_effective {
                None
            } else {
                let today = chrono::Local::now();
                let end_date = today.format("%Y-%m-%d").to_string();
                let start_date = (today - chrono::Duration::days(days)).format("%Y-%m-%d").to_string();
                let expected_png = format!("png/zurichsee_{}_{}.png", start_date, end_date);
                println!("  Erzeuge PNG der letzten {} Tage ({} → {})...", days, start_date, end_date);
                let self_exe = std::env::current_exe()?;
                let s = std::process::Command::new(&self_exe)
                    .args(["svg", "--start", &start_date, "--end", &end_date, "--png"])
                    .current_dir(env!("CARGO_MANIFEST_DIR"))
                    .status()?;
                if !s.success() {
                    eprintln!("  PNG-Erzeugung fehlgeschlagen (exit {:?}) — Abbruch.", s.code());
                    continue;
                }
                let abs = std::fs::canonicalize(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(&expected_png)
                )?;
                Some(abs.to_string_lossy().to_string())
            };

            let now = chrono::Utc::now().to_rfc3339();
            let mut results: Vec<ResultEntry> = Vec::new();
            // Erstkontakt läuft seit 18.07.2026 immer per E-Mail: WhatsApp
            // verwirft Nachrichten an Leute, die uns noch nie geschrieben
            // haben — still, ohne Quittung, und der Kontakt landete trotzdem
            // als "begrüsst" in der DB. WhatsApp nur noch auf Wunsch.
            let _ = force_email; // veraltet, siehe Flag-Doku
            if with_whatsapp {
            // Hand off to the Node helper via two temp files.
            let pid = std::process::id();
            let tmp = std::env::temp_dir();
            let job_path = tmp.join(format!("pegelstand-sync-job-{}.json", pid));
            let out_path = tmp.join(format!("pegelstand-sync-out-{}.json", pid));

            let job = Job {
                // E-Mail-only-Kontakte (ungültige Nummer) NIE an WhatsApp
                // übergeben — ihr JID ist synthetisch, kein echtes Gerät.
                contacts: pending.iter().filter(|p| !p.email_only).map(|p| JobContact {
                    number: &p.number, jid: &p.jid,
                    first_name: &p.first, last_name: &p.last,
                    date: &p.date,
                }).collect(),
                // Hinweis auf pump.zuerich/book nur, wenn keine /book-Buchung im
                // Lauf ist (eine Vorlage für alle Empfänger).
                welcome: Some(if book_hint_preset && !pending.iter().any(|p| p.from_book) {
                    format!("{}{}", welcome, BOOK_HINT)
                } else { welcome.clone() }),
                image_path: image_path.clone(),
                group_jid: preset.group_jid.map(|s| s.to_string()),
            };
            std::fs::write(&job_path, serde_json::to_string(&job)?)?;

            let script_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("whatsapp");
            if !script_dir.join("node_modules").exists() {
                println!("  Installiere WhatsApp-Abhängigkeiten...");
                let npm = ["/home/zeno/.nvm/versions/node/v22.22.2/bin/npm",
                           "/opt/homebrew/opt/node/bin/npm",
                           "/opt/homebrew/bin/npm",
                           "/usr/local/bin/npm"]
                    .iter().find(|p| std::path::Path::new(p).exists())
                    .unwrap_or(&"npm");
                let s = std::process::Command::new(npm).arg("install").current_dir(&script_dir).status()?;
                if !s.success() { eprintln!("  npm install fehlgeschlagen"); continue; }
            }

            let node = find_node();
            let mut cmd = std::process::Command::new(node);
            cmd.arg("check-and-send.mjs")
                .arg(&job_path)
                .arg(&out_path)
                .current_dir(&script_dir);
            if watch_delivery {
                // Node-Helper bleibt ~50s verbunden und beobachtet die Quittungen.
                cmd.env("WA_WATCH_DELIVERY", "1");
            }
            let status = cmd.status()?;
            let _ = std::fs::remove_file(&job_path);
            if !status.success() {
                eprintln!("  Node-Helper fehlgeschlagen (exit {:?})", status.code());
                continue;
            }

            let raw_out = std::fs::read_to_string(&out_path)?;
            let _ = std::fs::remove_file(&out_path);
            results = serde_json::from_str(&raw_out)?;

            let mut added = 0usize;
            let mut not_on_wa = 0usize;
            let mut dropped = 0usize;
            for r in &results {
                if !r.registered { not_on_wa += 1; continue; }
                // Nur als begrüsst markieren, wenn die Nachricht nachweislich
                // rausging (mindestens SERVER_ACK). Ohne Quittung hat WhatsApp
                // sie still verworfen — dann darf der Kontakt NICHT als erledigt
                // gelten, sonst wird er nie wieder angeschrieben.
                if !r.sent { dropped += 1; continue; }
                if let Some(p) = pending.iter().find(|p| p.number == r.number) {
                    insert_contact(&conn, &r.jid, &r.number, &p.first, &p.last,
                                   Some(p.row_index), &now)?;
                    if preset.greet_every_row { touch_contact(&conn, &r.jid, p.row_index, &now)?; }
                    added += 1;
                }
            }
            println!("  Hinzugefügt: {} (whatsapp/{})", added, db_file);
            if not_on_wa > 0 {
                println!("  Nicht auf WhatsApp: {}", not_on_wa);
            }
            if dropped > 0 {
                println!("  ⚠ {} Nachricht(en) ohne Quittung verworfen — nicht als begrüsst \
                          markiert, gehen gleich per E-Mail raus.", dropped);
            }
            if watch_delivery {
                println!("  Zustellung (Delivery-Quittungen):");
                for r in &results {
                    // Auch die verworfenen zeigen — gerade die sind interessant.
                    if !r.registered { continue; }
                    let s = r.delivery_status.unwrap_or(0);
                    let mark = if s >= 3 { "✓" } else if s >= 2 { "○" } else { "✗" };
                    let label = r.delivery.as_deref().unwrap_or("—");
                    let note = if s >= 3 { "zugestellt" }
                               else if s >= 2 { "vom Server angenommen, noch keine Geräte-Quittung" }
                               else { "verworfen — keine Quittung (nie zuerst geschrieben?)" };
                    println!("    {} {} — {} ({}) {}", mark, r.number, label, s, note);
                }
            }
            } // Ende WhatsApp-Versand (nur bei --with-whatsapp)

            // -------- E-Mail-Versand (Gmail API via ADC) --------
            //
            // Anmeldungen, die nicht auf WhatsApp erreichbar sind, bekommen die
            // Welcome-Nachricht (inkl. PNG, falls vorhanden) per E-Mail von
            // zdavatz@gmail.com. Erfolgreich gemailte Empfänger werden — wie
            // beim WhatsApp-Versand — in `contacts` als begrüsst markiert, damit
            // sie bei künftigen Runs nicht erneut angeschrieben werden.
            // E-Mail ist der Standard-Erstkontakt: alle Neu-Anmeldungen mit
            // E-Mail-Adresse werden angeschrieben — unabhängig davon, ob sie
            // auf WhatsApp registriert sind. "Registriert" heisst nämlich nicht
            // "erreichbar": WhatsApp verwirft Erst-Nachrichten stillschweigend.
            // Buchungen von pump.zuerich/book haben die Buchungsmail (mit Karte,
            // Gruppenchat, QR-Rechnung) schon von WordPress bekommen → keine
            // zweite Begrüssungsmail; nur als begrüsst markieren (WhatsApp und
            // Kalender laufen normal).
            if !dry_run {
                let mut n_book = 0usize;
                for p in pending.iter().filter(|p| p.from_book) {
                    insert_contact(&conn, &p.jid, &p.number, &p.first, &p.last, Some(p.row_index), &now)?;
                    n_book += 1;
                }
                if n_book > 0 {
                    println!("  pump.zuerich/book: {} Buchung(en) — Buchungsmail kam schon von WordPress, keine Begrüssungsmail.", n_book);
                }
            }
            let mailable: Vec<&Pending> = pending.iter()
                .filter(|p| p.email.contains('@') && !p.from_book)
                .collect();
            // Neu-Anmeldungen ohne E-Mail können wir nicht zuverlässig erreichen
            // — sichtbar machen, statt sie still als "begrüsst" zu markieren.
            let unreachable: Vec<&Pending> = pending.iter()
                .filter(|p| !p.email.contains('@'))
                .collect();
            if !unreachable.is_empty() {
                println!();
                println!("  ⚠ {} Neu-Anmeldung(en) ohne E-Mail-Adresse — bitte manuell kontaktieren:",
                         unreachable.len());
                for p in &unreachable {
                    println!("    – {} {} ({})", p.first, p.last, p.number);
                }
            }
            // Frisch per E-Mail begrüsste Empfänger — für die spätere
            // OneDrive-Mützen-Doc-Erzeugung (PP), damit der E-Mail-Erstkontakt
            // (Standard seit 18.07.2026) dieselben Dokumente erzeugt wie der
            // WhatsApp-Pfad.
            let mut mailed_recipients: Vec<&Pending> = Vec::new();
            // /book-Buchungen gelten als begrüsst (Buchungsmail von WordPress):
            // wie gemailte behandeln → Kalender, Gruppe (workshop), Mützen-Doc (pp).
            if !dry_run {
                mailed_recipients.extend(pending.iter().filter(|p| p.from_book));
            }
            if !mailable.is_empty() {
                let personalize = |tmpl: &str, p: &Pending| -> String {
                    let name = format!("{} {}", p.first, p.last);
                    tmpl.replace("{first}", &p.first)
                        .replace("{last}", &p.last)
                        .replace("{date}", &p.date)
                        .replace("{name}", name.trim())
                };
                println!();
                println!("  E-Mail (Erstkontakt): {} Empfänger, sende Welcome per E-Mail...",
                         mailable.len());
                match gmail::Mailer::autodetect(&client).await {
                    Ok(mailer) => {
                        println!("  Transport: {}", mailer.transport());
                        let from = "Zeno Davatz <zdavatz@gmail.com>";
                        // PNG einmal laden (für alle Empfänger wiederverwenden).
                        let img: Option<(String, Vec<u8>)> = image_path.as_ref().and_then(|p| {
                            match std::fs::read(p) {
                                Ok(bytes) => {
                                    let fname = std::path::Path::new(p)
                                        .file_name()
                                        .map(|f| f.to_string_lossy().to_string())
                                        .unwrap_or_else(|| "zuerichsee.png".to_string());
                                    Some((fname, bytes))
                                }
                                Err(e) => {
                                    eprintln!("    ! PNG nicht lesbar ({}): {} — sende ohne Anhang.", p, e);
                                    None
                                }
                            }
                        });
                        // Optionale E-Mail-Signatur aus einer gitignored Datei
                        // (whatsapp/email-signature.txt) — enthält ggf. eine
                        // private Telefonnummer und darf nicht committet werden.
                        // Platzhalter ({first} etc.) werden wie im Welcome-Text
                        // ersetzt. Fehlt die Datei, wird keine Signatur angehängt.
                        let signature: Option<String> = std::fs::read_to_string(
                            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                                .join("whatsapp/email-signature.txt"),
                        )
                        .ok()
                        .map(|s| s.trim_end().to_string())
                        .filter(|s| !s.is_empty());
                        // Optionaler WhatsApp-Invite aus einer gitignored Datei
                        // (whatsapp/email-wa-invite.txt) — seit 18.07.2026 der
                        // Gruppen-Einladungslink (vorher ein wa.me-Link mit der
                        // privaten Nummer). Beides darf nicht committet werden:
                        // ein Gruppenlink ist ein Zugang zur Gruppe.
                        // Zweck: WhatsApp verwirft Erst-Nachrichten an Leute, die
                        // uns noch nie geschrieben haben. Der Gruppenbeitritt hebt
                        // das auf — am 18.07.2026 nachgewiesen: zwei Personen traten
                        // der Gruppe bei, schrieben nie, und der DM kam mit
                        // DELIVERY_ACK (3) an. Ein Tipp auf den Link genügt also.
                        let wa_invite: Option<String> = std::fs::read_to_string(
                            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                                .join(format!("whatsapp/{}",
                                    preset.wa_invite_file.unwrap_or("email-wa-invite.txt"))),
                        )
                        .ok()
                        .map(|s| s.trim_end().to_string())
                        .filter(|s| !s.is_empty());
                        let mut mailed = 0usize;
                        for p in &mailable {
                            let mut body = personalize(&welcome, p);
                            // Nummer war ungültig: um Korrektur bitten, damit wir
                            // sie beim nächsten Mal per WhatsApp erreichen.
                            if p.email_only {
                                body.push_str("\n\nPS: Bei deiner Anmeldung war die Handynummer \
                                               unvollständig. Bitte schick mir deine korrekte \
                                               WhatsApp-Nummer kurz zurück, dann nehme ich dich \
                                               in die WhatsApp-Gruppe auf.");
                            }
                            // Anmeldung kam nicht über /book → künftig dort buchen.
                            if book_hint_preset && !p.from_book {
                                body.push_str(BOOK_HINT);
                            }
                            if let (true, Some(inv)) = (preset.append_wa_invite, &wa_invite) {
                                body.push_str("\n\n");
                                body.push_str(&personalize(inv, p));
                            }
                            if let Some(sig) = &signature {
                                body.push_str("\n\n");
                                body.push_str(&personalize(sig, p));
                            }
                            let subject = personalize(preset.email_subject, p);
                            let att = img.as_ref()
                                .map(|(f, b)| (f.as_str(), b.as_slice(), "image/png"));
                            match mailer.send(&client, from, &p.email, &subject, &body, att).await {
                                Ok(()) => {
                                    println!("    ✓ {} {} <{}> — E-Mail gesendet", p.first, p.last, p.email);
                                    insert_contact(&conn, &p.jid, &p.number, &p.first, &p.last,
                                                   Some(p.row_index), &now)?;
                                    if preset.greet_every_row { touch_contact(&conn, &p.jid, p.row_index, &now)?; }
                                    mailed_recipients.push(*p);
                                    mailed += 1;
                                }
                                Err(e) => eprintln!("    ✗ {} <{}>: {}", p.first, p.email, e),
                            }
                        }
                        println!("  E-Mail: {} gesendet (als begrüsst markiert).", mailed);
                    }
                    Err(e) => {
                        eprintln!("  E-Mail-Fallback nicht möglich: {}", e);
                        eprintln!("  Tipp: App-Passwort in ~/.config/pegelstand/gmail-app-password.txt \
                                   ablegen (2FA nötig, smtp.gmail.com), oder einmalig \
                                   `cargo run --release --bin gmail_auth` (dedizierter OAuth-Client).");
                    }
                }
            }

            // -------- Google Calendar: Lektions-Termin je frisch begrüsstem Schüler --------
            //
            // Varianten mit fixem Kurstag + Uhrzeit (pumper, indoor) bekommen
            // pro neu begrüsstem Schüler einen Eintrag auf Zenos Kalender:
            // Titel "Kurs – Vorname Nachname · Tel", Ort, Kurstag aus Spalte H.
            // Idempotent pro Nummer UND Tag (calendar::event_exists). Bereits
            // bekannte Wiederbucher hat der Block "Kalender (Wiederbucher)"
            // oben schon erledigt. Schnupper/PP/Events haben kein festes Datum.
            if calendar::lesson_spec(preset.name).is_some() {
                // Frisch begrüsste: per WhatsApp gesendet ∪ per E-Mail gemailt,
                // dedupliziert per row_index (wie beim OneDrive-Pfad unten).
                let mut greeted: Vec<&Pending> = results.iter()
                    .filter(|r| r.registered && r.sent)
                    .filter_map(|r| pending.iter().find(|p| p.number == r.number))
                    .collect();
                for &p in &mailed_recipients {
                    if !greeted.iter().any(|q| q.row_index == p.row_index) {
                        greeted.push(p);
                    }
                }
                // Nur Schüler mit parsebarem Kurstag (dd.mm.yyyy).
                let cal_targets: Vec<calendar::LessonTarget> = greeted.iter()
                    .filter_map(|p| {
                        chrono::NaiveDate::parse_from_str(p.date.trim(), "%d.%m.%Y").ok().map(|d| calendar::LessonTarget {
                            first: p.first.clone(),
                            last: p.last.clone(),
                            // E-Mail-only-Kontakte haben keine Nummer — der
                            // synthetische JID dient dann als Dedup-Tag.
                            phone: if p.number.is_empty() { p.jid.clone() } else { p.number.clone() },
                            day: d,
                        })
                    })
                    .collect();
                if !cal_targets.is_empty() {
                    println!();
                    println!("  Kalender: {} Lektions-Termin(e) eintragen ({})...",
                             cal_targets.len(), calendar::CAL_ID);
                    match google_sheets::fetch_access_token(
                        &client, &key, "https://www.googleapis.com/auth/calendar.events",
                    ).await {
                        Ok(cal_token) => {
                            let (made, skipped) = calendar::create_lesson_events(
                                &client, &cal_token, preset.name, &cal_targets).await;
                            if skipped > 0 {
                                println!("  Kalender: {} eingetragen, {} übersprungen (schon vorhanden).", made, skipped);
                            } else {
                                println!("  Kalender: {} eingetragen.", made);
                            }
                        }
                        Err(e) => eprintln!("  Kalender-Token fehlgeschlagen: {} — keine Termine eingetragen.", e),
                    }
                }
            }

            // -------- Gruppe: gemailte Teilnehmer direkt aufnehmen (z.B. workshop) --------
            //
            // Ohne --with-whatsapp läuft der Erstkontakt nur per E-Mail; Presets
            // mit `email_group_add` holen die frisch gemailten Teilnehmer
            // trotzdem gleich in ihre WhatsApp-Gruppe (bei --with-whatsapp
            // erledigt das check-and-send.mjs schon).
            if let (true, false, Some(gj)) = (preset.email_group_add, with_whatsapp, preset.group_jid) {
                let nums: Vec<String> = mailed_recipients.iter()
                    .filter(|p| !p.email_only && !p.number.is_empty())
                    .map(|p| p.number.trim_start_matches('+').to_string())
                    .collect();
                if !nums.is_empty() {
                    println!("  Gruppe: {} Teilnehmer in {} aufnehmen...", nums.len(), gj);
                    let script_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("whatsapp");
                    let st = std::process::Command::new(find_node())
                        .arg("add-to-group.mjs").arg(gj).args(&nums)
                        .current_dir(&script_dir)
                        .status();
                    match st {
                        Ok(s) if s.success() => {}
                        Ok(s) => eprintln!("  Gruppe: add-to-group fehlgeschlagen (exit {:?})", s.code()),
                        Err(e) => eprintln!("  Gruppe: add-to-group nicht startbar: {}", e),
                    }
                }
            }

            // -------- OneDrive: Mütze-Adress-Dokument generieren (nur PP) --------
            //
            // Für jeden frisch begrüssten Empfänger lade das Word-Template aus
            // OneDrive, ersetze {{NAME}}/{{STRASSE}}/{{ORT}} und lade die
            // personalisierte Kopie ins Zielverzeichnis. Wenn Spalte F als
            // "schon erhalten" geparst wird, wird das Dokument übersprungen.
            // Wenn unparsable, wird der rohe F-Wert als Strasse eingesetzt.
            if let (Some(item_id), Some(addr_col), Some(folder)) =
                (preset.docx_template_id, preset.address_col, preset.docx_target_folder)
            {
                let addr_idx = col_to_idx(addr_col)
                    .ok_or_else(|| format!("Adress-Spalte ungültig: {}", addr_col))?;
                // Frisch begrüsste Empfänger für die Doc-Erzeugung: sowohl per
                // WhatsApp gesendete (results) als auch per E-Mail gemailte.
                // Dedupliziert per row_index — ohne die E-Mail-Empfänger fehlten
                // die Mützen-Dokumente im E-Mail-Erstkontakt-Pfad (Standard).
                let mut sent_recipients: Vec<&Pending> = results.iter()
                    .filter(|r| r.registered && r.sent)
                    .filter_map(|r| pending.iter().find(|p| p.number == r.number))
                    .collect();
                for &p in &mailed_recipients {
                    if !sent_recipients.iter().any(|q| q.row_index == p.row_index) {
                        sent_recipients.push(p);
                    }
                }
                if !sent_recipients.is_empty() {
                    println!();
                    println!("  OneDrive: Mützen-Adress-Dokumente für {} Empfänger erzeugen...",
                             sent_recipients.len());
                    match onedrive::get_access_token(&client).await {
                        Ok(token) => {
                            match onedrive::download_item_by_id(&client, &token, item_id).await {
                                Ok(template) => {
                                    let mut docs_made = 0usize;
                                    let mut docs_skipped = 0usize;
                                    let mut docs_failed = 0usize;
                                    for p in &sent_recipients {
                                        let row = match rows.get(p.row_index as usize - 1) {
                                            Some(r) => r,
                                            None => continue,
                                        };
                                        let raw_addr = row.get(addr_idx).map(|s| s.as_str()).unwrap_or("");
                                        let parsed = parse_address(raw_addr);
                                        let (street, city, note) = match parsed {
                                            AddressParse::Parsed { street, city } => (street, city, None),
                                            AddressParse::AlreadyReceived(_) => {
                                                println!("    – {} {}: Mütze bereits erhalten — überspringe.",
                                                         p.first, p.last);
                                                docs_skipped += 1;
                                                continue;
                                            }
                                            AddressParse::Empty => {
                                                println!("    – {} {}: keine Adresse — überspringe.",
                                                         p.first, p.last);
                                                docs_skipped += 1;
                                                continue;
                                            }
                                            AddressParse::Unparsable(raw) => {
                                                println!("    ! {} {}: Adresse unklar, roh eingesetzt: {:?}",
                                                         p.first, p.last, raw);
                                                (raw, String::new(), Some("unparsable"))
                                            }
                                        };
                                        let name = format!("{} {}", p.first, p.last).trim().to_string();
                                        let repls: [(&str, &str); 3] = [
                                            ("{{NAME}}", &name),
                                            ("{{STRASSE}}", &street),
                                            ("{{ORT}}", &city),
                                        ];
                                        let new_doc = match docx_label::replace_placeholders(&template, &repls) {
                                            Ok(d) => d,
                                            Err(e) => {
                                                eprintln!("    ✗ {}: DOCX-Erzeugung fehlgeschlagen: {}", name, e);
                                                docs_failed += 1;
                                                continue;
                                            }
                                        };
                                        let filename = format!("{}.docx", sanitize_filename(&name));
                                        match onedrive::upload_to_folder(&client, &token, folder, &filename, &new_doc).await {
                                            Ok(_url) => {
                                                let tag = note.map(|n| format!(" ({})", n)).unwrap_or_default();
                                                println!("    ✓ {} → OneDrive: {}{}", name, filename, tag);
                                                docs_made += 1;
                                            }
                                            Err(e) => {
                                                eprintln!("    ✗ {}: Upload fehlgeschlagen: {}", name, e);
                                                docs_failed += 1;
                                            }
                                        }
                                    }
                                    println!("  OneDrive: {} erstellt, {} übersprungen, {} fehlgeschlagen.",
                                             docs_made, docs_skipped, docs_failed);
                                }
                                Err(e) => eprintln!("  OneDrive: Template-Download fehlgeschlagen: {}", e),
                            }
                        }
                        Err(e) => eprintln!("  OneDrive: Login fehlgeschlagen ({}). Begrüssung ist trotzdem durch.", e),
                    }
                }
            }
            } // Ende Preset-Schleife — "welcome" durchsucht beide Sheets
        }

        Commands::Whatsapp(sub) => {
            let script_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("whatsapp");
            let node = ["/opt/homebrew/opt/node/bin/node", "/opt/homebrew/bin/node", "/usr/local/bin/node"]
                .iter().find(|p| std::path::Path::new(p).exists())
                .unwrap_or(&"node");

            // Check if npm dependencies are installed
            if !script_dir.join("node_modules").exists() {
                println!("  Installiere WhatsApp-Abhängigkeiten...");
                let npm = ["/opt/homebrew/opt/node/bin/npm", "/opt/homebrew/bin/npm", "/usr/local/bin/npm"]
                    .iter().find(|p| std::path::Path::new(p).exists())
                    .unwrap_or(&"npm");
                let status = std::process::Command::new(npm)
                    .arg("install")
                    .current_dir(&script_dir)
                    .status()?;
                if !status.success() {
                    eprintln!("  npm install fehlgeschlagen");
                    return Ok(());
                }
            }

            let (script, args): (&str, Vec<&str>) = match &sub {
                WhatsappCommands::Login => ("login.mjs", vec![]),
                WhatsappCommands::Groups => ("list-groups.mjs", vec![]),
                WhatsappCommands::Leave { jid } => ("leave-group.mjs", vec![jid.as_str()]),
            };

            let status = std::process::Command::new(node)
                .arg(script)
                .args(&args)
                .current_dir(&script_dir)
                .status()?;
            if !status.success() {
                eprintln!("  Fehler (exit code {:?})", status.code());
            }
        }
    }

    Ok(())
}
