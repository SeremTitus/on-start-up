//! Schedule matching for time/date triggers.
//!
//! All times are local wall clock. A scheduled run fires within a short window
//! (2 minutes) after its instant — the scheduler polls every ~15 s — and each
//! instant fires at most once per entry (tracked via `last_fired`).

use chrono::{Datelike, Duration, Local, NaiveDateTime, NaiveTime, Timelike};

use crate::model::{Entry, Trigger};

const FIRE_WINDOW_MINUTES: i64 = 2;

/// If the entry's schedule matches right now and this instant hasn't fired
/// yet, returns a stamp for the scheduled instant to record after starting.
pub fn due_stamp(entry: &Entry) -> Option<String> {
    let scheduled = scheduled_instant(entry, Local::now().naive_local())?;
    let stamp = scheduled.format("%Y-%m-%dT%H:%M:%S").to_string();
    if entry.last_fired.as_deref() == Some(stamp.as_str()) {
        return None;
    }
    Some(stamp)
}

fn scheduled_instant(entry: &Entry, now: NaiveDateTime) -> Option<NaiveDateTime> {
    let scheduled = match &entry.trigger {
        Trigger::Startup | Trigger::KeepAlive => return None,
        Trigger::Interval { days, hours, minutes, seconds } => {
            let total_secs = (*days as i64) * 86400 + (*hours as i64) * 3600 + (*minutes as i64) * 60 + (*seconds as i64);
            let total_secs = total_secs.max(1);
            let delta = Duration::seconds(total_secs);
            if let Some(last) = entry.last_fired.as_deref() {
                if let Ok(last_dt) = NaiveDateTime::parse_from_str(last, "%Y-%m-%dT%H:%M:%S") {
                    let next = last_dt + delta;
                    if now >= next { next } else { return None; }
                } else {
                    now
                }
            } else {
                // first run: fire now
                now
            }
        }
        Trigger::Cron { expr } => {
            if !cron_matches(expr, now) {
                return None;
            }
            // match at minute precision
            now.date().and_time(NaiveTime::from_hms_opt(now.time().hour(), now.time().minute(), 0)?)
        }
        Trigger::Once { date, time } => NaiveDateTime::parse_from_str(
            &format!("{date} {time}"),
            "%Y-%m-%d %H:%M",
        )
        .ok()?,
        Trigger::Daily { time } => {
            now.date()
                .and_time(NaiveTime::parse_from_str(time, "%H:%M").ok()?)
        }
        Trigger::Weekly { days, time } => {
            let weekday = now.weekday().num_days_from_monday() as u8;
            if !days.contains(&weekday) {
                return None;
            }
            now.date()
                .and_time(NaiveTime::parse_from_str(time, "%H:%M").ok()?)
        }
    };

    if now >= scheduled && now < scheduled + Duration::minutes(FIRE_WINDOW_MINUTES) {
        Some(scheduled)
    } else {
        None
    }
}

fn cron_matches(expr: &str, now: NaiveDateTime) -> bool {
    let parts: Vec<&str> = expr.split_whitespace().collect();
    if parts.len() != 5 {
        return false;
    }
    let minute = now.time().minute() as u32;
    let hour = now.time().hour() as u32;
    let dom = now.day();
    let month = now.month();
    // cron dow: 0=Sun..6=Sat (7 also Sun)
    let dow = now.weekday().num_days_from_sunday(); // 0=Sun

    field_matches(parts[0], minute, 0, 59)
        && field_matches(parts[1], hour, 0, 23)
        && field_matches(parts[2], dom, 1, 31)
        && field_matches(parts[3], month, 1, 12)
        && field_matches_dow(parts[4], dow)
}

fn field_matches(field: &str, value: u32, _min: u32, _max: u32) -> bool {
    for part in field.split(',') {
        let part = part.trim();
        if part.is_empty() { continue; }
        if part == "*" {
            return true;
        }
        // */step
        if let Some(step_s) = part.strip_prefix("*/") {
            if let Ok(step) = step_s.parse::<u32>() {
                if step > 0 && value % step == 0 { return true; }
            }
            continue;
        }
        // range with optional /step: a-b or a-b/n
        let (range_part, step) = if let Some((r, s)) = part.split_once('/') {
            (r, s.parse::<u32>().ok().filter(|v| *v > 0))
        } else {
            (part, None)
        };
        if let Some((a, b)) = range_part.split_once('-') {
            if let (Ok(a), Ok(b)) = (a.parse::<u32>(), b.parse::<u32>()) {
                if value >= a && value <= b {
                    if let Some(step) = step {
                        if (value - a) % step == 0 { return true; }
                    } else {
                        return true;
                    }
                }
            }
            continue;
        }
        // single number
        if let Ok(n) = range_part.parse::<u32>() {
            if let Some(step) = step {
                if value >= n && (value - n) % step == 0 { return true; }
            } else if value == n {
                return true;
            }
        }
    }
    false
}

fn field_matches_dow(field: &str, value: u32) -> bool {
    // accept 0-6 or 7 as Sunday
    for part in field.split(',') {
        let part = part.trim();
        if part == "*" { return true; }
        // normalize 7 to 0 for Sunday
        let norm = |n: u32| if n == 7 { 0 } else { n };
        if let Some(step_s) = part.strip_prefix("*/") {
            if let Ok(step) = step_s.parse::<u32>() {
                if step > 0 && value % step == 0 { return true; }
            }
            continue;
        }
        let (range_part, step) = if let Some((r, s)) = part.split_once('/') {
            (r, s.parse::<u32>().ok().filter(|v| *v > 0))
        } else {
            (part, None)
        };
        if let Some((a, b)) = range_part.split_once('-') {
            if let (Ok(a), Ok(b)) = (a.parse::<u32>(), b.parse::<u32>()) {
                let a = norm(a); let b = norm(b);
                if value >= a && value <= b {
                    if let Some(step) = step { if (value - a) % step == 0 { return true; } } else { return true; }
                }
            }
            continue;
        }
        if let Ok(n) = range_part.parse::<u32>() {
            let n = norm(n);
            if let Some(step) = step {
                if value >= n && (value - n) % step == 0 { return true; }
            } else if value == n { return true; }
        }
    }
    false
}
