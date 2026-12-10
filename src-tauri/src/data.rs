//! NeonRemember data model, persistence (local JSON) and .ics import/export.

use chrono::{Datelike, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldClock {
    pub label: String,
    /// IANA zone, e.g. "Asia/Tokyo" (resolved in the webview with Intl)
    pub tz: String,
}
impl Default for WorldClock {
    fn default() -> Self {
        WorldClock { label: String::new(), tz: "UTC".into() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "digital" | "analog" | "minimal"
    pub clock_style: String,
    pub hour24: bool,
    pub seconds: bool,
    /// "dmy" | "mdy" | "ymd"
    pub date_fmt: String,
    /// "cyan" | "magenta" | "amber" | "green" | "violet"
    pub accent: String,
    pub world: Vec<WorldClock>,
    /// 0 = Sunday, 1 = Monday
    pub week_start: u8,
    pub week_numbers: bool,
    pub autostart: bool,
    pub sound: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            clock_style: "digital".into(),
            hour24: true,
            seconds: true,
            date_fmt: "dmy".into(),
            accent: "cyan".into(),
            world: vec![],
            week_start: 1,
            week_numbers: false,
            autostart: true,
            // alert sound is opt-in (Settings › Alert sound)
            sound: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Event {
    pub id: String,
    pub title: String,
    /// YYYY-MM-DD (first occurrence)
    pub date: String,
    /// HH:MM, None = all day
    pub time: Option<String>,
    pub end_time: Option<String>,
    /// colour key: "cyan" | "magenta" | "amber" | "green" | "violet"
    pub category: String,
    /// minutes before start; None = no reminder
    pub remind_min: Option<i64>,
    /// "none" | "daily" | "weekly" | "monthly" | "yearly"
    pub repeat: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Alarm {
    pub id: String,
    /// HH:MM
    pub time: String,
    /// 0=Sun..6=Sat; empty = one-off (next time it comes round)
    pub days: Vec<u8>,
    pub label: String,
    pub enabled: bool,
    /// epoch ms; fires again at this time after Snooze
    pub snooze_until: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Timer {
    pub id: String,
    pub label: String,
    pub duration_ms: i64,
    /// epoch ms when running
    pub ends_at: Option<i64>,
    /// remaining when paused
    pub remaining_ms: Option<i64>,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Item {
    pub t: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub text: String,
    pub items: Vec<Item>,
    /// "text" | "check"
    pub mode: String,
    pub color: String,
    /// logical px, screen coordinates
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub collapsed: bool,
    /// click-through + translucent
    pub ghost: bool,
    /// YYYY-MM-DD this note is pinned to (shows in that day's agenda)
    pub date: Option<String>,
    /// shown on screen
    pub open: bool,
    pub created: i64,
}
impl Default for Note {
    fn default() -> Self {
        Note {
            id: String::new(),
            title: "Note".into(),
            text: String::new(),
            items: vec![],
            mode: "text".into(),
            color: "amber".into(),
            x: 200.0,
            y: 200.0,
            w: 260.0,
            h: 230.0,
            collapsed: false,
            ghost: false,
            date: None,
            open: true,
            created: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Data {
    pub settings: Settings,
    pub events: Vec<Event>,
    pub alarms: Vec<Alarm>,
    pub timers: Vec<Timer>,
    pub notes: Vec<Note>,
    /// reminder keys already fired ("event-id@YYYY-MM-DD", "alarm-id@YYYY-MM-DDTHH:MM")
    pub fired: HashSet<String>,
}

pub fn file() -> PathBuf {
    // NEONREMEMBER_DATA overrides the folder (tests / portable use)
    let d = std::env::var_os("NEONREMEMBER_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs::data_dir().unwrap_or_else(std::env::temp_dir).join("NeonRemember"));
    let _ = std::fs::create_dir_all(&d);
    d.join("data.json")
}

pub fn load() -> Data {
    std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Atomic save: write temp then rename, so a crash never leaves a half-written file.
pub fn save(d: &Data) {
    let p = file();
    let tmp = p.with_extension("json.tmp");
    if let Ok(t) = serde_json::to_string_pretty(d) {
        if std::fs::write(&tmp, t).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

pub fn new_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    format!("{prefix}-{}-{}", chrono::Utc::now().timestamp_millis(), N.fetch_add(1, Ordering::Relaxed))
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}
pub fn parse_time(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s, "%H:%M").ok()
}

/// Does `e` occur on `day`?
pub fn occurs_on(e: &Event, day: NaiveDate) -> bool {
    let Some(start) = parse_date(&e.date) else { return false };
    if day < start {
        return false;
    }
    match e.repeat.as_str() {
        "daily" => true,
        "weekly" => day.weekday() == start.weekday(),
        "monthly" => day.day() == start.day(),
        "yearly" => day.day() == start.day() && day.month() == start.month(),
        _ => day == start,
    }
}

// ───────────────────────── .ics ─────────────────────────

fn ics_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n")
}
fn ics_unescape(s: &str) -> String {
    s.replace("\\n", "\n").replace("\\N", "\n").replace("\\,", ",").replace("\\;", ";").replace("\\\\", "\\")
}

pub fn export_ics(events: &[Event]) -> String {
    let mut o = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//NeonTools//NeonRemember 1.0//EN\r\nCALSCALE:GREGORIAN\r\n");
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    for e in events {
        let Some(d) = parse_date(&e.date) else { continue };
        o.push_str("BEGIN:VEVENT\r\n");
        o.push_str(&format!("UID:{}@neonremember\r\nDTSTAMP:{stamp}\r\n", e.id));
        match e.time.as_deref().and_then(parse_time) {
            Some(t) => {
                o.push_str(&format!("DTSTART:{}T{}\r\n", d.format("%Y%m%d"), t.format("%H%M%S")));
                if let Some(et) = e.end_time.as_deref().and_then(parse_time) {
                    o.push_str(&format!("DTEND:{}T{}\r\n", d.format("%Y%m%d"), et.format("%H%M%S")));
                }
            }
            None => {
                o.push_str(&format!("DTSTART;VALUE=DATE:{}\r\n", d.format("%Y%m%d")));
                o.push_str(&format!("DTEND;VALUE=DATE:{}\r\n", (d + chrono::Duration::days(1)).format("%Y%m%d")));
            }
        }
        o.push_str(&format!("SUMMARY:{}\r\n", ics_escape(&e.title)));
        if !e.notes.is_empty() {
            o.push_str(&format!("DESCRIPTION:{}\r\n", ics_escape(&e.notes)));
        }
        let freq = match e.repeat.as_str() {
            "daily" => Some("DAILY"),
            "weekly" => Some("WEEKLY"),
            "monthly" => Some("MONTHLY"),
            "yearly" => Some("YEARLY"),
            _ => None,
        };
        if let Some(f) = freq {
            o.push_str(&format!("RRULE:FREQ={f}\r\n"));
        }
        if let Some(m) = e.remind_min {
            o.push_str(&format!("BEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:Reminder\r\nTRIGGER:-PT{m}M\r\nEND:VALARM\r\n"));
        }
        o.push_str("END:VEVENT\r\n");
    }
    o.push_str("END:VCALENDAR\r\n");
    o
}

/// Minimal .ics reader: VEVENT SUMMARY / DESCRIPTION / DTSTART / DTEND / RRULE FREQ / VALARM TRIGGER.
/// UTC times ("Z") are converted to local time.
pub fn import_ics(text: &str) -> Vec<Event> {
    // unfold continuation lines
    let mut lines: Vec<String> = vec![];
    for raw in text.lines() {
        if (raw.starts_with(' ') || raw.starts_with('\t')) && !lines.is_empty() {
            lines.last_mut().unwrap().push_str(&raw[1..]);
        } else {
            lines.push(raw.trim_end_matches('\r').to_string());
        }
    }
    let mut out = vec![];
    let mut cur: Option<Event> = None;
    let mut in_alarm = false;
    for l in lines {
        let (key, val) = match l.split_once(':') {
            Some(kv) => kv,
            None => continue,
        };
        let name = key.split(';').next().unwrap_or("").to_ascii_uppercase();
        match (name.as_str(), val) {
            ("BEGIN", "VEVENT") => cur = Some(Event { id: new_id("ev"), repeat: "none".into(), category: "cyan".into(), ..Default::default() }),
            ("BEGIN", "VALARM") => in_alarm = true,
            ("END", "VALARM") => in_alarm = false,
            ("END", "VEVENT") => {
                if let Some(e) = cur.take() {
                    if !e.date.is_empty() {
                        out.push(e);
                    }
                }
            }
            _ => {
                let Some(e) = cur.as_mut() else { continue };
                match name.as_str() {
                    "SUMMARY" => e.title = ics_unescape(val),
                    "DESCRIPTION" if !in_alarm => e.notes = ics_unescape(val),
                    "DTSTART" | "DTEND" => {
                        let (date, time) = parse_ics_dt(val);
                        if name == "DTSTART" {
                            if let Some(d) = date {
                                e.date = d.format("%Y-%m-%d").to_string();
                            }
                            e.time = time.map(|t| t.format("%H:%M").to_string());
                        } else if time.is_some() {
                            e.end_time = time.map(|t| t.format("%H:%M").to_string());
                        }
                    }
                    "RRULE" => {
                        let f = val.split(';').find_map(|p| p.strip_prefix("FREQ=")).unwrap_or("");
                        e.repeat = match f {
                            "DAILY" => "daily",
                            "WEEKLY" => "weekly",
                            "MONTHLY" => "monthly",
                            "YEARLY" => "yearly",
                            _ => "none",
                        }
                        .into();
                    }
                    "TRIGGER" if in_alarm => {
                        // -PT15M / -PT1H / -P1D
                        let v = val.trim_start_matches('-').trim_start_matches('P').trim_start_matches('T');
                        let mins = if let Some(m) = v.strip_suffix('M') {
                            m.parse::<i64>().ok()
                        } else if let Some(h) = v.strip_suffix('H') {
                            h.parse::<i64>().ok().map(|h| h * 60)
                        } else if let Some(d) = v.strip_suffix('D') {
                            d.parse::<i64>().ok().map(|d| d * 1440)
                        } else {
                            None
                        };
                        if mins.is_some() {
                            e.remind_min = mins;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

fn parse_ics_dt(v: &str) -> (Option<NaiveDate>, Option<NaiveTime>) {
    let v = v.trim();
    if v.len() == 8 {
        return (NaiveDate::parse_from_str(v, "%Y%m%d").ok(), None);
    }
    let utc = v.ends_with('Z');
    let s = v.trim_end_matches('Z');
    let Ok(dt) = chrono::NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S") else { return (None, None) };
    if utc {
        let local = chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(dt, chrono::Utc).with_timezone(&chrono::Local);
        (Some(local.date_naive()), Some(local.time()))
    } else {
        (Some(dt.date()), Some(dt.time()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ics_roundtrip() {
        let e = Event {
            id: "ev-1".into(),
            title: "Stand-up, team; daily".into(),
            date: "2026-12-10".into(),
            time: Some("09:30".into()),
            end_time: Some("09:45".into()),
            category: "cyan".into(),
            remind_min: Some(15),
            repeat: "weekly".into(),
            notes: "line1\nline2".into(),
        };
        let all_day = Event { id: "ev-2".into(), title: "Holiday".into(), date: "2026-12-25".into(), repeat: "yearly".into(), ..Default::default() };
        let back = import_ics(&export_ics(&[e.clone(), all_day]));
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].title, e.title);
        assert_eq!(back[0].date, e.date);
        assert_eq!(back[0].time, e.time);
        assert_eq!(back[0].end_time, e.end_time);
        assert_eq!(back[0].repeat, "weekly");
        assert_eq!(back[0].remind_min, Some(15));
        assert_eq!(back[0].notes, e.notes);
        assert_eq!(back[1].time, None);
        assert_eq!(back[1].repeat, "yearly");
    }

    #[test]
    fn repeats() {
        let e = Event { date: "2026-01-31".into(), repeat: "monthly".into(), ..Default::default() };
        assert!(occurs_on(&e, NaiveDate::from_ymd_opt(2026, 3, 31).unwrap()));
        assert!(!occurs_on(&e, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()));
        assert!(!occurs_on(&e, NaiveDate::from_ymd_opt(2025, 12, 31).unwrap()));
        let w = Event { date: "2026-12-07".into(), repeat: "weekly".into(), ..Default::default() };
        assert!(occurs_on(&w, NaiveDate::from_ymd_opt(2026, 12, 14).unwrap()));
        assert!(!occurs_on(&w, NaiveDate::from_ymd_opt(2026, 12, 15).unwrap()));
    }
}
