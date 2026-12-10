//! What is due right now? Pure function over the data + "now", so it can be unit-tested.

use crate::data::{occurs_on, parse_date, parse_time, Data};
use chrono::{Datelike, Duration, NaiveDateTime, Timelike};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Alert {
    pub key: String,
    /// "alarm" | "timer" | "event"
    pub kind: String,
    pub source_id: String,
    pub title: String,
    pub detail: String,
}

/// Collect due alerts and update state (fired keys, one-off alarms, finished timers).
/// `now` is local wall-clock time; `now_ms` is epoch ms (for timers / snoozes).
pub fn due(d: &mut Data, now: NaiveDateTime, now_ms: i64) -> Vec<Alert> {
    let mut out = vec![];
    let today = now.date();
    let hm = now.format("%H:%M").to_string();

    // ── alarms ──
    for a in d.alarms.iter_mut() {
        // snoozed alarm comes back regardless of its schedule
        if let Some(t) = a.snooze_until {
            if now_ms >= t {
                a.snooze_until = None;
                out.push(Alert {
                    key: format!("{}@snooze{t}", a.id),
                    kind: "alarm".into(),
                    source_id: a.id.clone(),
                    title: if a.label.is_empty() { "Alarm".into() } else { a.label.clone() },
                    detail: format!("{} · snoozed", a.time),
                });
            }
        }
        if !a.enabled || a.time != hm {
            continue;
        }
        let dow = today.weekday().num_days_from_sunday() as u8;
        if !a.days.is_empty() && !a.days.contains(&dow) {
            continue;
        }
        let key = format!("{}@{}T{}", a.id, today, hm);
        if d.fired.contains(&key) {
            continue;
        }
        d.fired.insert(key.clone());
        if a.days.is_empty() {
            a.enabled = false; // one-off
        }
        out.push(Alert {
            key,
            kind: "alarm".into(),
            source_id: a.id.clone(),
            title: if a.label.is_empty() { "Alarm".into() } else { a.label.clone() },
            detail: a.time.clone(),
        });
    }

    // ── timers ──
    for t in d.timers.iter_mut() {
        if let Some(end) = t.ends_at {
            if now_ms >= end {
                t.ends_at = None;
                t.remaining_ms = None;
                t.done = true;
                let mins = t.duration_ms / 60_000;
                let secs = (t.duration_ms / 1000) % 60;
                out.push(Alert {
                    key: format!("{}@{end}", t.id),
                    kind: "timer".into(),
                    source_id: t.id.clone(),
                    title: if t.label.is_empty() { "Timer done".into() } else { t.label.clone() },
                    detail: format!("{mins}:{secs:02} timer finished"),
                });
            }
        }
    }

    // ── event reminders (today's and tomorrow's occurrences) ──
    for e in &d.events {
        let (Some(rm), Some(time)) = (e.remind_min, e.time.as_deref().and_then(parse_time)) else { continue };
        for day in [today, today + Duration::days(1)] {
            if !occurs_on(e, day) {
                continue;
            }
            let start = day.and_time(time);
            let at = start - Duration::minutes(rm);
            // fire once, within the reminder minute (or late if the app was just started, up to the start time)
            if now >= at && now <= start {
                let key = format!("{}@{}", e.id, day);
                if d.fired.insert(key.clone()) {
                    let lead = if rm == 0 { "now".to_string() } else { format!("in {rm} min") };
                    out.push(Alert {
                        key,
                        kind: "event".into(),
                        source_id: e.id.clone(),
                        title: if e.title.is_empty() { "Event".into() } else { e.title.clone() },
                        detail: format!("{} · starts {lead}", time.format("%H:%M")),
                    });
                }
            }
        }
    }

    // keep `fired` small: forget keys older than 3 days
    if now.second() == 0 && now.minute() == 0 {
        let cutoff = today - Duration::days(3);
        d.fired.retain(|k| {
            k.split('@')
                .nth(1)
                .and_then(|s| parse_date(&s.chars().take(10).collect::<String>()))
                .map(|dd| dd >= cutoff)
                .unwrap_or(true)
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Alarm, Event, Timer};
    use chrono::NaiveDate;

    fn at(y: i32, m: u32, d: u32, h: u32, mi: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, mi, 0).unwrap()
    }

    #[test]
    fn alarm_fires_once_per_minute_and_respects_days() {
        let mut d = Data::default();
        d.alarms.push(Alarm { id: "a1".into(), time: "07:30".into(), days: vec![1, 2, 3, 4, 5], label: "Wake".into(), enabled: true, snooze_until: None });
        // Thu 2026-12-10 07:30
        assert_eq!(due(&mut d, at(2026, 12, 10, 7, 30), 0).len(), 1);
        assert_eq!(due(&mut d, at(2026, 12, 10, 7, 30), 0).len(), 0, "same minute must not refire");
        // Sat 2026-12-12: not in days
        assert_eq!(due(&mut d, at(2026, 12, 12, 7, 30), 0).len(), 0);
        assert!(d.alarms[0].enabled, "repeating alarm stays on");
    }

    #[test]
    fn one_off_alarm_disables_itself() {
        let mut d = Data::default();
        d.alarms.push(Alarm { id: "a2".into(), time: "13:05".into(), days: vec![], label: String::new(), enabled: true, snooze_until: None });
        assert_eq!(due(&mut d, at(2026, 12, 10, 13, 5), 0).len(), 1);
        assert!(!d.alarms[0].enabled);
    }

    #[test]
    fn snooze_returns() {
        let mut d = Data::default();
        d.alarms.push(Alarm { id: "a3".into(), time: "06:00".into(), days: vec![], label: "Up".into(), enabled: false, snooze_until: Some(5_000) });
        assert_eq!(due(&mut d, at(2026, 12, 10, 6, 5), 4_000).len(), 0);
        let a = due(&mut d, at(2026, 12, 10, 6, 5), 5_000);
        assert_eq!(a.len(), 1);
        assert!(d.alarms[0].snooze_until.is_none());
    }

    #[test]
    fn timer_finishes() {
        let mut d = Data::default();
        d.timers.push(Timer { id: "t1".into(), label: "Tea".into(), duration_ms: 180_000, ends_at: Some(10_000), remaining_ms: None, done: false });
        assert!(due(&mut d, at(2026, 12, 10, 9, 0), 9_999).is_empty());
        let a = due(&mut d, at(2026, 12, 10, 9, 0), 10_000);
        assert_eq!(a[0].kind, "timer");
        assert!(d.timers[0].done && d.timers[0].ends_at.is_none());
    }

    #[test]
    fn event_reminder_including_next_day() {
        let mut d = Data::default();
        d.events.push(Event { id: "e1".into(), title: "Call".into(), date: "2026-12-11".into(), time: Some("00:10".into()), remind_min: Some(30), repeat: "none".into(), ..Default::default() });
        // reminder at 23:40 the previous day
        assert!(due(&mut d, at(2026, 12, 10, 23, 39), 0).is_empty());
        assert_eq!(due(&mut d, at(2026, 12, 10, 23, 40), 0).len(), 1);
        assert!(due(&mut d, at(2026, 12, 10, 23, 50), 0).is_empty(), "only once");
    }
}
