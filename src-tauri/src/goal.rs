use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    db::{lock, next_change},
    measurements::{Db, Result, normalize_time},
    plan::check_range,
};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    kind: String,
    target_kg: f64,
    weekly_rate_kg: Option<f64>,
    started_at: String,
}

#[tauri::command(async)]
pub fn get_goal(db: Db) -> Result<Option<Goal>, String> {
    get(&lock(&db)).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn save_goal(db: Db, goal: Goal) -> Result<(), String> {
    save(&lock(&db), goal).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn delete_goal(db: Db) -> Result<(), String> {
    delete(&lock(&db)).map_err(|e| e.to_string())
}

/// What must also hold without the logged weights
pub fn check_values(kind: &str, target_kg: f64, weekly_rate_kg: Option<f64>) -> Result<()> {
    check_range("target weight", target_kg, 20.0..=500.0)?;
    check_range("weekly rate", weekly_rate_kg, 0.1..=2.0)?;
    let has_rate = match kind {
        "cut" | "gain" => true,
        "maintain" => false,
        kind => return Err(format!("unknown goal {kind}").into()),
    };
    if weekly_rate_kg.is_some() != has_rate {
        return Err("a cut or gain needs a weekly rate, maintain has none".into());
    }
    Ok(())
}

fn check(db: &Connection, goal: &Goal) -> Result<()> {
    check_values(&goal.kind, goal.target_kg, goal.weekly_rate_kg)?;
    let weight: f64 = db
        .query_row(
            "SELECT value FROM measurement WHERE metric = 'weight' AND NOT deleted
             ORDER BY julianday(measured_at) DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?
        .ok_or("log your weight before setting a goal")?;
    let fits = match goal.kind.as_str() {
        "cut" => goal.target_kg < weight,
        "gain" => goal.target_kg > weight,
        // The extra gram absorbs rounding, so the limits shown in the app are accepted.
        _ => (goal.target_kg - weight).abs() <= weight * 0.02 + 0.001,
    };
    if !fits {
        return Err(format!(
            "a target of {} kg does not fit the goal {} at {weight} kg",
            goal.target_kg, goal.kind
        )
        .into());
    }
    Ok(())
}

/// Phones can each have made a goal. The latest change to any of them counts, also a deletion.
const LATEST: &str = "SELECT * FROM goal ORDER BY changed_at DESC, deleted DESC, id DESC LIMIT 1";

pub fn get(db: &Connection) -> Result<Option<Goal>> {
    Ok(db
        .query_row(
            &format!(
                "SELECT kind, target_kg, weekly_rate_kg, started_at FROM ({LATEST})
                 WHERE NOT deleted"
            ),
            [],
            |row| {
                Ok(Goal {
                    kind: row.get(0)?,
                    target_kg: row.get(1)?,
                    weekly_rate_kg: row.get(2)?,
                    started_at: row.get(3)?,
                })
            },
        )
        .optional()?)
}

pub fn save(db: &Connection, goal: Goal) -> Result<()> {
    check(db, &goal)?;
    db.execute(
        &format!(
            "INSERT INTO goal
             (id, kind, target_kg, weekly_rate_kg, started_at, changed_at, device_id)
             VALUES (coalesce((SELECT id FROM ({LATEST}) WHERE NOT deleted), ?1),
                     ?2, ?3, ?4, ?5, {}, (SELECT id FROM device))
             ON CONFLICT (id) DO UPDATE SET kind = excluded.kind, target_kg = excluded.target_kg,
             weekly_rate_kg = excluded.weekly_rate_kg, started_at = excluded.started_at,
             changed_at = excluded.changed_at, device_id = excluded.device_id",
            next_change("(SELECT max(changed_at) FROM goal)")
        ),
        params![
            Uuid::new_v4().to_string(),
            goal.kind,
            goal.target_kg,
            goal.weekly_rate_kg,
            normalize_time(&goal.started_at)?
        ],
    )?;
    Ok(())
}

pub fn delete(db: &Connection) -> Result<()> {
    let deleted = db.execute(
        &format!(
            "UPDATE goal SET deleted = 1, device_id = (SELECT id FROM device), changed_at = {}
             WHERE id = (SELECT id FROM ({LATEST}) WHERE NOT deleted)",
            next_change("changed_at")
        ),
        [],
    )?;
    if deleted == 0 {
        return Err("goal not found".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_at(weight: f64) -> Connection {
        let db = crate::db::open(":memory:".as_ref()).unwrap();
        db.execute(
            "INSERT INTO measurement (id, metric, value, measured_at, device_id) VALUES
             ('old', 'weight', 200, '2026-12-01T08:00:00Z', 'a'),
             ('now', 'weight', ?1, '2026-12-29T08:00:00Z', 'a'),
             ('gone', 'weight', 30, '2026-12-30T08:00:00Z', 'a')",
            [weight],
        )
        .unwrap();
        db.execute("UPDATE measurement SET deleted = 1 WHERE id = 'gone'", [])
            .unwrap();
        db
    }

    fn goal(kind: &str, target_kg: f64, weekly_rate_kg: Option<f64>) -> Goal {
        Goal {
            kind: kind.into(),
            target_kg,
            weekly_rate_kg,
            started_at: "2026-12-29T08:00:00+01:00".into(),
        }
    }

    #[test]
    fn one_goal_is_set_changed_and_removed() {
        let db = open_at(82.4);
        assert_eq!(get(&db).unwrap(), None);
        assert!(delete(&db).is_err());

        save(&db, goal("cut", 78.0, Some(0.5))).unwrap();
        db.execute(
            "UPDATE goal SET created_at = 'old', changed_at = '2020', device_id = 'other'",
            [],
        )
        .unwrap();
        let changed = goal("maintain", 82.0, None);
        save(&db, changed.clone()).unwrap();
        assert_eq!(get(&db).unwrap(), Some(changed));

        let stored = || -> (u32, String, bool, bool, bool) {
            db.query_row(
                "SELECT count(*), created_at, changed_at > '2026', deleted,
                 device_id = (SELECT id FROM device) FROM goal",
                [],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .unwrap()
        };
        assert_eq!(stored(), (1, "old".into(), true, false, true));

        delete(&db).unwrap();
        assert_eq!(get(&db).unwrap(), None);
        assert_eq!(stored(), (1, "old".into(), true, true, true));

        let next = goal("gain", 85.0, Some(0.2));
        save(&db, next.clone()).unwrap();
        assert_eq!(get(&db).unwrap(), Some(next));
        assert_eq!(stored().0, 2);
    }

    #[test]
    fn rejects_goals_that_do_not_fit() {
        let db = open_at(85.0);
        for good in [
            goal("cut", 84.9, Some(0.1)),
            goal("gain", 85.1, Some(2.0)),
            goal("maintain", 83.3, None),
            goal("maintain", 86.7, None),
        ] {
            save(&db, good).unwrap();
        }
        let kept = get(&db).unwrap();
        for bad in [
            goal("cut", 85.0, Some(0.5)),
            goal("cut", 19.9, Some(0.5)),
            goal("cut", f64::NAN, Some(0.5)),
            goal("cut", 80.0, None),
            goal("cut", 80.0, Some(0.05)),
            goal("cut", 80.0, Some(2.1)),
            goal("gain", 85.0, Some(0.5)),
            goal("gain", 500.1, Some(0.5)),
            goal("maintain", 83.2, None),
            goal("maintain", 86.8, None),
            goal("maintain", 85.0, Some(0.5)),
            goal("bulk", 90.0, Some(0.5)),
            Goal {
                started_at: "2026-12-29".into(),
                ..goal("cut", 80.0, Some(0.5))
            },
        ] {
            assert!(save(&db, bad.clone()).is_err(), "{bad:?}");
        }
        assert_eq!(get(&db).unwrap(), kept);
    }

    #[test]
    fn needs_a_logged_weight() {
        let db = crate::db::open(":memory:".as_ref()).unwrap();
        assert!(save(&db, goal("cut", 78.0, Some(0.5))).is_err());
    }
}
