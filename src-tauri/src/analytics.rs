use crate::db::{self, Result};
use chrono::{DateTime, Duration, Local, TimeZone};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
#[derive(Clone, Deserialize, Default)]
pub struct Filter {
    pub start: i64,
    pub end: i64,
    pub app: Option<i64>,
    pub project: Option<i64>,
    pub category: Option<i64>,
    pub apps: Option<Vec<i64>>,
    pub projects: Option<Vec<i64>>,
    pub categories: Option<Vec<i64>>,
}
#[derive(Serialize, Default, Clone)]
struct Totals {
    active: f64,
    coding: f64,
    gaming: f64,
    productive: f64,
    focused: f64,
    idle: f64,
}
#[derive(Default, Clone, Serialize)]
struct Day {
    active: f64,
    coding: f64,
    gaming: f64,
    other: f64,
    productive: f64,
}
fn productive(label: &str) -> bool {
    matches!(
        label,
        "Coding" | "Debugging" | "Research" | "Documentation" | "Building/testing"
    )
}
fn next_midnight(t: i64) -> i64 {
    let Some(dt) = DateTime::from_timestamp(t, 0) else {
        return t.saturating_add(86400);
    };
    let date = dt.with_timezone(&Local).date_naive();
    let Some(next) = date.checked_add_signed(Duration::days(1)) else {
        return t.saturating_add(86400);
    };
    Local
        .from_local_datetime(&next.and_hms_opt(0, 0, 0).unwrap())
        .earliest()
        .map(|d| d.timestamp())
        .unwrap_or(t + 86400)
}
fn add(map: &mut HashMap<String, Value>, key: String, mut row: Value, seconds: f64) {
    let v = map.entry(key).or_insert_with(|| {
        row["seconds"] = json!(0);
        row
    });
    let n = v["seconds"].as_f64().unwrap_or(0.0) + seconds;
    v["seconds"] = json!(n);
}
fn sorted(map: HashMap<String, Value>) -> Vec<Value> {
    let mut v: Vec<_> = map.into_values().collect();
    v.sort_by(|a, b| {
        b["seconds"]
            .as_f64()
            .unwrap_or(0.0)
            .total_cmp(&a["seconds"].as_f64().unwrap_or(0.0))
    });
    v
}
pub fn overview(c: &Connection, f: &Filter) -> Result<Value> {
    if f.end <= f.start || f.start < 0 || f.end > 32_503_680_000 {
        return Err("Invalid date range.".into());
    }
    let mut q=c.prepare("SELECT s.id,s.start,s.end,s.active,s.idle,a.id,a.name,coalesce(cat.id,0),coalesce(cat.name,'Other'),coalesce(cat.color,'#8994b2'),coalesce(p.id,0),coalesce(p.name,'Unassigned'),coalesce(p.color,'#8994b2'),coalesce(l.name,''),s.title,s.source FROM sessions s JOIN applications a ON a.id=s.app_id LEFT JOIN categories cat ON cat.id=s.category_id LEFT JOIN projects p ON p.id=s.project_id LEFT JOIN activity_labels l ON l.id=s.label_id WHERE s.end>?1 AND s.start<?2 AND (?3 IS NULL OR s.app_id=?3) AND (?4 IS NULL OR s.project_id=?4) AND (?5 IS NULL OR s.category_id=?5)
      AND (?6 IS NULL OR s.app_id IN (SELECT value FROM json_each(?6)))
      AND (?7 IS NULL OR s.project_id IN (SELECT value FROM json_each(?7)))
      AND (?8 IS NULL OR s.category_id IN (SELECT value FROM json_each(?8))) ORDER BY s.start DESC").map_err(db::err)?;
    let encode = |v: &Option<Vec<i64>>| {
        v.as_ref()
            .filter(|x| !x.is_empty())
            .map(|x| serde_json::to_string(x).unwrap_or_default())
    };
    if [&f.apps, &f.projects, &f.categories]
        .iter()
        .any(|v| v.as_ref().map(|x| x.len() > 500).unwrap_or(false))
    {
        return Err("Too many filters".into());
    }
    let mut it = q
        .query(params![
            f.start,
            f.end,
            f.app,
            f.project,
            f.category,
            encode(&f.apps),
            encode(&f.projects),
            encode(&f.categories)
        ])
        .map_err(db::err)?;
    let mut totals = Totals::default();
    let mut days = std::collections::BTreeMap::<String, Day>::new();
    let mut apps = HashMap::new();
    let mut cats = HashMap::new();
    let mut projects = HashMap::new();
    let mut labels = HashMap::new();
    let mut nested = HashMap::new();
    let mut recent = Vec::new();
    let mut chain: Option<(i64, i64, f64, bool)> = None;
    while let Some(r) = it.next().map_err(db::err)? {
        let id: i64 = r.get(0).map_err(db::err)?;
        let start: i64 = r.get(1).map_err(db::err)?;
        let end: i64 = r.get(2).map_err(db::err)?;
        let active: i64 = r.get(3).map_err(db::err)?;
        let idle: i64 = r.get(4).map_err(db::err)?;
        let app: i64 = r.get(5).map_err(db::err)?;
        let name: String = r.get(6).map_err(db::err)?;
        let cat: i64 = r.get(7).map_err(db::err)?;
        let cname: String = r.get(8).map_err(db::err)?;
        let color: String = r.get(9).map_err(db::err)?;
        let project: i64 = r.get(10).map_err(db::err)?;
        let pname: String = r.get(11).map_err(db::err)?;
        let pcolor: String = r.get(12).map_err(db::err)?;
        let label: String = r.get(13).map_err(db::err)?;
        let title: String = r.get(14).map_err(db::err)?;
        let source: String = r.get(15).map_err(db::err)?;
        let lo = start.max(f.start);
        let hi = end.min(f.end);
        if hi <= lo || end <= start {
            continue;
        }
        let ratio = (hi - lo) as f64 / (end - start) as f64;
        let sec = active as f64 * ratio;
        totals.active += sec;
        totals.idle += idle as f64 * ratio;
        let coding = label == "Coding" || (label.is_empty() && cname == "Coding");
        if coding {
            totals.coding += sec
        }
        if cname == "Gaming" {
            totals.gaming += sec
        }
        if productive(&label) {
            totals.productive += sec
        }
        if sec > 0.0 && idle == 0 {
            let (length, already) = match chain {
                Some((old_app, old_start, length, hit))
                    if old_app == app && old_start - hi <= 8 && old_start >= hi =>
                {
                    (length + sec, hit)
                }
                _ => (sec, false),
            };
            let hit = length >= 1500.0;
            if hit {
                totals.focused += if already { sec } else { length };
            }
            chain = Some((app, lo, length, hit));
        } else {
            chain = None
        }
        if sec > 0.0 {
            add(
                &mut apps,
                app.to_string(),
                json!({"id":app,"name":name,"category":cname,"color":color}),
                sec,
            );
            add(
                &mut cats,
                cat.to_string(),
                json!({"id":cat,"name":cname,"color":color}),
                sec,
            );
            add(
                &mut projects,
                project.to_string(),
                json!({"id":project,"name":pname,"color":pcolor}),
                sec,
            );
            let lname = if label.is_empty() {
                "Unclassified"
            } else {
                &label
            };
            add(&mut labels, lname.to_string(), json!({"name":lname}), sec);
            add(
                &mut nested,
                format!("{cat}:{lname}"),
                json!({"name":lname,"category":cname,"category_id":cat,"color":color}),
                sec,
            );
        }
        let mut cursor = lo;
        while cursor < hi {
            let boundary = next_midnight(cursor).min(hi);
            if boundary <= cursor {
                break;
            }
            let date = DateTime::from_timestamp(cursor, 0)
                .map(|d| d.with_timezone(&Local).format("%Y-%m-%d").to_string())
                .unwrap_or_default();
            let s = active as f64 * (boundary - cursor) as f64 / (end - start) as f64;
            let day = days.entry(date).or_default();
            day.active += s;
            if coding {
                day.coding += s
            } else if cname == "Gaming" {
                day.gaming += s
            } else {
                day.other += s
            }
            if productive(&label) {
                day.productive += s
            }
            cursor = boundary;
        }
        if recent.len() < 50 {
            recent.push(json!({"id":id,"app_id":app,"name":name,"start":start,"end":end,"active":sec,"idle":idle,"title":title,"category":cname,"project":pname,"label":label,"source":source}));
        }
    }
    let productivity = if totals.active > 0.0 {
        100.0 * totals.productive / totals.active
    } else {
        0.0
    };
    let focus = if totals.active > 0.0 {
        10.0 * totals.focused / totals.active
    } else {
        0.0
    };
    Ok(
        json!({"totals":totals,"productivity":productivity,"focus":focus,"days":days,"apps":sorted(apps),"categories":sorted(cats),"projects":sorted(projects),"labels":sorted(labels),"nested":sorted(nested),"recent":recent}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clips_and_classifies() {
        let c = db::open(std::path::Path::new(":memory:")).unwrap();
        c.execute_batch("INSERT INTO applications(id,identity,name,category_id) VALUES(1,'code','Code',1);
   INSERT INTO sessions(app_id,start,end,active,idle,category_id,label_id,source) VALUES(1,100,200,100,0,1,1,'test');").unwrap();
        let v = overview(
            &c,
            &Filter {
                start: 150,
                end: 250,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(v["totals"]["active"], 50.0);
        assert_eq!(v["productivity"], 100.0);
        let filtered = overview(
            &c,
            &Filter {
                start: 0,
                end: 300,
                apps: Some(vec![1]),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(filtered["totals"]["active"], 100.0);
        let empty = overview(
            &c,
            &Filter {
                start: 0,
                end: 300,
                apps: Some(vec![999]),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(empty["totals"]["active"], 0.0);
    }
}
