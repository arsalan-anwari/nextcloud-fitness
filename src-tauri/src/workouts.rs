use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    measurements::{Db, Result, normalize_time},
    plan::{Item, Plan, check_range, check_reps_or_seconds, check_slug},
};

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanOverview {
    id: String,
    title: String,
    weeks: u32,
    days_per_week: u32,
    active: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivePlan {
    round_id: String,
    plan_id: String,
    title: String,
    weeks: u32,
    done: usize,
    total: usize,
    workout: Option<Workout>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Workout {
    week: u32,
    day: u32,
    name: String,
    items: Vec<WorkoutItem>,
    sets: Vec<LoggedSet>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkoutItem {
    target: Item,
    own: Option<Settings>,
    last: Option<LoggedSet>,
    swapped_from: Option<String>,
    skipped: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    reps: Option<u32>,
    weight_kg: Option<f64>,
    rest_seconds: Option<u32>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoggedSet {
    id: String,
    item: u32,
    exercise: String,
    reps: Option<u32>,
    seconds: Option<u32>,
    weight_kg: Option<f64>,
    done_at: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSet {
    round_id: String,
    week: u32,
    day: u32,
    item: u32,
    exercise: String,
    reps: Option<u32>,
    seconds: Option<u32>,
    weight_kg: Option<f64>,
    done_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemChange {
    round_id: String,
    week: u32,
    day: u32,
    item: u32,
    exercise: String,
    skipped: bool,
}

#[tauri::command(async)]
pub fn list_plans(db: Db) -> Result<Vec<PlanOverview>, String> {
    list(&db.lock().unwrap()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn get_plan(db: Db, id: &str) -> Result<Plan, String> {
    get(&db.lock().unwrap(), id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn save_plan(db: Db, plan: Plan) -> Result<String, String> {
    save(&db.lock().unwrap(), plan).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn delete_plan(db: Db, id: &str) -> Result<(), String> {
    delete(&db.lock().unwrap(), id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn start_plan(db: Db, id: &str) -> Result<(), String> {
    start(&db.lock().unwrap(), id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn get_active_plan(db: Db) -> Result<Option<ActivePlan>, String> {
    active(&db.lock().unwrap()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn save_exercise_settings(
    db: Db,
    exercise: &str,
    reps: Option<u32>,
    weight_kg: Option<f64>,
    rest_seconds: Option<u32>,
) -> Result<(), String> {
    let own = Settings {
        reps,
        weight_kg,
        rest_seconds,
    };
    save_settings(&db.lock().unwrap(), exercise, own).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn log_set(db: Db, set: NewSet) -> Result<String, String> {
    log(&db.lock().unwrap(), set).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn undo_set(db: Db, id: &str) -> Result<(), String> {
    undo(&db.lock().unwrap(), id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn change_item(db: Db, change: ItemChange) -> Result<WorkoutItem, String> {
    save_change(&db.lock().unwrap(), change).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn finish_workout(db: Db, round_id: &str, week: u32, day: u32) -> Result<(), String> {
    finish(&db.lock().unwrap(), round_id, week, day).map_err(|e| e.to_string())
}

fn list(db: &Connection) -> Result<Vec<PlanOverview>> {
    let rows = db
        .prepare(
            "SELECT id, body ->> 'title', body ->> 'weeks', body ->> 'days_per_week',
             id IS (SELECT plan_id FROM plan_round WHERE NOT deleted
                    ORDER BY created_at DESC, rowid DESC LIMIT 1)
             FROM plan WHERE NOT deleted ORDER BY created_at, rowid",
        )?
        .query_map([], |row| {
            Ok(PlanOverview {
                id: row.get(0)?,
                title: row.get(1)?,
                weeks: row.get(2)?,
                days_per_week: row.get(3)?,
                active: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

fn get(db: &Connection, id: &str) -> Result<Plan> {
    let body: String = db
        .query_row(
            "SELECT body FROM plan WHERE id = ?1 AND NOT deleted",
            [id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or("plan not found")?;
    Ok(serde_json::from_str(&body)?)
}

fn save(db: &Connection, mut plan: Plan) -> Result<String> {
    if plan.id.is_empty() {
        plan.id = Uuid::new_v4().to_string();
    }
    plan.check()?;
    db.execute(
        "INSERT INTO plan (id, body, device_id) VALUES (?1, ?2, (SELECT id FROM device))
         ON CONFLICT (id) DO UPDATE SET body = excluded.body, deleted = 0,
         changed_at = excluded.changed_at, device_id = excluded.device_id",
        params![plan.id, serde_json::to_string(&plan)?],
    )?;
    Ok(plan.id)
}

fn delete(db: &Connection, id: &str) -> Result<()> {
    let deleted = db.execute(
        "UPDATE plan SET deleted = 1, device_id = (SELECT id FROM device),
         changed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1 AND NOT deleted",
        [id],
    )?;
    if deleted == 0 {
        return Err("plan not found".into());
    }
    Ok(())
}

fn start(db: &Connection, plan_id: &str) -> Result<()> {
    let started = db.execute(
        "INSERT INTO plan_round (id, plan_id, device_id)
         SELECT ?1, id, (SELECT id FROM device) FROM plan WHERE id = ?2 AND NOT deleted",
        [&Uuid::new_v4().to_string(), plan_id],
    )?;
    if started == 0 {
        return Err("plan not found".into());
    }
    Ok(())
}

fn active(db: &Connection) -> Result<Option<ActivePlan>> {
    let round: Option<(String, String)> = db
        .query_row(
            "SELECT round.id, plan.body FROM
             (SELECT id, plan_id FROM plan_round WHERE NOT deleted
              ORDER BY created_at DESC, rowid DESC LIMIT 1) round
             JOIN plan ON plan.id = round.plan_id AND NOT plan.deleted",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((round_id, body)) = round else {
        return Ok(None);
    };
    let plan: Plan = serde_json::from_str(&body)?;
    let finished: HashSet<(u32, u32)> = db
        .prepare("SELECT week, day FROM finished_workout WHERE round_id = ?1 AND NOT deleted")?
        .query_map([&round_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let left: Vec<_> = plan
        .workouts()
        .filter(|(week, day, _)| !finished.contains(&(*week, *day)))
        .collect();
    let total = plan.workouts().count();
    let workout = left
        .first()
        .map(|&(week, day, workout)| -> Result<_> {
            Ok(Workout {
                week,
                day,
                name: workout.name.clone(),
                items: (0..)
                    .zip(&workout.items)
                    .map(|(item, planned)| {
                        workout_item(db, (&round_id, week, day, item), planned.clone())
                    })
                    .collect::<Result<_>>()?,
                sets: logged_sets(db, &round_id, week, day)?,
            })
        })
        .transpose()?;
    Ok(Some(ActivePlan {
        done: total - left.len(),
        total,
        workout,
        round_id,
        plan_id: plan.id,
        title: plan.title,
        weeks: plan.weeks,
    }))
}

fn workout_item(
    db: &Connection,
    place: (&str, u32, u32, u32),
    mut target: Item,
) -> Result<WorkoutItem> {
    let (swap, skipped): (Option<String>, bool) = db
        .query_row(
            "SELECT exercise, skipped FROM workout_change
             WHERE round_id = ?1 AND week = ?2 AND day = ?3 AND item = ?4 AND NOT deleted",
            place,
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .unwrap_or_default();
    let swapped_from = swap.map(|exercise| {
        target.weight_kg = None;
        target.per_side = None;
        target.note = None;
        std::mem::replace(&mut target.exercise, exercise)
    });
    let (round_id, week, day, _) = place;
    let last = db
        .query_row(
            "SELECT id, item, exercise, reps, seconds, weight_kg, done_at FROM logged_set
             WHERE exercise = ?1 AND NOT deleted
             AND NOT (round_id = ?2 AND week = ?3 AND day = ?4)
             ORDER BY julianday(done_at) DESC, rowid DESC LIMIT 1",
            params![target.exercise, round_id, week, day],
            read_set,
        )
        .optional()?;
    let own = db
        .query_row(
            "SELECT reps, weight_kg, rest_seconds FROM exercise_settings
             WHERE exercise = ?1 AND NOT deleted",
            [&target.exercise],
            |row| {
                Ok(Settings {
                    reps: row.get(0)?,
                    weight_kg: row.get(1)?,
                    rest_seconds: row.get(2)?,
                })
            },
        )
        .optional()?;
    if let Some(own) = &own {
        if target.reps.is_some() && own.reps.is_some() {
            target.reps = own.reps;
            target.reps_max = None;
        }
        target.weight_kg = own.weight_kg.or(target.weight_kg);
        target.rest_seconds = own.rest_seconds.unwrap_or(target.rest_seconds);
    }
    Ok(WorkoutItem {
        target,
        own,
        last,
        swapped_from,
        skipped,
    })
}

fn read_set(row: &Row) -> rusqlite::Result<LoggedSet> {
    Ok(LoggedSet {
        id: row.get(0)?,
        item: row.get(1)?,
        exercise: row.get(2)?,
        reps: row.get(3)?,
        seconds: row.get(4)?,
        weight_kg: row.get(5)?,
        done_at: row.get(6)?,
    })
}

fn logged_sets(db: &Connection, round_id: &str, week: u32, day: u32) -> Result<Vec<LoggedSet>> {
    let rows = db
        .prepare(
            "SELECT id, item, exercise, reps, seconds, weight_kg, done_at FROM logged_set
             WHERE round_id = ?1 AND week = ?2 AND day = ?3 AND NOT deleted
             ORDER BY julianday(done_at), rowid",
        )?
        .query_map(params![round_id, week, day], read_set)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

fn save_settings(db: &Connection, exercise: &str, own: Settings) -> Result<()> {
    check_slug(exercise)?;
    check_range("reps", own.reps, 1..=100)?;
    check_range("weight", own.weight_kg, 0.0..=1000.0)?;
    check_range("rest", own.rest_seconds, 0..=900)?;
    db.execute(
        "INSERT INTO exercise_settings
         (exercise, reps, weight_kg, rest_seconds, deleted, device_id)
         VALUES (?1, ?2, ?3, ?4, ?2 IS NULL AND ?3 IS NULL AND ?4 IS NULL,
                 (SELECT id FROM device))
         ON CONFLICT (exercise) DO UPDATE SET reps = excluded.reps,
         weight_kg = excluded.weight_kg, rest_seconds = excluded.rest_seconds,
         deleted = excluded.deleted, changed_at = excluded.changed_at,
         device_id = excluded.device_id",
        params![exercise, own.reps, own.weight_kg, own.rest_seconds],
    )?;
    Ok(())
}

fn current_items(db: &Connection, round_id: &str, week: u32, day: u32) -> Result<Vec<WorkoutItem>> {
    active(db)?
        .filter(|plan| plan.round_id == round_id)
        .and_then(|plan| plan.workout)
        .filter(|workout| (workout.week, workout.day) == (week, day))
        .map(|workout| workout.items)
        .ok_or_else(|| "this is not the current workout".into())
}

fn save_change(db: &Connection, change: ItemChange) -> Result<WorkoutItem> {
    let ItemChange {
        round_id,
        week,
        day,
        item,
        exercise,
        skipped,
    } = change;
    check_slug(&exercise)?;
    let mut items = current_items(db, &round_id, week, day)?;
    let index = item as usize;
    let old = items.get(index).ok_or("exercise not found")?;
    let planned = old.swapped_from.as_ref().unwrap_or(&old.target.exercise);
    let swap = Some(&exercise).filter(|exercise| *exercise != planned);
    db.execute(
        "INSERT INTO workout_change
         (round_id, week, day, item, exercise, skipped, deleted, device_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?5 IS NULL AND NOT ?6, (SELECT id FROM device))
         ON CONFLICT (round_id, week, day, item) DO UPDATE SET
         exercise = excluded.exercise, skipped = excluded.skipped,
         deleted = excluded.deleted, changed_at = excluded.changed_at,
         device_id = excluded.device_id",
        params![round_id, week, day, item, swap, skipped],
    )?;
    items = current_items(db, &round_id, week, day)?;
    Ok(items.swap_remove(index))
}

fn log(db: &Connection, set: NewSet) -> Result<String> {
    check_slug(&set.exercise)?;
    check_reps_or_seconds(set.reps, set.seconds)?;
    check_range("reps", set.reps, 1..=1000)?;
    check_range("seconds", set.seconds, 1..=7200)?;
    check_range("weight", set.weight_kg, 0.0..=1000.0)?;
    let done_at = normalize_time(&set.done_at)?;
    let items = current_items(db, &set.round_id, set.week, set.day)?;
    if set.item as usize >= items.len() {
        return Err("exercise not found".into());
    }
    let id = Uuid::new_v4().to_string();
    db.execute(
        "INSERT INTO logged_set
         (id, round_id, week, day, item, exercise, reps, seconds, weight_kg, done_at, device_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, (SELECT id FROM device))",
        params![
            id,
            set.round_id,
            set.week,
            set.day,
            set.item,
            set.exercise,
            set.reps,
            set.seconds,
            set.weight_kg,
            done_at
        ],
    )?;
    Ok(id)
}

fn undo(db: &Connection, id: &str) -> Result<()> {
    let undone = db.execute(
        "UPDATE logged_set SET deleted = 1, device_id = (SELECT id FROM device),
         changed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1 AND NOT deleted",
        [id],
    )?;
    if undone == 0 {
        return Err("set not found".into());
    }
    Ok(())
}

fn finish(db: &Connection, round_id: &str, week: u32, day: u32) -> Result<()> {
    current_items(db, round_id, week, day)?;
    db.execute(
        "INSERT INTO finished_workout (id, round_id, week, day, device_id)
         VALUES (?1, ?2, ?3, ?4, (SELECT id FROM device))",
        params![Uuid::new_v4().to_string(), round_id, week, day],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::plan::tests::sample;

    fn open() -> Connection {
        crate::db::open(":memory:".as_ref()).unwrap()
    }

    fn save_json(db: &Connection, plan: Value) -> String {
        save(db, serde_json::from_value(plan).unwrap()).unwrap()
    }

    fn started() -> Connection {
        let db = open();
        save_json(&db, sample());
        start(&db, "sample").unwrap();
        db
    }

    fn current(db: &Connection) -> (ActivePlan, Workout) {
        let mut plan = active(db).unwrap().unwrap();
        let workout = plan.workout.take().unwrap();
        (plan, workout)
    }

    fn squat(db: &Connection) -> NewSet {
        let (plan, workout) = current(db);
        NewSet {
            round_id: plan.round_id,
            week: workout.week,
            day: workout.day,
            item: 0,
            exercise: "squat".into(),
            reps: Some(8),
            seconds: None,
            weight_kg: Some(42.5),
            done_at: "2026-12-29T12:00:00+01:00".into(),
        }
    }

    fn finish_current(db: &Connection) {
        let (plan, workout) = current(db);
        finish(db, &plan.round_id, workout.week, workout.day).unwrap();
    }

    #[test]
    fn plans_are_created_edited_and_deleted() {
        let db = open();
        let mut own = sample();
        own.as_object_mut().unwrap().remove("id");
        let id = save_json(&db, own.clone());
        assert_ne!(id, save_json(&db, own.clone()));
        save_json(&db, sample());
        assert_eq!(list(&db).unwrap().len(), 3);
        assert!(active(&db).unwrap().is_none());

        own["id"] = json!(id);
        own["title"] = json!("Mine");
        own["weeks"] = json!(8);
        assert_eq!(save_json(&db, own.clone()), id);
        assert_eq!(serde_json::to_value(get(&db, &id).unwrap()).unwrap(), own);
        start(&db, "sample").unwrap();
        start(&db, &id).unwrap();
        let plans = list(&db).unwrap();
        assert_eq!(
            plans[0],
            PlanOverview {
                id: id.clone(),
                title: "Mine".into(),
                weeks: 8,
                days_per_week: 2,
                active: true,
            }
        );
        assert!(!plans[1].active && !plans[2].active);

        delete(&db, &id).unwrap();
        assert!(list(&db).unwrap().iter().all(|plan| !plan.active));
        assert!(active(&db).unwrap().is_none());
        assert!(get(&db, &id).is_err());
        assert!(delete(&db, &id).is_err());
        assert!(start(&db, &id).is_err());

        own["weeks"] = json!(0);
        assert!(save(&db, serde_json::from_value(own).unwrap()).is_err());
        assert_eq!(list(&db).unwrap().len(), 2);
    }

    #[test]
    fn plan_update_keeps_own_settings() {
        let db = started();
        let own = |reps, weight_kg, rest_seconds| Settings {
            reps,
            weight_kg,
            rest_seconds,
        };
        save_settings(&db, "squat", own(Some(6), Some(60.0), None)).unwrap();
        save_settings(&db, "plank", own(Some(6), None, Some(30))).unwrap();

        let mut update = sample();
        update["version"] = json!(2);
        let item = &mut update["schedule"][0]["days"][0]["items"][0];
        item["sets"] = json!(4);
        item["reps"] = json!(10);
        item["weight_kg"] = json!(50);
        item["rest_seconds"] = json!(120);
        save_json(&db, update);

        let items = current(&db).1.items;
        let squat = &items[0].target;
        assert_eq!((squat.sets, squat.reps, squat.reps_max), (4, Some(6), None));
        assert_eq!((squat.weight_kg, squat.rest_seconds), (Some(60.0), 120));
        assert_eq!(items[0].own, Some(own(Some(6), Some(60.0), None)));
        let plank = &items[1].target;
        assert_eq!((plank.reps, plank.seconds), (None, Some(30)));
        assert_eq!((plank.seconds_max, plank.rest_seconds), (Some(45), 30));

        save_settings(&db, "squat", own(None, None, None)).unwrap();
        let squat = current(&db).1.items.remove(0);
        assert_eq!((squat.target.reps, squat.own), (Some(10), None));

        for bad in [
            own(Some(0), None, None),
            own(None, Some(f64::NAN), None),
            own(None, None, Some(901)),
        ] {
            assert!(save_settings(&db, "squat", bad).is_err());
        }
        assert!(save_settings(&db, "Squat", own(Some(5), None, None)).is_err());
    }

    #[test]
    fn logged_set_survives_plan_deletion() {
        let db = started();
        let set = squat(&db);
        let id = log(&db, set.clone()).unwrap();
        delete(&db, "sample").unwrap();
        assert_eq!(
            logged_sets(&db, &set.round_id, 1, 1).unwrap(),
            [LoggedSet {
                id,
                item: 0,
                exercise: "squat".into(),
                reps: Some(8),
                seconds: None,
                weight_kg: Some(42.5),
                done_at: "2026-12-29T12:00:00+01:00".into(),
            }]
        );
        assert!(log(&db, set).is_err());
    }

    #[test]
    fn logs_and_undoes_sets() {
        let db = started();
        let set = squat(&db);
        let first = log(&db, set.clone()).unwrap();
        let second = log(&db, set.clone()).unwrap();
        undo(&db, &first).unwrap();
        assert!(undo(&db, &first).is_err());
        let ids: Vec<_> = current(&db).1.sets.into_iter().map(|s| s.id).collect();
        assert_eq!(ids, [second]);

        let bad: [fn(&mut NewSet); 9] = [
            |set| set.reps = None,
            |set| set.seconds = Some(30),
            |set| set.reps = Some(0),
            |set| set.weight_kg = Some(-1.0),
            |set| set.exercise = "Squat".into(),
            |set| set.done_at = "2026-12-29".into(),
            |set| set.day = 2,
            |set| set.item = 2,
            |set| set.round_id = "other".into(),
        ];
        for (index, spoil) in bad.iter().enumerate() {
            let mut set = set.clone();
            spoil(&mut set);
            assert!(log(&db, set).is_err(), "case {index}");
        }
        assert_eq!(current(&db).1.sets.len(), 1);
    }

    fn change(db: &Connection, item: u32, exercise: &str, skipped: bool) -> Result<WorkoutItem> {
        let (plan, workout) = current(db);
        save_change(
            db,
            ItemChange {
                round_id: plan.round_id,
                week: workout.week,
                day: workout.day,
                item,
                exercise: exercise.into(),
                skipped,
            },
        )
    }

    #[test]
    fn swaps_and_skips_only_this_workout() {
        let db = started();
        log(&db, squat(&db)).unwrap();
        let settings = Settings {
            reps: None,
            weight_kg: Some(80.0),
            rest_seconds: None,
        };
        save_settings(&db, "leg-press", settings).unwrap();

        let swapped = change(&db, 0, "leg-press", false).unwrap();
        assert_eq!(swapped.swapped_from.as_deref(), Some("squat"));
        assert_eq!(swapped.target.exercise, "leg-press");
        assert_eq!((swapped.target.sets, swapped.target.reps), (3, Some(8)));
        assert_eq!(
            (swapped.target.weight_kg, &swapped.target.note),
            (Some(80.0), &None)
        );
        let skipped = change(&db, 0, "leg-press", true).unwrap();
        assert!(skipped.skipped && skipped.swapped_from.is_some());
        let (_, workout) = current(&db);
        assert_eq!(workout.items[0], skipped);
        assert!(!workout.items[1].skipped);
        assert_eq!(workout.sets[0].exercise, "squat");

        let back = change(&db, 0, "squat", false).unwrap();
        assert_eq!(
            (back.target.weight_kg, back.swapped_from),
            (Some(40.5), None)
        );
        assert!(change(&db, 2, "squat", true).is_err());
        assert!(change(&db, 0, "Leg press", false).is_err());

        change(&db, 0, "plank", true).unwrap();
        for _ in 0..3 {
            finish_current(&db);
        }
        let (_, workout) = current(&db);
        assert_eq!((workout.week, workout.day), (3, 1));
        assert!(!workout.items[0].skipped && workout.items[0].swapped_from.is_none());
    }

    #[test]
    fn last_set_comes_from_an_earlier_workout() {
        let db = started();
        let mut set = squat(&db);
        log(&db, set.clone()).unwrap();
        set.weight_kg = Some(45.0);
        set.done_at = "2026-12-29T11:30:00Z".into();
        let latest = log(&db, set.clone()).unwrap();
        assert_eq!(current(&db).1.items[0].last, None);

        start(&db, "sample").unwrap();
        let last = current(&db).1.items.swap_remove(0).last.unwrap();
        assert_eq!((last.id, last.weight_kg), (latest.clone(), Some(45.0)));
        undo(&db, &latest).unwrap();
        let last = current(&db).1.items.swap_remove(0).last.unwrap();
        assert_eq!(last.weight_kg, Some(42.5));
    }

    #[test]
    fn next_workout_is_the_first_unfinished_of_this_round() {
        let db = started();
        let mut seen = Vec::new();
        while let Some(workout) = active(&db).unwrap().unwrap().workout {
            seen.push((workout.week, workout.day, workout.name));
            finish_current(&db);
        }
        let expected = [
            (1, 1, "A"),
            (1, 2, "B"),
            (2, 1, "C"),
            (3, 1, "A"),
            (3, 2, "B"),
        ];
        assert_eq!(seen, expected.map(|(w, d, name)| (w, d, name.to_string())));
        let plan = active(&db).unwrap().unwrap();
        assert_eq!((plan.done, plan.total), (5, 5));

        start(&db, "sample").unwrap();
        let (again, workout) = current(&db);
        assert_ne!(again.round_id, plan.round_id);
        assert_eq!((again.done, workout.week, workout.day), (0, 1, 1));
        log(&db, squat(&db)).unwrap();
        finish_current(&db);
        assert!(finish(&db, &again.round_id, 1, 1).is_err());
        assert!(finish(&db, &plan.round_id, 1, 2).is_err());
        let (again, workout) = current(&db);
        assert_eq!((again.done, workout.day, workout.sets.len()), (1, 2, 0));
    }
}
