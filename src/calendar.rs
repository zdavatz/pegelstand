//! Minimal Google Calendar v3 write client for the `welcome` flow.
//!
//! Auth is the same service account as Sheets (`google_sheets::fetch_access_token`
//! with the `calendar.events` scope). The target calendar must be shared with
//! the SA's e-mail as "Änderungen an Terminen vornehmen"; the Calendar API must
//! be enabled in the `pegelstand` GCP project. Both are one-time steps.
//!
//! Every event we create carries `extendedProperties.private.pegelstand_phone`
//! so re-runs (e.g. a contact deleted from the DB and greeted again) stay
//! idempotent via `event_exists` (one event per phone and day), so a repeat
//! booker gets a new event for each new lesson date but never a duplicate.

use reqwest::Client;
use serde_json::Value;

const BASE: &str = "https://www.googleapis.com/calendar/v3";

/// True if an event tagged with `phone` already exists on `day` (YYYY-MM-DD).
pub async fn event_exists(
    client: &Client,
    token: &str,
    cal_id: &str,
    day: &str,
    phone: &str,
) -> Result<bool, Box<dyn std::error::Error>> {
    let url = format!("{}/calendars/{}/events", BASE, urlencode(cal_id));
    let resp = client
        .get(&url)
        .bearer_auth(token)
        .query(&[
            ("privateExtendedProperty", format!("pegelstand_phone={}", phone)),
            ("timeMin", format!("{}T00:00:00Z", day)),
            ("timeMax", format!("{}T23:59:59Z", day)),
            ("singleEvents", "true".to_string()),
        ])
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        let t = resp.text().await.unwrap_or_default();
        return Err(format!("Calendar list fehlgeschlagen ({}): {}", status, t).into());
    }
    let v: Value = resp.json().await?;
    Ok(v.get("items")
        .and_then(|i| i.as_array())
        .map_or(false, |a| !a.is_empty()))
}

/// Insert one event; `body` is the full Calendar event resource.
pub async fn insert_event(
    client: &Client,
    token: &str,
    cal_id: &str,
    body: &Value,
) -> Result<(), Box<dyn std::error::Error>> {
    let url = format!("{}/calendars/{}/events", BASE, urlencode(cal_id));
    let resp = client.post(&url).bearer_auth(token).json(body).send().await?;
    let status = resp.status();
    if !status.is_success() {
        let t = resp.text().await.unwrap_or_default();
        return Err(format!("Calendar insert fehlgeschlagen ({}): {}", status, t).into());
    }
    Ok(())
}

/// One lesson to put on the calendar.
pub struct LessonTarget {
    pub first: String,
    pub last: String,
    /// E.164 number, or the synthetic `email:` jid for e-mail-only contacts.
    pub phone: String,
    pub day: chrono::NaiveDate,
}

/// (start, end, location, label) for variants with a fixed lesson slot,
/// local time Europe/Zurich. Variants without a fixed date return None.
pub fn lesson_spec(variant: &str) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    match variant {
        "pumper" => Some(("07:00", "08:00", "Zürichsee, Pump Tiefenbrunnen, Zürich", "Pumpfoil")),
        "indoor" => Some(("12:15", "13:15", "SSA Riedtli, Riedtlistrasse 41, 8006 Zürich", "Indoor Pumpen")),
        _ => None,
    }
}

pub const CAL_ID: &str = "zdavatz@gmail.com";

/// Insert one event per target unless one tagged with the same phone already
/// exists on that day. Prints one line per created event; returns
/// (created, skipped).
pub async fn create_lesson_events(
    client: &Client,
    token: &str,
    variant: &str,
    targets: &[LessonTarget],
) -> (usize, usize) {
    let Some((cstart, cend, clocation, clabel)) = lesson_spec(variant) else { return (0, 0) };
    let mut made = 0usize;
    let mut skipped = 0usize;
    for t in targets {
        let day = t.day.format("%Y-%m-%d").to_string();
        match event_exists(client, token, CAL_ID, &day, &t.phone).await {
            Ok(true) => { skipped += 1; continue; }
            Ok(false) => {}
            Err(e) => eprintln!("    ! Dedup-Check für {} {} fehlgeschlagen: {} — trage trotzdem ein.",
                                t.first, t.last, e),
        }
        let name = format!("{} {}", t.first, t.last);
        let name = name.trim();
        // Nummer nur im Titel, wenn es eine echte ist.
        let summary = if t.phone.starts_with('+') {
            format!("{} – {} · {}", clabel, name, t.phone)
        } else {
            format!("{} – {}", clabel, name)
        };
        let body = serde_json::json!({
            "summary": summary,
            "location": clocation,
            "description": format!(
                "{}\nTel: {}\nKurs: {}\n(automatisch aus pegelstand welcome {})",
                name, t.phone, clabel, variant),
            "start": {"dateTime": format!("{}T{}:00", day, cstart), "timeZone": "Europe/Zurich"},
            "end":   {"dateTime": format!("{}T{}:00", day, cend),   "timeZone": "Europe/Zurich"},
            "reminders": {"useDefault": true},
            "extendedProperties": {"private": {
                "pegelstand": "welcome",
                "pegelstand_variant": variant,
                "pegelstand_phone": t.phone,
            }},
        });
        match insert_event(client, token, CAL_ID, &body).await {
            Ok(()) => {
                println!("    ✓ {} {} — {} {}", t.first, t.last, day, cstart);
                made += 1;
            }
            Err(e) => eprintln!("    ✗ {} {}: {}", t.first, t.last, e),
        }
    }
    (made, skipped)
}

/// Calendar IDs are e-mail addresses — escape the reserved characters that
/// may appear in one so they survive inside the URL path.
fn urlencode(s: &str) -> String {
    s.replace('%', "%25")
        .replace('@', "%40")
        .replace('/', "%2F")
        .replace(':', "%3A")
}
