use crate::db::{self, Result};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, TimeZone, Weekday};
use chrono_tz::Tz;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy)]
enum Zone {
    Utc,
    Named(Tz),
    Local,
}
#[derive(Clone, Copy)]
struct Time {
    local: NaiveDateTime,
    zone: Zone,
}
impl Time {
    fn stamp(self) -> Option<i64> {
        match self.zone {
            Zone::Utc => Some(self.local.and_utc().timestamp()),
            Zone::Named(tz) => tz
                .from_local_datetime(&self.local)
                .earliest()
                .map(|d| d.timestamp()),
            Zone::Local => Local
                .from_local_datetime(&self.local)
                .earliest()
                .map(|d| d.timestamp()),
        }
    }
    fn with_date(self, d: NaiveDate) -> Self {
        Self {
            local: d.and_time(self.local.time()),
            ..self
        }
    }
}
fn parse_time(key: &str, s: &str, default: Zone) -> Option<Time> {
    let zone = if s.ends_with('Z') {
        Zone::Utc
    } else if let Some(tz) = key.split(';').find_map(|p| p.strip_prefix("TZID=")) {
        Zone::Named(tz.trim_matches('"').parse::<Tz>().ok()?)
    } else {
        default
    };
    let local = if s.ends_with('Z') {
        NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%SZ").ok()?
    } else {
        NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S")
            .ok()
            .or_else(|| {
                NaiveDate::parse_from_str(s, "%Y%m%d")
                    .ok()?
                    .and_hms_opt(0, 0, 0)
            })?
    };
    Some(Time { local, zone })
}
fn unescape(s: &str) -> String {
    s.replace("\\n", "\n")
        .replace("\\N", "\n")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}
fn events(text: &str) -> Vec<HashMap<String, Vec<(String, String)>>> {
    let text = text
        .replace("\r\n", "\n")
        .replace("\n ", "")
        .replace("\n\t", "");
    text.split("BEGIN:VEVENT")
        .skip(1)
        .map(|part| {
            let mut map: HashMap<String, Vec<(String, String)>> = HashMap::new();
            for line in part.split("END:VEVENT").next().unwrap_or("").lines() {
                if let Some((key, val)) = line.split_once(':') {
                    map.entry(key.split(';').next().unwrap_or("").to_string())
                        .or_default()
                        .push((key.to_string(), val.trim().to_string()));
                }
            }
            map
        })
        .collect()
}
type Event = HashMap<String, Vec<(String, String)>>;
fn prop<'a>(e: &'a Event, k: &str) -> Option<(&'a str, &'a str)> {
    e.get(k)?.first().map(|(a, b)| (a.as_str(), b.as_str()))
}
fn day(s: &str) -> Option<Weekday> {
    match s {
        "MO" => Some(Weekday::Mon),
        "TU" => Some(Weekday::Tue),
        "WE" => Some(Weekday::Wed),
        "TH" => Some(Weekday::Thu),
        "FR" => Some(Weekday::Fri),
        "SA" => Some(Weekday::Sat),
        "SU" => Some(Weekday::Sun),
        _ => None,
    }
}
fn insert(
    c: &Connection,
    source: &str,
    title: &str,
    start: i64,
    end: i64,
    notes: &str,
) -> Result<usize> {
    if start < 0 || end <= start {
        return Ok(0);
    }
    c.execute("INSERT INTO calendar_events(title,start,end,notes,source_key) VALUES(?1,?2,?3,?4,?5)
 ON CONFLICT(source_key) DO UPDATE SET title=excluded.title,start=excluded.start,end=excluded.end,notes=excluded.notes",
 params![title,start,end,notes,source]).map_err(db::err)
}
pub fn import(c: &Connection, text: &str, feed: Option<i64>) -> Result<Value> {
    if text.len() > 10 * 1024 * 1024 || !text.contains("BEGIN:VCALENDAR") {
        return Err("Invalid calendar file".into());
    }
    let events = events(text);
    let tx = c.unchecked_transaction().map_err(db::err)?;
    let mut count = 0;
    let mut skipped = 0;
    let mut overrides = HashSet::new();
    for e in &events {
        if let (Some((_, uid)), Some((key, value))) = (prop(e, "UID"), prop(e, "RECURRENCE-ID")) {
            if let Some(t) = parse_time(key, value, Zone::Local).and_then(|t| t.stamp()) {
                overrides.insert((uid.to_string(), t));
            }
        }
    }
    for e in &events {
        let (Some((_, title)), Some((key, raw))) = (prop(e, "SUMMARY"), prop(e, "DTSTART")) else {
            skipped += 1;
            continue;
        };
        let Some(start) = parse_time(key, raw, Zone::Local) else {
            skipped += 1;
            continue;
        };
        let Some(stamp) = start.stamp() else {
            skipped += 1;
            continue;
        };
        let end = prop(e, "DTEND")
            .and_then(|(k, v)| parse_time(k, v, start.zone))
            .and_then(|t| t.stamp())
            .unwrap_or(stamp + if raw.len() == 8 { 86400 } else { 3600 });
        let duration = end - stamp;
        if duration <= 0 {
            skipped += 1;
            continue;
        }
        let uid = prop(e, "UID")
            .map(|(_, v)| v.to_string())
            .unwrap_or_else(|| format!("{stamp}:{title}"));
        let prefix = if let Some(id) = feed {
            format!("feed:{id}:{uid}")
        } else {
            format!("ics:{uid}")
        };
        let notes = unescape(prop(e, "DESCRIPTION").map(|(_, v)| v).unwrap_or(""));
        let title = unescape(title);
        if let Some((k, v)) = prop(e, "RECURRENCE-ID") {
            let original = parse_time(k, v, start.zone)
                .and_then(|t| t.stamp())
                .unwrap_or(stamp);
            count += insert(
                &tx,
                &format!("{prefix}:{original}"),
                &title,
                stamp,
                end,
                &notes,
            )?;
            continue;
        }
        let Some((_, rule)) = prop(e, "RRULE") else {
            count += insert(&tx, &prefix, &title, stamp, end, &notes)?;
            continue;
        };
        let parts: HashMap<&str, &str> =
            rule.split(';').filter_map(|p| p.split_once('=')).collect();
        let freq = parts.get("FREQ").copied().unwrap_or("");
        let supported = [
            "FREQ",
            "INTERVAL",
            "COUNT",
            "UNTIL",
            "BYDAY",
            "WKST",
            "BYMONTHDAY",
            "BYMONTH",
        ];
        if !["DAILY", "WEEKLY", "MONTHLY", "YEARLY"].contains(&freq)
            || parts.keys().any(|k| !supported.contains(k))
            || parts.get("WKST").map(|x| *x != "MO").unwrap_or(false)
            || (freq != "WEEKLY" && parts.contains_key("BYDAY"))
        {
            skipped += 1;
            continue;
        }
        let interval = parts
            .get("INTERVAL")
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(1)
            .max(1);
        let max_count = parts
            .get("COUNT")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(usize::MAX);
        let until = parts
            .get("UNTIL")
            .and_then(|v| parse_time("", v, start.zone))
            .and_then(|t| t.stamp())
            .unwrap_or(i64::MAX);
        let byday: Vec<Weekday> = parts
            .get("BYDAY")
            .map(|v| v.split(',').filter_map(day).collect())
            .unwrap_or_default();
        if parts.contains_key("BYDAY") && byday.is_empty() {
            skipped += 1;
            continue;
        }
        let bymonthday: Vec<u32> = parts
            .get("BYMONTHDAY")
            .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
            .unwrap_or_default();
        let bymonth: Vec<u32> = parts
            .get("BYMONTH")
            .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
            .unwrap_or_default();
        if parts.contains_key("BYMONTHDAY") && bymonthday.is_empty()
            || parts.contains_key("BYMONTH") && bymonth.is_empty()
        {
            skipped += 1;
            continue;
        }
        let mut excluded = HashSet::new();
        for (_, v) in e.get("EXDATE").into_iter().flatten() {
            let key = prop(e, "EXDATE").map(|(k, _)| k).unwrap_or("");
            for x in v.split(',') {
                if let Some(t) = parse_time(key, x, start.zone).and_then(|t| t.stamp()) {
                    excluded.insert(t);
                }
            }
        }
        let anchor = start.local.date();
        let anchor_week = anchor - Duration::days(anchor.weekday().num_days_from_monday() as i64);
        let cutoff = db::now() + 2 * 366 * 86400;
        let mut date = anchor;
        let mut seen = 0usize;
        for _ in 0..200_000 {
            let t = start.with_date(date);
            let Some(s) = t.stamp() else {
                date += Duration::days(1);
                continue;
            };
            if s > cutoff || s > until || seen >= max_count {
                break;
            }
            let days = (date - anchor).num_days();
            let months = (date.year() as i64 - anchor.year() as i64) * 12 + date.month() as i64
                - anchor.month() as i64;
            let matches = match freq {
                "DAILY" => days % interval == 0,
                "WEEKLY" => {
                    let week = (date - anchor_week).num_days() / 7;
                    week % interval == 0
                        && if byday.is_empty() {
                            date.weekday() == anchor.weekday()
                        } else {
                            byday.contains(&date.weekday())
                        }
                }
                "MONTHLY" => {
                    months % interval == 0
                        && if bymonthday.is_empty() {
                            date.day() == anchor.day()
                        } else {
                            bymonthday.contains(&date.day())
                        }
                }
                "YEARLY" => {
                    (date.year() as i64 - anchor.year() as i64) % interval == 0
                        && if bymonth.is_empty() {
                            date.month() == anchor.month()
                        } else {
                            bymonth.contains(&date.month())
                        }
                        && if bymonthday.is_empty() {
                            date.day() == anchor.day()
                        } else {
                            bymonthday.contains(&date.day())
                        }
                }
                _ => false,
            };
            let matches = matches
                && (bymonth.is_empty() || bymonth.contains(&date.month()))
                && (bymonthday.is_empty() || bymonthday.contains(&date.day()));
            if matches {
                seen += 1;
                if s >= db::now() - 366 * 86400
                    && !excluded.contains(&s)
                    && !overrides.contains(&(uid.clone(), s))
                {
                    count += insert(
                        &tx,
                        &format!("{prefix}:{s}"),
                        &title,
                        s,
                        s + duration,
                        &notes,
                    )?;
                    if count > 50_000 {
                        return Err("Calendar expansion exceeds 50,000 events".into());
                    }
                }
            }
            date += Duration::days(1);
        }
    }
    tx.commit().map_err(db::err)?;
    Ok(
        json!({"imported":count,"skipped":skipped,"note":"Recurring events are expanded from one year ago to two years ahead. Unsupported rules are skipped."}),
    )
}
pub fn export(c: &Connection) -> Result<String> {
    fn esc(s: &str) -> String {
        s.replace('\\', "\\\\")
            .replace('\n', "\\n")
            .replace(';', "\\;")
            .replace(',', "\\,")
            .replace('\r', "")
    }
    let rows = db::rows(
        c,
        "SELECT id,title,start,end,notes FROM calendar_events ORDER BY start",
        [],
    )?;
    let mut out =
        String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//NebulaTrack//Planner//EN\r\n");
    for r in rows {
        let fmt = |k: &str| {
            DateTime::from_timestamp(r[k].as_i64().unwrap_or(0), 0)
                .map(|d| d.format("%Y%m%dT%H%M%SZ").to_string())
                .unwrap_or_default()
        };
        out.push_str(&format!("BEGIN:VEVENT\r\nUID:nebula-{}@local\r\nDTSTAMP:{}\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{}\r\nDESCRIPTION:{}\r\nEND:VEVENT\r\n",
   r["id"],chrono::Utc::now().format("%Y%m%dT%H%M%SZ"),fmt("start"),fmt("end"),esc(r["title"].as_str().unwrap_or("")),esc(r["notes"].as_str().unwrap_or(""))));
    }
    out.push_str("END:VCALENDAR\r\n");
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timezone_and_weekly() {
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        let date = chrono::Utc::now().date_naive() + Duration::days(2);
        let s=format!("BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:test\nSUMMARY:Class\nDTSTART;TZID=Europe/London:{}T100000\nDTEND;TZID=Europe/London:{}T110000\nRRULE:FREQ=WEEKLY;COUNT=3\nEND:VEVENT\nEND:VCALENDAR",date.format("%Y%m%d"),date.format("%Y%m%d"));
        let a = import(&c, &s, None).unwrap();
        assert_eq!(a["imported"], 3);
        import(&c, &s, None).unwrap();
        let n: i64 = c
            .query_row("SELECT count(*) FROM calendar_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 3);
    }
}
