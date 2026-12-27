//! Buchungen von pump.zuerich/book (WordPress-Plugin `pumptsueri-book`) in die
//! Anmelde-Sheets übernehmen, damit `welcome` sie wie Formularanmeldungen
//! begrüsst (WhatsApp, Mail, Kalender, Archiv).
//!
//! - Quelle: `GET https://pump.zuerich/wp-json/ptbook/v1/buchungen?seit_id=N&angebot=X`
//!   mit Kopfzeile `X-PTBook-Token` (Token aus «Buchungen → Einstellungen»,
//!   lokal in `~/.config/pegelstand/ptbook-token.txt`, nie im Repo).
//! - Stand (zuletzt übernommene Buchungs-ID je Angebot):
//!   `~/.config/pegelstand/ptbook-state.json`.
//! - Eine Zeile je Buchung (Kontaktperson; weitere Teilnehmer im Kommentar),
//!   Werte RAW, Datum `TT.MM.JJJJ` wie die Formulare.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;

const API: &str = "https://pump.zuerich/wp-json/ptbook/v1/buchungen";

/// Kennzeichen im Kommentar jeder importierten Zeile: `welcome` erkennt daran
/// /book-Buchungen (die haben schon die Buchungsmail von WordPress → keine
/// zweite Begrüssungsmail).
pub const MARKER: &str = "pump.zuerich/book ";

#[derive(Debug, Deserialize)]
pub struct Teilnehmer {
    pub vorname: String,
    pub nachname: String,
    #[serde(default)]
    pub alter: u32,
    #[serde(default)]
    pub groesse: u32,
    #[serde(default)]
    pub gewicht: u32,
    #[serde(default)]
    pub geschlecht: String,
    #[serde(default)]
    pub eigenes_material: bool,
    #[serde(default)]
    pub wetsuit: bool,
}

#[derive(Debug, Deserialize)]
pub struct Buchung {
    pub id: u64,
    pub nummer: String,
    pub angebot: String,
    pub datum: String,
    #[serde(default)]
    pub titel: String,
    pub vorname: String,
    pub nachname: String,
    pub email: String,
    pub mobile: String,
    #[serde(default)]
    pub bemerkung: String,
    #[serde(default)]
    pub strasse: String,
    #[serde(default)]
    pub plz: String,
    #[serde(default)]
    pub ort_kunde: String,
    /// Zusatzangaben (Cap: ausruestung, farbe, video, nummer).
    #[serde(default)]
    pub extra: std::collections::BTreeMap<String, String>,
    pub erstellt: String,
    #[serde(default)]
    pub teilnehmer: Vec<Teilnehmer>,
}

fn config_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config/pegelstand")
}

fn token() -> Option<String> {
    let t = std::fs::read_to_string(config_dir().join("ptbook-token.txt")).ok()?;
    let t = t.trim().to_string();
    (!t.is_empty()).then_some(t)
}

fn state_path() -> PathBuf {
    config_dir().join("ptbook-state.json")
}

fn load_state() -> BTreeMap<String, u64> {
    std::fs::read_to_string(state_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_state(s: &BTreeMap<String, u64>) {
    let _ = std::fs::create_dir_all(config_dir());
    if let Ok(j) = serde_json::to_string_pretty(s) {
        let _ = std::fs::write(state_path(), j);
    }
}

/// `2027-01-08` → `08.01.2027`.
fn ch_datum(iso: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    if p.len() == 3 { format!("{}.{}.{}", p[2], p[1], p[0]) } else { iso.to_string() }
}

/// `2026-12-27 15:40:12` → `27.12.2026 15:40:12` (wie der Formular-Zeitstempel).
fn ch_zeitstempel(mysql: &str) -> String {
    let (d, t) = mysql.split_once(' ').unwrap_or((mysql, ""));
    format!("{} {}", ch_datum(d), t).trim().to_string()
}

fn kommentar(b: &Buchung) -> String {
    let namen: Vec<String> = b.teilnehmer.iter().map(|t| {
        let mut opt = Vec::new();
        if t.eigenes_material { opt.push(if b.angebot == "see" { "eigenes Board" } else { "eigenes Material" }); }
        if t.wetsuit { opt.push("Neopren"); }
        let mut n = format!("{} {}", t.vorname, t.nachname).trim().to_string();
        if t.alter > 0 {
            n.push_str(&format!(" {}J/{}cm/{}kg/{}", t.alter, t.groesse, t.gewicht, t.geschlecht));
        }
        if opt.is_empty() { n } else { format!("{} ({})", n, opt.join(", ")) }
    }).collect();
    let mut s = format!("{}{} · {} Pers.: {}", MARKER, b.nummer, b.teilnehmer.len(), namen.join(", "));
    if !b.bemerkung.trim().is_empty() {
        s.push_str(" · ");
        s.push_str(b.bemerkung.trim());
    }
    s
}

/// Sheet-Zeile für das Preset. `None` = diese Buchung passt nicht in dieses Sheet.
fn zeile(preset: &str, b: &Buchung, workshop_datum: Option<&str>) -> Option<Vec<String>> {
    let ts = ch_zeitstempel(&b.erstellt);
    // Körperdaten der ersten Person (Kontaktperson) in die Formularspalten;
    // alle Personen stehen zusätzlich im Kommentar.
    let zahl = |f: fn(&Teilnehmer) -> u32| b.teilnehmer.first().map(f).filter(|&v| v > 0).map(|v| v.to_string()).unwrap_or_default();
    let (alter, groesse, gewicht) = (zahl(|t| t.alter), zahl(|t| t.groesse), zahl(|t| t.gewicht));
    let datum = ch_datum(&b.datum);
    match preset {
        // Formularantworten 1: A Zeitstempel, B E-Mail, C Vorname, D Nachname,
        // E Mobile, F Alter, G Gewicht, H Datum, I empfohlen durch.
        "indoor" => Some(vec![ts, b.email.clone(), b.vorname.clone(), b.nachname.clone(), b.mobile.clone(),
            alter, gewicht, datum, kommentar(b)]),
        // Antwort: A Zeitstempel, B E-Mail, C Mobile, D Nachname, E Gewicht,
        // F Grösse, G Alter, H Datum, I Material, J Vorname, K Empfehlung.
        "pumper" => {
            let material: Vec<String> = b.teilnehmer.iter().map(|t| {
                let mut m = vec![if t.eigenes_material { "eigenes Board" } else { "Board+Foil" }];
                if t.wetsuit { m.push("Neopren"); }
                format!("{}: {}", t.vorname, m.join(" + "))
            }).collect();
            Some(vec![ts, b.email.clone(), b.mobile.clone(), b.nachname.clone(), gewicht, groesse,
                alter, datum, material.join("; "), b.vorname.clone(), kommentar(b)])
        }
        // Workshop: A Zeitstempel, B E-Mail, C Nachname, D Vorname, E Mobile,
        // F Stadt, G Raum, H Kommentar. Der Welcome-Text des Presets nennt ein
        // festes Datum — nur Buchungen für genau diesen Workshop übernehmen.
        // Power Pumper (Formularantworten 1): A Zeitstempel, B Name, C Surname,
        // D Mobile, E Equipment, F Adresse, G Farbe, H Video, I Email,
        // J Zustimmung, K Nummer.
        "pp" => {
            let x = |k: &str| b.extra.get(k).cloned().unwrap_or_default();
            let adresse = format!("{}, {} {}", b.strasse.trim(), b.plz.trim(), b.ort_kunde.trim());
            Some(vec![ts, b.vorname.clone(), b.nachname.clone(), b.mobile.clone(), x("ausruestung"), adresse,
                x("farbe"), x("video"), b.email.clone(), format!("Yes · {}", kommentar(b)), x("nummer")])
        }
        "workshop" if workshop_datum == Some(b.datum.as_str()) => Some(vec![ts, b.email.clone(), b.nachname.clone(),
            b.vorname.clone(), b.mobile.clone(), "Zürich".into(), String::new(), kommentar(b)]),
        _ => None,
    }
}

/// Holt neue Buchungen für `preset` (indoor → angebot indoor, pumper → see,
/// workshop → workshop) und hängt sie an `tab` an. Gibt die Anzahl
/// übernommener Buchungen zurück. Ohne Token: nichts tun.
pub async fn import(
    client: &reqwest::Client,
    sheets_token: &str,
    spreadsheet_id: &str,
    tab: &str,
    preset: &str,
    workshop_datum: Option<&str>,
) -> Result<usize, Box<dyn std::error::Error>> {
    let angebot = match preset {
        "indoor" => "indoor",
        "pumper" => "see",
        "workshop" => "workshop",
        "pp" => "cap",
        _ => return Ok(0),
    };
    let Some(tok) = token() else { return Ok(0) };
    let mut state = load_state();
    let seit = state.get(angebot).copied().unwrap_or(0);
    let resp = client
        .get(API)
        // `_` = Cache-Buster gegen den WordPress.com-Edge-Cache.
        .query(&[("seit_id", seit.to_string()), ("angebot", angebot.to_string()),
            ("_", chrono::Utc::now().timestamp_millis().to_string())])
        .header("Cache-Control", "no-cache")
        .header("X-PTBook-Token", tok)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("pump.zuerich/book: HTTP {} beim Abholen der Buchungen", status).into());
    }
    let buchungen: Vec<Buchung> = resp.json().await?;
    if buchungen.is_empty() {
        return Ok(0);
    }
    let mut values = Vec::new();
    let mut max_id = seit;
    for b in &buchungen {
        max_id = max_id.max(b.id);
        match zeile(preset, b, workshop_datum) {
            Some(z) => {
                println!("  Buchung {} ({} {}) → '{}'", b.nummer, b.titel, ch_datum(&b.datum), tab);
                values.push(z);
            }
            None => eprintln!("  Buchung {} ({} {}) passt nicht zum Preset '{}' — nicht übernommen, bitte von Hand begrüssen.", b.nummer, b.titel, ch_datum(&b.datum), preset),
        }
    }
    if !values.is_empty() {
        let range = format!("'{}'!A:K", tab);
        crate::google_sheets::append_values(client, sheets_token, spreadsheet_id, &range, &values).await?;
    }
    state.insert(angebot.to_string(), max_id);
    save_state(&state);
    Ok(values.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(angebot: &str, datum: &str) -> Buchung {
        Buchung {
            id: 7, nummer: "2027-0007".into(), angebot: angebot.into(), datum: datum.into(), titel: "T".into(),
            vorname: "Erika".into(), nachname: "Muster".into(), email: "erika@example.org".into(),
            mobile: "+41 79 000 00 00".into(), bemerkung: String::new(), strasse: String::new(), plz: String::new(),
            ort_kunde: String::new(), extra: Default::default(), erstellt: "2026-12-27 15:40:12".into(),
            teilnehmer: vec![Teilnehmer { vorname: "Erika".into(), nachname: "Muster".into(), alter: 40, groesse: 170, gewicht: 65,
                geschlecht: "w".into(), eigenes_material: true, wetsuit: false }],
        }
    }

    #[test]
    fn daten() {
        assert_eq!(ch_datum("2027-01-08"), "08.01.2027");
        assert_eq!(ch_zeitstempel("2026-12-27 15:40:12"), "27.12.2026 15:40:12");
    }

    #[test]
    fn zeilen() {
        let z = zeile("indoor", &b("indoor", "2027-01-08"), None).unwrap();
        assert_eq!(z[2], "Erika");
        assert_eq!(z[7], "08.01.2027");
        assert_eq!((z[5].as_str(), z[6].as_str()), ("40", "65"));
        assert!(z[8].contains("eigenes Material"));
        let z = zeile("pumper", &b("see", "2027-05-13"), None).unwrap();
        assert_eq!((z[2].as_str(), z[9].as_str(), z[7].as_str()), ("+41 79 000 00 00", "Erika", "13.05.2027"));
        assert_eq!((z[4].as_str(), z[5].as_str(), z[6].as_str()), ("65", "170", "40"));
        let mut c = b("cap", "2026-12-27");
        c.strasse = "Musterweg 1".into(); c.plz = "8000".into(); c.ort_kunde = "Zürich".into();
        c.extra.insert("farbe".into(), "Pink".into());
        let z = zeile("pp", &c, None).unwrap();
        assert_eq!((z[1].as_str(), z[5].as_str(), z[6].as_str()), ("Erika", "Musterweg 1, 8000 Zürich", "Pink"));
        assert!(z[9].contains(MARKER));
        assert!(zeile("workshop", &b("workshop", "2027-06-26"), Some("2027-01-09")).is_none());
        assert!(zeile("workshop", &b("workshop", "2027-01-09"), Some("2027-01-09")).is_some());
    }
}
