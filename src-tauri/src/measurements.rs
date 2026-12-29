use std::{error::Error, sync::Mutex};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use tauri::State;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

pub type Result<T, E = Box<dyn Error>> = std::result::Result<T, E>;
pub type Db<'a> = State<'a, Mutex<Connection>>;

// Always later than the replaced version, so a slow clock can't make a change lose in a sync.
const NEXT_CHANGE: &str = "max(strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%fZ', changed_at, '+0.001 seconds'))";

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    id: String,
    metric: String,
    value: f64,
    measured_at: String,
}

#[tauri::command(async)]
pub fn add_measurement(
    db: Db,
    metric: &str,
    value: f64,
    measured_at: &str,
) -> Result<String, String> {
    add(&db.lock().unwrap(), metric, value, measured_at).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn edit_measurement(db: Db, id: &str, value: f64, measured_at: &str) -> Result<(), String> {
    edit(&db.lock().unwrap(), id, value, measured_at).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn delete_measurement(db: Db, id: &str) -> Result<(), String> {
    delete(&db.lock().unwrap(), id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn list_measurements(db: Db) -> Result<Vec<Measurement>, String> {
    list(&db.lock().unwrap()).map_err(|e| e.to_string())
}

pub fn check_value(metric: &str, value: f64) -> Result<()> {
    let (range, unit) = match metric {
        "weight" => (20.0..=500.0, "kg"),
        "waist" | "hips" | "chest" => (30.0..=300.0, "cm"),
        "upper_arm" => (10.0..=100.0, "cm"),
        "thigh" => (20.0..=150.0, "cm"),
        "neck" => (15.0..=100.0, "cm"),
        "body_fat" => (2.0..=80.0, "%"),
        _ => return Err(format!("unknown metric {metric}").into()),
    };
    if !range.contains(&value) {
        let (min, max) = range.into_inner();
        return Err(format!("{metric} must be between {min} and {max} {unit}").into());
    }
    Ok(())
}

pub fn normalize_time(time: &str) -> Result<String> {
    Ok(OffsetDateTime::parse(time, &Rfc3339)?.format(&Rfc3339)?)
}

pub fn add(db: &Connection, metric: &str, value: f64, measured_at: &str) -> Result<String> {
    check_value(metric, value)?;
    let id = Uuid::new_v4().to_string();
    db.execute(
        "INSERT INTO measurement (id, metric, value, measured_at, device_id)
         VALUES (?1, ?2, ?3, ?4, (SELECT id FROM device))",
        params![id, metric, value, normalize_time(measured_at)?],
    )?;
    Ok(id)
}

pub fn edit(db: &Connection, id: &str, value: f64, measured_at: &str) -> Result<()> {
    let metric: String = db
        .query_row(
            "SELECT metric FROM measurement WHERE id = ?1 AND NOT deleted",
            [id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or("measurement not found")?;
    check_value(&metric, value)?;
    db.execute(
        &format!(
            "UPDATE measurement SET value = ?2, measured_at = ?3,
             device_id = (SELECT id FROM device), changed_at = {NEXT_CHANGE} WHERE id = ?1"
        ),
        params![id, value, normalize_time(measured_at)?],
    )?;
    Ok(())
}

pub fn delete(db: &Connection, id: &str) -> Result<()> {
    let deleted = db.execute(
        &format!(
            "UPDATE measurement SET deleted = 1, device_id = (SELECT id FROM device),
             changed_at = {NEXT_CHANGE} WHERE id = ?1 AND NOT deleted"
        ),
        [id],
    )?;
    if deleted == 0 {
        return Err("measurement not found".into());
    }
    Ok(())
}

pub fn list(db: &Connection) -> Result<Vec<Measurement>> {
    let rows = db
        .prepare(
            "SELECT id, metric, value, measured_at FROM measurement
             WHERE NOT deleted ORDER BY julianday(measured_at) DESC",
        )?
        .query_map([], |row| {
            Ok(Measurement {
                id: row.get(0)?,
                metric: row.get(1)?,
                value: row.get(2)?,
                measured_at: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: &str = "2026-12-29T12:00:00+01:00";

    fn open() -> Connection {
        crate::db::open(":memory:".as_ref()).unwrap()
    }

    #[test]
    fn add_edit_delete() {
        let db = open();
        let id = add(&db, "weight", 80.5, NOON).unwrap();
        // Looks like it was written long ago on another device, so the changes below are visible.
        let backdate = || {
            db.execute(
                "UPDATE measurement SET created_at = 'old', changed_at = '2020-01-01T00:00:00.000Z',
                 device_id = 'other'",
                [],
            )
            .unwrap()
        };
        let stored = || -> (String, bool, bool, bool) {
            db.query_row(
                "SELECT created_at, changed_at > '2026', deleted,
                 device_id = (SELECT id FROM device) FROM measurement",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap()
        };
        assert!(stored().1 && !stored().2 && stored().3);

        backdate();
        edit(&db, &id, 79.9, "2026-12-28T07:30:00-05:00").unwrap();
        assert_eq!(stored(), ("old".into(), true, false, true));
        assert_eq!(
            list(&db).unwrap(),
            [Measurement {
                id: id.clone(),
                metric: "weight".into(),
                value: 79.9,
                measured_at: "2026-12-28T07:30:00-05:00".into(),
            }]
        );

        backdate();
        delete(&db, &id).unwrap();
        assert_eq!(stored(), ("old".into(), true, true, true));
        assert_eq!(list(&db).unwrap(), []);
        assert!(edit(&db, &id, 79.9, NOON).is_err());
        assert!(delete(&db, &id).is_err());
    }

    #[test]
    fn changes_are_later_than_the_version_they_replace() {
        let db = open();
        let id = add(&db, "weight", 80.5, NOON).unwrap();
        db.execute(
            "UPDATE measurement SET changed_at = '2100-12-31T23:59:59.999Z'",
            [],
        )
        .unwrap();
        let changed_at = || -> String {
            db.query_row("SELECT changed_at FROM measurement", [], |row| row.get(0))
                .unwrap()
        };
        edit(&db, &id, 79.9, NOON).unwrap();
        assert_eq!(changed_at(), "2101-01-01T00:00:00.000Z");
        delete(&db, &id).unwrap();
        assert_eq!(changed_at(), "2101-01-01T00:00:00.001Z");
    }

    #[test]
    fn lists_newest_first_across_offsets() {
        let db = open();
        let older = add(&db, "waist", 90.0, "2026-12-29T12:00:00+05:00").unwrap();
        let newer = add(&db, "waist", 90.0, "2026-12-29T09:00:00Z").unwrap();
        let ids: Vec<_> = list(&db).unwrap().into_iter().map(|m| m.id).collect();
        assert_eq!(ids, [newer, older]);
    }

    #[test]
    fn rejects_bad_input() {
        let db = open();
        for (metric, min, max) in [
            ("weight", 20.0, 500.0),
            ("waist", 30.0, 300.0),
            ("hips", 30.0, 300.0),
            ("chest", 30.0, 300.0),
            ("upper_arm", 10.0, 100.0),
            ("thigh", 20.0, 150.0),
            ("neck", 15.0, 100.0),
            ("body_fat", 2.0, 80.0),
        ] {
            add(&db, metric, min, NOON).unwrap();
            let id = add(&db, metric, max, NOON).unwrap();
            for value in [min - 0.1, max + 0.1, f64::NAN] {
                assert!(add(&db, metric, value, NOON).is_err(), "{metric} {value}");
                assert!(edit(&db, &id, value, NOON).is_err(), "{metric} {value}");
            }
        }
        assert!(add(&db, "height", 180.0, NOON).is_err());
        assert!(add(&db, "weight", 80.0, "2026-12-29T12:00:00").is_err());
        assert_eq!(list(&db).unwrap().len(), 16);
    }
}
