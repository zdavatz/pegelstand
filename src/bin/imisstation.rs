// IMIS-Station — PDF-Steckbrief einer SLF-Messstation mit Lagekarte.
//
// Holt Stammdaten + die Messwerte der letzten 24 h aus der öffentlichen
// SLF-Measurement-API und zeichnet alles auf EINE swisstopo-Landeskarte (mit
// Höhenkurven, Zoom 13, A4 quer): Hauptstation, alle IMIS-Stationen im Umkreis
// von 6 km (am Ofenpass also auch OFE1 Piz Dora) und — wo ein Skigebiet bekannt
// ist (`ski_area`) — die Skilifte aus OpenStreetMap (Overpass) in Pink, am
// Ofenpass das Skigebiet Minschuns. Kacheln aus dem öffentlichen
// geo.admin.ch-WMTS (Web Mercator), eine Zoomstufe feiner geholt → scharf bei 2×.
//
//   cargo run --release --bin imisstation              # OFE2 Murtaröl, Val Müstair
//   cargo run --release --bin imisstation -- OFE1      # andere IMIS-Station als Hauptstation
//   cargo run --release --bin imisstation -- OFE2 --out schnee/x.pdf

use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use base64::Engine;
use genpdf::elements::{Break, Image, LinearLayout, Paragraph, TableLayout};
use genpdf::style::{Color, Style};
use genpdf::Alignment;

const DEFAULT_FONT_DIR: &str = "/usr/share/fonts/dejavu";
const OUT_DIR: &str = "schnee";
const API: &str = "https://measurement-api.slf.ch/public/api/imis";
const TILE: f64 = 256.0;
// Kartenausschnitt in Kartenpixeln (gerendert 2×) → im PDF 170 × 80 mm.

const INK: Color = Color::Rgb(0x1a, 0x1a, 0x1a);
const ACCENT: Color = Color::Rgb(0x0d, 0x47, 0x6b);
const GOLD: Color = Color::Rgb(0x9a, 0x7b, 0x2e);
const GREY: Color = Color::Rgb(0x55, 0x55, 0x55);
const LINKCOL: Color = Color::Rgb(0x12, 0x5a, 0x9c);
/// Reservierte Schriftgrösse für Link-Zeilen (sonst nirgends verwendet) — `add_links()`
/// findet die Zeilen daran im fertigen PDF und legt /Link-Annotationen darüber.
const LINK_FONT_SIZE: u8 = 9;
const A4_LANDSCAPE_W_PT: f64 = 841.89;

/// Links einer Station: SLF-Stationsbeschrieb (PDF), Lage auf map.geo.admin.ch.
fn station_links(st: &Station) -> Vec<(String, String)> {
    let (e, n) = wgs84_to_lv95(st.lat, st.lon);
    vec![
        (format!("→ SLF-Stationsbeschrieb {} (PDF)", st.code), format!("https://stationdocu.slf.ch/pdf/IMIS_{}_DE.pdf", st.code)),
        (
            format!("→ {} auf map.geo.admin.ch", st.code),
            format!("https://map.geo.admin.ch/?lang=de&E={e:.0}&N={n:.0}&zoom=8&crosshair=marker"),
        ),
        (format!("→ Messwerte {} letzte 24 h (JSON, SLF-API)", st.code), format!("{API}/station/{}/measurements", st.code)),
    ]
}

struct Station {
    code: String,
    label: String,
    lat: f64,
    lon: f64,
    elevation: f64,
    kind: String,
    canton: String,
}

/// Ortsangabe für bekannte Stationen (die SLF-API liefert nur den Stationsnamen).
fn region(code: &str) -> &'static str {
    match code {
        "OFE2" => "bei Buffalora, Ofenpass",
        "OFE1" => "Piz Dora, ob Fuldera / Val Müstair",
        _ => "IMIS-Messnetz",
    }
}

// ---- Geo ------------------------------------------------------------------

/// Web-Mercator: (lon,lat) → globale Pixelkoordinate bei Zoom z (256er-Kacheln).
fn lonlat_to_px(lon: f64, lat: f64, z: u32) -> (f64, f64) {
    let n = 2f64.powi(z as i32);
    let x = (lon + 180.0) / 360.0 * n * TILE;
    let lr = lat.to_radians();
    let y = (1.0 - (lr.tan() + 1.0 / lr.cos()).ln() / PI) / 2.0 * n * TILE;
    (x, y)
}

fn meters_per_px(lat: f64, z: u32) -> f64 {
    156_543.033_928_041 * lat.to_radians().cos() / 2f64.powi(z as i32)
}

/// WGS84 → LV95 (swisstopo-Näherungsformel, Genauigkeit ~1 m).
fn wgs84_to_lv95(lat: f64, lon: f64) -> (f64, f64) {
    let p = (lat * 3600.0 - 169_028.66) / 10_000.0;
    let l = (lon * 3600.0 - 26_782.5) / 10_000.0;
    let e = 2_600_072.37 + 211_455.93 * l - 10_938.51 * l * p - 0.36 * l * p * p - 44.54 * l.powi(3);
    let n = 1_200_147.07 + 308_807.95 * p + 3_745.25 * l * l + 76.63 * p * p - 194.56 * l * l * p
        + 119.79 * p.powi(3);
    (e, n)
}

// ---- Karte ----------------------------------------------------------------

async fn fetch_tile(client: &reqwest::Client, z: u32, x: i64, y: i64) -> Option<Vec<u8>> {
    let url = format!(
        "https://wmts.geo.admin.ch/1.0.0/ch.swisstopo.pixelkarte-farbe/default/current/3857/{z}/{x}/{y}.jpeg"
    );
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.bytes().await.ok().map(|b| b.to_vec())
}

/// Kartenausschnitt um die Station: Landeskarte-Kacheln + Marker + Massstab.
/// Gibt RGB-Pixel (2× gerendert) zurück.
/// `marks[0]` ist die Hauptstation (rot), weitere Stationen blau.
/// Skilift aus OpenStreetMap (`aerialway=*`), Punkte als (lat, lon).
struct Lift {
    name: String,
    pts: Vec<(f64, f64)>,
}

impl Lift {
    fn length_m(&self) -> f64 {
        self.pts
            .windows(2)
            .map(|w| {
                let dy = (w[1].0 - w[0].0) * 111_320.0;
                let dx = (w[1].1 - w[0].1) * 111_320.0 * w[0].0.to_radians().cos();
                (dx * dx + dy * dy).sqrt()
            })
            .sum()
    }
}

/// Alle Lifte im Umkreis `radius_m` um (lat, lon) via Overpass. Fehler → leer (Karte ohne Lifte).
async fn fetch_lifts(client: &reqwest::Client, lat: f64, lon: f64, radius_m: f64) -> Vec<Lift> {
    let q = format!(
        "[out:json][timeout:50];way[\"aerialway\"~\"^(t-bar|j-bar|platter|rope_tow|drag_lift|chair_lift|gondola|cable_car|mixed_lift|magic_carpet)$\"](around:{radius_m:.0},{lat},{lon});out geom tags;"
    );
    // Overpass ist oft überlastet → zwei Server, je zwei Versuche.
    let mut last_err = String::new();
    let mut found: Option<serde_json::Value> = None;
    'outer: for url in ["https://overpass-api.de/api/interpreter", "https://overpass.kumi.systems/api/interpreter"] {
        for _ in 0..2 {
            let r = async {
                client
                    .post(url)
                    .form(&[("data", q.as_str())])
                    .timeout(std::time::Duration::from_secs(60))
                    .send()
                    .await?
                    .error_for_status()?
                    .json::<serde_json::Value>()
                    .await
            }
            .await;
            match r {
                Ok(v) if v["elements"].is_array() => {
                    found = Some(v);
                    break 'outer;
                }
                Ok(_) => last_err = format!("{url}: keine elements"),
                Err(e) => last_err = format!("{url}: {e}"),
            }
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        }
    }
    let Some(v) = found else {
        eprintln!("  Warnung: Lifte (Overpass) nicht geladen: {last_err}");
        return Vec::new();
    };
    v["elements"]
        .as_array()
        .map(|els| {
            els.iter()
                .filter_map(|e| {
                    let pts: Vec<(f64, f64)> = e["geometry"]
                        .as_array()?
                        .iter()
                        .filter_map(|g| Some((g["lat"].as_f64()?, g["lon"].as_f64()?)))
                        .collect();
                    (pts.len() >= 2).then(|| Lift { name: e["tags"]["name"].as_str().unwrap_or("").to_string(), pts })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Ortsangabe zum Skigebiet in der Übersichtskarte (nur wo bekannt).
fn ski_area(code: &str) -> Option<&'static str> {
    match code {
        "OFE1" | "OFE2" => Some("Skigebiet Minschuns"),
        _ => None,
    }
}

async fn render_map(
    client: &reqwest::Client,
    center: (f64, f64),
    marks: &[&Station],
    lifts: &[Lift],
    winds: &[(f64, f64, NightWind)],
    zoom: u32,
    map_w: f64,
    map_h: f64,
    caption: &str,
) -> Result<(Vec<u8>, u32, u32)> {
    let (sx, sy) = lonlat_to_px(center.1, center.0, zoom);
    let cx0 = sx - map_w / 2.0;
    let cy0 = sy - map_h / 2.0;
    // Kacheln eine Stufe feiner (halbe Grösse) → beim 2×-Rendern scharf.
    let tz = zoom + 1;
    let n = 2i64.pow(tz);
    let half = TILE / 2.0;
    let engine = base64::engine::general_purpose::STANDARD;

    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{map_w}\" height=\"{map_h}\" viewBox=\"0 0 {map_w} {map_h}\">\n\
         <rect width=\"{map_w}\" height=\"{map_h}\" fill=\"#eeeeee\"/>\n"
    );
    for tx in (cx0 / half).floor() as i64..=((cx0 + map_w) / half).floor() as i64 {
        for ty in (cy0 / half).floor() as i64..=((cy0 + map_h) / half).floor() as i64 {
            if tx < 0 || ty < 0 || tx >= n || ty >= n {
                continue;
            }
            if let Some(bytes) = fetch_tile(client, tz, tx, ty).await {
                s.push_str(&format!(
                    "<image x=\"{:.1}\" y=\"{:.1}\" width=\"{half}\" height=\"{half}\" href=\"data:image/jpeg;base64,{}\"/>\n",
                    tx as f64 * half - cx0,
                    ty as f64 * half - cy0,
                    engine.encode(&bytes)
                ));
            }
        }
    }

    // Lifte in Pink: weisse Kontur + pinke Linie, Stationen als Punkte; lange Lifte beschriftet.
    const PINK: &str = "#e6007e";
    for l in lifts {
        let pts: Vec<(f64, f64)> = l
            .pts
            .iter()
            .map(|&(la, lo)| {
                let (px, py) = lonlat_to_px(lo, la, zoom);
                (px - cx0, py - cy0)
            })
            .collect();
        let d = pts.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect::<Vec<_>>().join(" ");
        s.push_str(&format!(
            "<polyline points=\"{d}\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"7\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>\n\
             <polyline points=\"{d}\" fill=\"none\" stroke=\"{PINK}\" stroke-width=\"4\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>\n"
        ));
        for &(x, y) in [pts[0], pts[pts.len() - 1]].iter() {
            s.push_str(&format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"4\" fill=\"{PINK}\" stroke=\"#ffffff\" stroke-width=\"1.5\"/>\n"));
        }
        if !l.name.is_empty() && l.length_m() >= 500.0 {
            // Beschriftung an der Bergstation (oberes Ende = kleineres y).
            let (x, y) = if pts[0].1 < pts[pts.len() - 1].1 { pts[0] } else { pts[pts.len() - 1] };
            s.push_str(&format!(
                "<g font-family=\"DejaVu Sans, sans-serif\" font-weight=\"bold\" font-size=\"13\">\n\
                 <text x=\"{tx:.1}\" y=\"{ty:.1}\" stroke=\"#ffffff\" stroke-width=\"4\" stroke-linejoin=\"round\" fill=\"#ffffff\">{n}</text>\n\
                 <text x=\"{tx:.1}\" y=\"{ty:.1}\" fill=\"{PINK}\">{n}</text>\n</g>\n",
                tx = x + 9.0,
                ty = y + 4.0,
                n = l.name.replace('&', "&amp;").replace('<', "&lt;"),
            ));
        }
    }

    // Nachtwind als grüner Pfeil: kommt aus der Windrichtung und zeigt auf die Station.
    const GREEN: &str = "#1a9b3c";
    for (la, lo, w) in winds {
        let (px, py) = lonlat_to_px(*lo, *la, zoom);
        let (mx, my) = (px - cx0, py - cy0);
        // Einheitsvektor "woher" (Bildschirm: x nach rechts, y nach unten).
        let (ux, uy) = (w.dir.to_radians().sin(), -w.dir.to_radians().cos());
        let (tx, ty) = (mx + ux * 110.0, my + uy * 110.0); // Schwanz (luvseitig)
        let (hx, hy) = (mx + ux * 20.0, my + uy * 20.0); // Spitze vor der Station
        let (bx, by) = (hx + ux * 22.0, hy + uy * 22.0); // Basis der Pfeilspitze
        let (nx, ny) = (-uy * 12.0, ux * 12.0);
        let head = format!("{hx:.1},{hy:.1} {:.1},{:.1} {:.1},{:.1}", bx + nx, by + ny, bx - nx, by - ny);
        s.push_str(&format!(
            "<line x1=\"{tx:.1}\" y1=\"{ty:.1}\" x2=\"{bx:.1}\" y2=\"{by:.1}\" stroke=\"#ffffff\" stroke-width=\"10\" stroke-linecap=\"round\"/>\n\
             <polygon points=\"{head}\" fill=\"#ffffff\" stroke=\"#ffffff\" stroke-width=\"5\" stroke-linejoin=\"round\"/>\n\
             <line x1=\"{tx:.1}\" y1=\"{ty:.1}\" x2=\"{bx:.1}\" y2=\"{by:.1}\" stroke=\"{GREEN}\" stroke-width=\"6\" stroke-linecap=\"round\"/>\n\
             <polygon points=\"{head}\" fill=\"{GREEN}\"/>\n"
        ));
        let lbl = format!("Nacht: {:.0}° {} · Ø {:.0} km/h", w.dir, compass(w.dir), w.mean_kmh);
        let anchor = if ux < -0.3 { "end" } else if ux > 0.3 { "start" } else { "middle" };
        let (lx, ly) = (tx + ux * 8.0, ty + uy * 8.0 + if uy > 0.0 { 14.0 } else { -4.0 });
        s.push_str(&format!(
            "<g font-family=\"DejaVu Sans, sans-serif\" font-weight=\"bold\" font-size=\"13\" text-anchor=\"{anchor}\">\n\
             <text x=\"{lx:.1}\" y=\"{ly:.1}\" stroke=\"#ffffff\" stroke-width=\"4\" stroke-linejoin=\"round\" fill=\"#ffffff\">{lbl}</text>\n\
             <text x=\"{lx:.1}\" y=\"{ly:.1}\" fill=\"{GREEN}\">{lbl}</text>\n</g>\n"
        ));
    }

    // Stationen: Punkt mit weissem Rand + Beschriftung (Haupt rot, andere blau).
    for (i, st) in marks.iter().enumerate() {
        let (px, py) = lonlat_to_px(st.lon, st.lat, zoom);
        let (mx, my) = (px - cx0, py - cy0);
        if mx < 0.0 || my < 0.0 || mx > map_w || my > map_h {
            continue;
        }
        let col = if i == 0 { "#d7191c" } else { "#1f5fbf" };
        s.push_str(&format!(
            "<circle cx=\"{mx:.1}\" cy=\"{my:.1}\" r=\"13\" fill=\"none\" stroke=\"{col}\" stroke-width=\"2.5\" opacity=\"0.6\"/>\n\
             <circle cx=\"{mx:.1}\" cy=\"{my:.1}\" r=\"6.5\" fill=\"{col}\" stroke=\"#ffffff\" stroke-width=\"2.5\"/>\n\
             <g font-family=\"DejaVu Sans, sans-serif\" font-weight=\"bold\" font-size=\"15\">\n\
             <text x=\"{tx:.1}\" y=\"{ty:.1}\" stroke=\"#ffffff\" stroke-width=\"4\" stroke-linejoin=\"round\" fill=\"#ffffff\">{lbl}</text>\n\
             <text x=\"{tx:.1}\" y=\"{ty:.1}\" fill=\"{col}\">{lbl}</text>\n</g>\n",
            tx = mx + 18.0,
            ty = my - 10.0,
            lbl = format!("{} {} · {:.0} m", st.code, st.label, st.elevation),
        ));
    }

    // Massstab unten links: runde Länge ~1/4 der Kartenbreite.
    let mpp = meters_per_px(center.0, zoom);
    let target = map_w / 4.0 * mpp;
    let nice = [50.0, 100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0, 2500.0, 5000.0, 10000.0, 20000.0]
        .into_iter()
        .rev()
        .find(|&m| m <= target)
        .unwrap_or(50.0);
    let bar = nice / mpp;
    let label = if nice >= 1000.0 { format!("{} km", nice / 1000.0) } else { format!("{nice} m") };
    let (bx, by) = (16.0, map_h - 18.0);
    s.push_str(&format!(
        "<rect x=\"{x0}\" y=\"{y0}\" width=\"{w}\" height=\"30\" fill=\"#ffffff\" opacity=\"0.85\" rx=\"3\"/>\n\
         <rect x=\"{bx}\" y=\"{by}\" width=\"{bar:.1}\" height=\"6\" fill=\"#1a1a1a\"/>\n\
         <rect x=\"{bx}\" y=\"{by}\" width=\"{half:.1}\" height=\"6\" fill=\"#ffffff\" stroke=\"#1a1a1a\" stroke-width=\"1\"/>\n\
         <text x=\"{bx}\" y=\"{ty}\" font-family=\"DejaVu Sans, sans-serif\" font-size=\"12\" fill=\"#1a1a1a\">{label}</text>\n",
        x0 = bx - 8.0,
        y0 = by - 20.0,
        w = bar + 16.0,
        half = bar / 2.0,
        ty = by - 6.0,
    ));
    // Titel oben links.
    s.push_str(&format!(
        "<rect x=\"8\" y=\"8\" width=\"{w:.0}\" height=\"24\" fill=\"#ffffff\" opacity=\"0.85\" rx=\"3\"/>\n\
         <text x=\"16\" y=\"25\" font-family=\"DejaVu Sans, sans-serif\" font-size=\"13\" font-weight=\"bold\" fill=\"#0d476b\">{caption}</text>\n",
        w = caption.chars().count() as f64 * 8.2 + 16.0,
    ));
    s.push_str("</svg>\n");

    let scale = 2.0f32;
    let (ow, oh) = ((map_w * 2.0) as u32, (map_h * 2.0).round() as u32);
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_data(s.as_bytes(), &opt).map_err(|e| anyhow!("SVG parse: {e}"))?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(ow, oh).ok_or_else(|| anyhow!("Pixmap fehlgeschlagen"))?;
    pixmap.fill(resvg::tiny_skia::Color::WHITE);
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Ok((pixmap.data().to_vec(), ow, oh))
}

fn save_rgb(rgba: Vec<u8>, w: u32, h: u32, path: &Path) -> Result<()> {
    let img = image::RgbaImage::from_raw(w, h, rgba).ok_or_else(|| anyhow!("RGBA-Puffergrösse passt nicht"))?;
    image::DynamicImage::ImageRgba8(img).into_rgb8().save(path)?;
    Ok(())
}

// ---- Messwerte ------------------------------------------------------------

/// Kennzahlen der letzten 24 h als (Label, Wert)-Zeilen.
fn summary(rows: &[serde_json::Value]) -> (String, Vec<(String, String)>) {
    let f = |r: &serde_json::Value, k: &str| r[k].as_f64();
    let when = |r: &serde_json::Value| {
        r["measure_date"]
            .as_str()
            .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
            .map(|t| t.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M").to_string())
            .unwrap_or_default()
    };
    let when_short = |r: &serde_json::Value| {
        r["measure_date"]
            .as_str()
            .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
            .map(|t| t.with_timezone(&chrono::Local).format("%d.%m. %H:%M").to_string())
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    let Some(last) = rows.last() else { return (String::new(), out) };
    let hs: Vec<(f64, &serde_json::Value)> = rows.iter().filter_map(|r| f(r, "HS").map(|v| (v, r))).collect();
    if let (Some(&(h1, r1)), Some(&(hn, _))) = (hs.first(), hs.last()) {
        out.push(("Schneehöhe".into(), format!("{hn:.0} cm")));
        out.push(("Änderung 24 h".into(), format!("{:+.0} cm (seit {})", hn - h1, when_short(r1))));
        let min = hs.iter().map(|x| x.0).fold(f64::INFINITY, f64::min);
        let max = hs.iter().map(|x| x.0).fold(f64::NEG_INFINITY, f64::max);
        out.push(("Min / Max 24 h".into(), format!("{min:.0} / {max:.0} cm")));
    }
    if let Some(v) = f(last, "TA_30MIN_MEAN") { out.push(("Lufttemperatur".into(), format!("{v:.1} °C"))); }
    if let Some(v) = f(last, "TSS_30MIN_MEAN") { out.push(("Schneeoberfläche".into(), format!("{v:.1} °C"))); }
    if let Some(v) = f(last, "RH_30MIN_MEAN") { out.push(("Luftfeuchtigkeit".into(), format!("{v:.0} %"))); }
    if let Some(v) = f(last, "VW_30MIN_MEAN") { out.push(("Wind".into(), format!("{:.0} km/h", v * 3.6))); }
    if let Some(v) = f(last, "VW_30MIN_MAX") { out.push(("Böen".into(), format!("{:.0} km/h", v * 3.6))); }
    if let Some(v) = f(last, "DW_30MIN_MEAN") { out.push(("Windrichtung".into(), format!("{v:.0}°"))); }
    (when(last), out)
}

/// Nachtwind 22–06 Uhr (Lokalzeit) aus den 24-h-Werten: vektoriell gemittelte Richtung
/// (woher, °), mittlere und maximale Geschwindigkeit (km/h).
struct NightWind {
    dir: f64,
    mean_kmh: f64,
    max_kmh: f64,
}

fn night_wind(rows: &[serde_json::Value]) -> Option<NightWind> {
    use chrono::Timelike;
    let (mut u, mut v, mut sum, mut n, mut max) = (0.0, 0.0, 0.0, 0usize, 0.0f64);
    for r in rows {
        let Some(t) = r["measure_date"].as_str().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()) else { continue };
        let h = t.with_timezone(&chrono::Local).hour();
        if !(h >= 22 || h < 6) {
            continue;
        }
        let (Some(d), Some(w)) = (r["DW_30MIN_MEAN"].as_f64(), r["VW_30MIN_MEAN"].as_f64()) else { continue };
        u += w * d.to_radians().sin();
        v += w * d.to_radians().cos();
        sum += w;
        n += 1;
        if let Some(g) = r["VW_30MIN_MAX"].as_f64() {
            max = max.max(g);
        }
    }
    (n > 0).then(|| NightWind { dir: u.atan2(v).to_degrees().rem_euclid(360.0), mean_kmh: sum / n as f64 * 3.6, max_kmh: max * 3.6 })
}

fn compass(deg: f64) -> &'static str {
    const N: [&str; 16] = ["N", "NNO", "NO", "ONO", "O", "OSO", "SO", "SSO", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW"];
    N[((deg / 22.5).round() as usize) % 16]
}

// ---- PDF ------------------------------------------------------------------

fn build_pdf(
    font_dir: &str,
    st: &Station,
    maps: &[(PathBuf, u32, u32)],
    measured_at: &str,
    values: &[(String, String)],
    neighbours: &[(&Station, String, Vec<(String, String)>)],
    out: &Path,
) -> Result<()> {
    let load = |file: &str| -> Result<genpdf::fonts::FontData> {
        let p = Path::new(font_dir).join(file);
        let data = std::fs::read(&p).map_err(|e| anyhow!("read font {}: {e}", p.display()))?;
        genpdf::fonts::FontData::new(data, None).map_err(|e| anyhow!("parse font {file}: {e}"))
    };
    let family = genpdf::fonts::FontFamily {
        regular: load("DejaVuSans.ttf")?,
        bold: load("DejaVuSans-Bold.ttf")?,
        italic: load("DejaVuSans-Oblique.ttf")?,
        bold_italic: load("DejaVuSans-BoldOblique.ttf")?,
    };
    let mut doc = genpdf::Document::new(family);
    doc.set_paper_size(genpdf::Size::new(297, 210)); // A4 quer
    doc.set_title(format!("IMIS-Station {} {}", st.code, st.label));
    doc.set_minimal_conformance();
    let mut deco = genpdf::SimplePageDecorator::new();
    deco.set_margins(16);
    doc.set_page_decorator(deco);

    let line = |doc: &mut genpdf::Document, text: &str, style: Style, align: Alignment| {
        let mut p = Paragraph::default();
        p.push_styled(text.to_string(), style);
        doc.push(p.aligned(align));
    };

    line(&mut doc, "SLF-MESSSTATION (IMIS)", Style::new().with_color(GOLD).with_font_size(10).bold(), Alignment::Center);
    doc.push(Break::new(0.3));
    line(&mut doc, &format!("{} {}", st.code, st.label), Style::new().with_color(INK).with_font_size(22).bold(), Alignment::Center);
    doc.push(Break::new(0.2));
    let (e, n) = wgs84_to_lv95(st.lat, st.lon);
    line(
        &mut doc,
        &format!("{} ({}) · {:.0} m ü.M. · {}", region(&st.code), st.canton, st.elevation, st.kind),
        Style::new().with_color(ACCENT).with_font_size(11).italic(),
        Alignment::Center,
    );
    line(
        &mut doc,
        &format!("WGS84 {:.5}° N, {:.5}° E · LV95 {:.0} / {:.0}", st.lat, st.lon, e, n),
        Style::new().with_color(GREY).with_font_size(8),
        Alignment::Center,
    );
    doc.push(Break::new(0.5));

    for (path, w, _h) in maps {
        let dpi = *w as f64 * 25.4 / 265.0;
        doc.push(
            Image::from_path(path)
                .map_err(|e| anyhow!("Kartenbild laden: {e}"))?
                .with_alignment(Alignment::Center)
                .with_dpi(dpi),
        );
        doc.push(Break::new(0.35));
    }

    // Werte zweispaltig: links Hauptstation, rechts Nachbarstation(en) — so passt alles auf eine Querseite.
    let para = |text: String, style: Style| {
        let mut p = Paragraph::default();
        p.push_styled(text, style);
        p
    };
    let pairs = |col: &mut LinearLayout, values: &[(String, String)]| {
        // Lange Werte (Nachtwind) stehen allein auf ihrer Zeile, die übrigen paarweise.
        let (long, short): (Vec<_>, Vec<_>) = values.iter().cloned().partition(|(k, _)| k.starts_with("Wind Nacht"));
        let rows: Vec<Vec<(String, String)>> =
            short.chunks(2).map(|c| c.to_vec()).chain(long.into_iter().map(|x| vec![x])).collect();
        for pair in &rows {
            let mut p = Paragraph::default();
            for (i, (k, v)) in pair.iter().enumerate() {
                if i > 0 {
                    p.push_styled("     ".to_string(), Style::new().with_font_size(10));
                }
                p.push_styled(format!("{k}: "), Style::new().with_color(GREY).with_font_size(10));
                p.push_styled(v.clone(), Style::new().with_color(INK).with_font_size(10).bold());
            }
            col.push(p);
        }
    };
    // Link-Zeilen: (Anzeigetext, URL) in Render-Reihenfolge (linke Spalte, rechte Spalte, Fusszeile).
    let mut links: Vec<(String, String)> = Vec::new();
    let linklines = |col: &mut LinearLayout, items: Vec<(String, String)>, links: &mut Vec<(String, String)>| {
        col.push(Break::new(0.15));
        for (disp, url) in items {
            col.push(para(disp.clone(), Style::new().with_color(LINKCOL).with_font_size(LINK_FONT_SIZE)));
            links.push((disp, url));
        }
    };
    let mut left = LinearLayout::vertical();
    // Gleicher Messzeitpunkt bei allen Stationen → "Stand …" nur einmal als Überschrift.
    let same_time = neighbours.iter().all(|(_, at, _)| at == measured_at);
    let stand = |at: &str| if same_time { String::new() } else { format!(" · Stand {at}") };
    if same_time && !measured_at.is_empty() {
        doc.push(para(format!("Messwerte · Stand {measured_at}"), Style::new().with_color(ACCENT).with_font_size(13).bold()));
        doc.push(Break::new(0.2));
    }
    left.push(para(format!("{} {} · {:.0} m ü.M.{}", st.code, st.label, st.elevation, stand(measured_at)), Style::new().with_color(Color::Rgb(0xd7, 0x19, 0x1c)).with_font_size(12).bold()));
    left.push(Break::new(0.2));
    pairs(&mut left, values);
    linklines(&mut left, station_links(st), &mut links);
    let mut right = LinearLayout::vertical();
    for (i, (nb, at, vals)) in neighbours.iter().enumerate() {
        if i > 0 {
            right.push(Break::new(0.4));
        }
        right.push(para(
            format!("{} {} · {:.0} m ü.M. · {}{}", nb.code, nb.label, nb.elevation, nb.kind, stand(at)),
            Style::new().with_color(Color::Rgb(0x1f, 0x5f, 0xbf)).with_font_size(12).bold(),
        ));
        right.push(Break::new(0.2));
        pairs(&mut right, vals);
        linklines(&mut right, station_links(nb), &mut links);
    }
    let mut table = TableLayout::new(vec![1, 1]);
    table.row().element(left).element(right).push().map_err(|e| anyhow!("Tabelle: {e}"))?;
    doc.push(table);
    doc.push(Break::new(0.3));
    line(
        &mut doc,
        "Rot = Hauptstation, blau = Nachbarstation, pink = Skilifte, grün = mittlerer Wind letzte Nacht 22–06 Uhr (Pfeil zeigt mit dem Wind). \
Karte © swisstopo, Lifte © OpenStreetMap-Mitwirkende, Messdaten © WSL-Institut für Schnee- und Lawinenforschung SLF (IMIS).",
        Style::new().with_color(GREY).with_font_size(8).italic(),
        Alignment::Left,
    );

    std::fs::create_dir_all(out.parent().unwrap_or(Path::new(".")))?;
    doc.render_to_file(out).map_err(|e| anyhow!("render {}: {e}", out.display()))?;
    let n = add_links(out, &links)?;
    println!("  Links: {n}");
    Ok(())
}

/// Legt über jede Link-Zeile (erkannt an LINK_FONT_SIZE) eine /Link-URI-Annotation.
/// Zeilen werden in Content-Stream-Reihenfolge den `links` zugeordnet; das Rechteck
/// beginnt am Zeilenursprung (Spalten!) und ist so breit wie der Anzeigetext.
fn add_links(pdf_path: &Path, links: &[(String, String)]) -> Result<usize> {
    use lopdf::{Dictionary, Document, Object, StringFormat};
    let mut doc = Document::load(pdf_path)?;
    let num = |o: &Object| -> Option<f64> {
        match o {
            Object::Real(r) => Some(*r as f64),
            Object::Integer(i) => Some(*i as f64),
            _ => None,
        }
    };
    let mut hits: Vec<(lopdf::ObjectId, f64, f64)> = Vec::new();
    for (_pno, page_id) in doc.get_pages() {
        let content = doc.get_and_decode_page_content(page_id)?;
        let (mut pos, mut size, mut last) = ((0.0f64, 0.0f64), 0.0f64, None::<(f64, f64)>);
        for op in &content.operations {
            match op.operator.as_str() {
                "Td" | "TD" if op.operands.len() >= 2 => {
                    if let (Some(x), Some(y)) = (num(&op.operands[0]), num(&op.operands[1])) {
                        pos = (x, y);
                    }
                }
                "Tm" if op.operands.len() >= 6 => {
                    if let (Some(x), Some(y)) = (num(&op.operands[4]), num(&op.operands[5])) {
                        pos = (x, y);
                    }
                }
                "Tf" if op.operands.len() >= 2 => {
                    if let Some(s) = num(&op.operands[1]) {
                        size = s;
                    }
                }
                "Tj" | "TJ" => {
                    if (size - LINK_FONT_SIZE as f64).abs() < 0.01 && last != Some(pos) {
                        hits.push((page_id, pos.0, pos.1));
                        last = Some(pos);
                    }
                }
                _ => {}
            }
        }
    }
    if hits.len() != links.len() {
        eprintln!("  Warnung: {} Link-Zeilen erkannt, aber {} Links erfasst.", hits.len(), links.len());
    }
    let mut added = 0;
    for ((page_id, x, y), (disp, url)) in hits.iter().zip(links) {
        let w = (disp.chars().count() as f64 * LINK_FONT_SIZE as f64 * 0.56).min(A4_LANDSCAPE_W_PT - x - 20.0);
        let mut action = Dictionary::new();
        action.set("S", Object::Name(b"URI".to_vec()));
        action.set("URI", Object::String(url.as_bytes().to_vec(), StringFormat::Literal));
        let mut annot = Dictionary::new();
        annot.set("Type", Object::Name(b"Annot".to_vec()));
        annot.set("Subtype", Object::Name(b"Link".to_vec()));
        annot.set(
            "Rect",
            Object::Array(vec![
                Object::Real((*x - 1.0) as f32),
                Object::Real((*y - 2.0) as f32),
                Object::Real((*x + w) as f32),
                Object::Real((*y + LINK_FONT_SIZE as f64 + 1.0) as f32),
            ]),
        );
        annot.set("Border", Object::Array(vec![0.into(), 0.into(), 0.into()]));
        annot.set("A", Object::Dictionary(action));
        let id = doc.add_object(annot);
        let page = doc.get_object_mut(*page_id)?.as_dict_mut()?;
        match page.get_mut(b"Annots") {
            Ok(Object::Array(arr)) => arr.push(Object::Reference(id)),
            _ => page.set("Annots", Object::Array(vec![Object::Reference(id)])),
        }
        added += 1;
    }
    doc.save(pdf_path)?;
    Ok(added)
}

// ---- main -----------------------------------------------------------------

fn main() -> Result<()> {
    let mut code = "OFE2".to_string();
    let mut out: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => out = args.next(),
            _ if a.starts_with("--") => return Err(anyhow!("unbekannte Option {a}")),
            _ => code = a.to_uppercase(),
        }
    }

    let rt = tokio::runtime::Runtime::new()?;
    let client = reqwest::Client::builder()
        .user_agent("pegelstand-imisstation/1.0 (+https://github.com/zdavatz/pegelstand)")
        .build()?;

    let stations: Vec<serde_json::Value> =
        rt.block_on(async { client.get(format!("{API}/stations")).send().await?.error_for_status()?.json().await })?;
    let to_station = |m: &serde_json::Value| -> Option<Station> {
        Some(Station {
            code: m["code"].as_str()?.to_string(),
            label: m["label"].as_str().unwrap_or("").to_string(),
            lat: m["lat"].as_f64()?,
            lon: m["lon"].as_f64()?,
            elevation: m["elevation"].as_f64().unwrap_or(0.0),
            kind: match m["type"].as_str().unwrap_or("") {
                "SNOW_FLAT" => "Schneestation (Flachfeld)".to_string(),
                "WIND" => "Windstation".to_string(),
                other => other.to_string(),
            },
            canton: m["canton_code"].as_str().unwrap_or("").to_string(),
        })
    };
    let all: Vec<Station> = stations.iter().filter_map(to_station).collect();
    let st = all.iter().find(|s| s.code == code).ok_or_else(|| anyhow!("Unbekannte IMIS-Station: {code}"))?;
    // Nachbarstationen: alle IMIS-Stationen im Umkreis von 6 km.
    let near: Vec<&Station> = all
        .iter()
        .filter(|s| s.code != st.code)
        .filter(|s| {
            let dy = (s.lat - st.lat) * 111_320.0;
            let dx = (s.lon - st.lon) * 111_320.0 * st.lat.to_radians().cos();
            (dx * dx + dy * dy).sqrt() < 6_000.0
        })
        .collect();
    let rows: Vec<serde_json::Value> = rt.block_on(async {
        client.get(format!("{API}/station/{code}/measurements")).send().await?.error_for_status()?.json().await
    })?;
    let (measured_at, mut values) = summary(&rows);
    let nw_text = |w: &NightWind| format!("{:.0}° ({}) · Ø {:.0} km/h · Böen bis {:.0} km/h", w.dir, compass(w.dir), w.mean_kmh, w.max_kmh);
    let mut winds: Vec<(f64, f64, NightWind)> = Vec::new();
    if let Some(w) = night_wind(&rows) {
        values.push(("Wind Nacht 22–06 Uhr".into(), nw_text(&w)));
        winds.push((st.lat, st.lon, w));
    }
    let mut neighbours = Vec::new();
    for nb in &near {
        let r: Vec<serde_json::Value> = rt.block_on(async {
            client.get(format!("{API}/station/{}/measurements", nb.code)).send().await?.error_for_status()?.json().await
        })?;
        let (at, mut vals) = summary(&r);
        if let Some(w) = night_wind(&r) {
            vals.push(("Wind Nacht 22–06 Uhr".into(), nw_text(&w)));
            winds.push((nb.lat, nb.lon, w));
        }
        println!("  Nachbarstation: {} {}", nb.code, nb.label);
        neighbours.push((*nb, at, vals));
    }

    let mut marks: Vec<&Station> = vec![st];
    marks.extend(near.iter().copied());
    // Skilifte im Umkreis von 8 km (OpenStreetMap), nur wo ein Skigebiet bekannt ist.
    let lifts = if ski_area(&st.code).is_some() { rt.block_on(fetch_lifts(&client, st.lat, st.lon, 8_000.0)) } else { Vec::new() };
    if !lifts.is_empty() {
        println!("  Lifte: {}", lifts.iter().map(|l| if l.name.is_empty() { "?" } else { l.name.as_str() }).collect::<Vec<_>>().join(", "));
    }
    // Eine Karte (Zoom 13) für alles: zentriert auf die Bounding-Box aller Stationen + Lifte,
    // Höhe passend zur Box, Breite im Querformat-Verhältnis der Seite.
    let all_pts: Vec<(f64, f64)> =
        marks.iter().map(|s| (s.lat, s.lon)).chain(lifts.iter().flat_map(|l| l.pts.iter().copied())).collect();
    let (lat0, lat1) = all_pts.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
    let (lon0, lon1) = all_pts.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
    let mid = ((lat0 + lat1) / 2.0, (lon0 + lon1) / 2.0);
    let zoom = 13u32;
    let span_y = lonlat_to_px(lon0, lat0, zoom).1 - lonlat_to_px(lon0, lat1, zoom).1;
    let span_x = lonlat_to_px(lon1, lat0, zoom).0 - lonlat_to_px(lon0, lat0, zoom).0;
    let map_h = (span_y + 110.0).max(424.0).round();
    let map_w = (map_h * 3.2).max(span_x + 300.0).round();
    let caption = match ski_area(&st.code) {
        Some(area) if !lifts.is_empty() => format!("Ofenpass – Buffalora / Val Müstair · {area} (pink)"),
        _ => format!("{} {} – {}", st.code, st.label, region(&st.code)),
    };

    std::fs::create_dir_all(OUT_DIR)?;
    let (rgba, w, h) = rt.block_on(render_map(&client, mid, &marks, &lifts, &winds, zoom, map_w, map_h, &caption))?;
    let path = PathBuf::from(OUT_DIR).join(format!("{}_karte.png", code.to_lowercase()));
    save_rgb(rgba, w, h, &path)?;
    println!("  Karte: {} ({}×{} px)", path.display(), w, h);
    let maps = vec![(path, w, h)];

    let ascii = |s: &str| s.replace('ö', "oe").replace('ü', "ue").replace('ä', "ae").replace(' ', "_");
    let out_path = PathBuf::from(out.unwrap_or_else(|| format!("{OUT_DIR}/IMIS_{}_{}.pdf", code, ascii(&st.label))));
    let font_dir = std::env::var("FONT_DIR").unwrap_or_else(|_| DEFAULT_FONT_DIR.into());
    build_pdf(&font_dir, st, &maps, &measured_at, &values, &neighbours, &out_path)?;
    println!("  PDF: {}", out_path.display());
    Ok(())
}
