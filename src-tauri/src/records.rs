use std::cmp::Ordering;

use rusqlite::{
    Connection, OptionalExtension, Row, params_from_iter,
    types::{Value as Sql, ValueRef},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::{
    db::next_change,
    goal,
    library::is_library,
    measurements::{Result, normalize_time},
    mhealth::{self, Header, data_point, schema_id},
    plan::{Plan, check_slug, check_weekdays},
    workouts::{self, check_monday},
};

const NAMESPACE: &str = "nextcloud-fitness";
const VERSION: &str = "1.0";
const OWN_COPY: &str = " (my version)";

/// A table that is synced with its columns as the fields of a data point
pub struct Kind {
    pub table: &'static str,
    schema: &'static str,
    /// What makes two rows on different phones the same. An id is not in the body.
    key: &'static [&'static str],
    fields: &'static [&'static str],
}

pub static KINDS: [Kind; 7] = [
    Kind {
        table: "plan",
        schema: "workout-plan",
        key: &["id"],
        fields: &["body"],
    },
    Kind {
        table: "plan_round",
        schema: "plan-round",
        key: &["id"],
        fields: &["plan_id", "starts_on", "weekdays"],
    },
    Kind {
        table: "logged_set",
        schema: "workout-set",
        key: &["id"],
        fields: &[
            "round_id",
            "week",
            "day",
            "item",
            "exercise",
            "reps",
            "seconds",
            "weight_kg",
            "done_at",
        ],
    },
    Kind {
        table: "finished_workout",
        schema: "finished-workout",
        key: &["id"],
        fields: &["round_id", "week", "day"],
    },
    Kind {
        table: "workout_change",
        schema: "workout-change",
        key: &["round_id", "week", "day", "item"],
        fields: &["exercise", "skipped"],
    },
    Kind {
        table: "exercise_settings",
        schema: "exercise-settings",
        key: &["exercise"],
        fields: &["reps", "weight_kg", "rest_seconds"],
    },
    Kind {
        table: "goal",
        schema: "weight-goal",
        key: &["id"],
        fields: &["kind", "target_kg", "weekly_rate_kg", "started_at"],
    },
];

#[derive(Deserialize, Serialize)]
struct Round {
    plan_id: String,
    starts_on: Option<String>,
    weekdays: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct Set {
    round_id: Uuid,
    week: u32,
    day: u32,
    item: u32,
    exercise: String,
    reps: Option<u32>,
    seconds: Option<u32>,
    weight_kg: Option<f64>,
    done_at: String,
}

#[derive(Deserialize, Serialize)]
struct Finished {
    round_id: Uuid,
    week: u32,
    day: u32,
}

#[derive(Deserialize, Serialize)]
struct Change {
    round_id: Uuid,
    week: u32,
    day: u32,
    item: u32,
    exercise: Option<String>,
    skipped: bool,
}

#[derive(Deserialize, Serialize)]
struct Settings {
    exercise: String,
    reps: Option<u32>,
    weight_kg: Option<f64>,
    rest_seconds: Option<u32>,
}

#[derive(Deserialize, Serialize)]
struct Goal {
    kind: String,
    target_kg: f64,
    weekly_rate_kg: Option<f64>,
    started_at: String,
}

/// One version of a row
pub struct Record {
    header: Header,
    body: Value,
}

impl Kind {
    pub fn of(point: &Value) -> Option<&'static Self> {
        let [namespace, name, version] = schema_id(point).ok()?;
        KINDS
            .iter()
            .find(|kind| namespace == NAMESPACE && name == kind.schema && version == VERSION)
    }

    pub fn read_row(&self, row: &Row) -> Result<Record> {
        let body = if self.table == "plan" {
            serde_json::from_str(&row.get::<_, String>("body")?)?
        } else {
            let mut body = Map::new();
            for name in self.key.iter().chain(self.fields) {
                let value = match row.get_ref(*name)? {
                    ValueRef::Integer(value) if *name == "skipped" => json!(value != 0),
                    ValueRef::Integer(value) => json!(value),
                    ValueRef::Real(value) => json!(value),
                    ValueRef::Text(_) if *name != "id" => json!(row.get::<_, String>(*name)?),
                    _ => continue,
                };
                body.insert((*name).into(), value);
            }
            Value::Object(body)
        };
        let id = match self.key {
            ["id"] => Some(row.get("id")?),
            _ => None,
        };
        Ok(Record {
            header: Header {
                uuid: self.uuid(id, &body),
                created_at: row.get("created_at")?,
                changed_at: row.get("changed_at")?,
                deleted: row.get("deleted")?,
                device_id: row.get("device_id")?,
            },
            body,
        })
    }

    pub fn to_data_point(&self, record: Record) -> Value {
        data_point(
            [NAMESPACE, self.schema, VERSION],
            record.header,
            record.body,
        )
    }

    /// Applies the same rules as the commands
    pub fn read_point(&self, point: &Value) -> Result<Record> {
        let mut header = mhealth::header(point)?;
        let body = self.check(point)?;
        header.uuid = self.uuid(Some(header.uuid), &body);
        Ok(Record { header, body })
    }

    /// Plans, settings and changes have no random id, so theirs follows from what they are about.
    fn uuid(&self, id: Option<String>, body: &Value) -> String {
        let name = match id {
            _ if self.table == "plan" => text(&body["id"]),
            Some(id) if self.key == ["id"] => return id,
            _ => {
                let key: Vec<_> = self.key.iter().map(|name| text(&body[*name])).collect();
                key.join("/")
            }
        };
        let name = format!("{NAMESPACE}:{}:{name}", self.schema);
        Uuid::new_v5(&Uuid::NAMESPACE_URL, name.as_bytes()).to_string()
    }

    /// Returns the body without unknown fields
    fn check(&self, point: &Value) -> Result<Value> {
        let body = &point["body"];
        let body = match self.table {
            "plan" => {
                let plan: Plan = read(body)?;
                plan.check()?;
                serde_json::to_value(plan)?
            }
            "plan_round" => {
                let round: Round = read(body)?;
                check_slug(&round.plan_id)?;
                round.starts_on.as_deref().map_or(Ok(()), check_monday)?;
                round.weekdays.as_deref().map_or(Ok(()), check_weekdays)?;
                serde_json::to_value(round)?
            }
            "logged_set" => {
                let mut set: Set = read(body)?;
                workouts::check_place(set.week, set.day, set.item)?;
                workouts::check_set(&set.exercise, set.reps, set.seconds, set.weight_kg)?;
                mhealth::date(point, "/body/done_at")?;
                set.done_at = normalize_time(&set.done_at)?;
                serde_json::to_value(set)?
            }
            "finished_workout" => {
                let finished: Finished = read(body)?;
                workouts::check_place(finished.week, finished.day, 0)?;
                serde_json::to_value(finished)?
            }
            "workout_change" => {
                let change: Change = read(body)?;
                workouts::check_place(change.week, change.day, change.item)?;
                change.exercise.as_deref().map_or(Ok(()), check_slug)?;
                serde_json::to_value(change)?
            }
            "exercise_settings" => {
                let own: Settings = read(body)?;
                let Settings { exercise, .. } = &own;
                workouts::check_settings(exercise, own.reps, own.weight_kg, own.rest_seconds)?;
                serde_json::to_value(own)?
            }
            _ => {
                let mut goal: Goal = read(body)?;
                goal::check_values(&goal.kind, goal.target_kg, goal.weekly_rate_kg)?;
                mhealth::date(point, "/body/started_at")?;
                goal.started_at = normalize_time(&goal.started_at)?;
                serde_json::to_value(goal)?
            }
        };
        Ok(match body {
            Value::Object(fields) => fields
                .into_iter()
                .filter(|(_, value)| !value.is_null())
                .collect(),
            body => body,
        })
    }

    /// Whether it changed anything on this phone
    pub fn merge(&self, db: &Connection, record: &Record) -> Result<bool> {
        let value = |name: &str| match (name, &record.body[name]) {
            ("id", Value::String(plan_id)) => Sql::Text(plan_id.clone()),
            ("id", _) => Sql::Text(record.header.uuid.clone()),
            ("body", _) => Sql::Text(record.body.to_string()),
            (_, Value::Null) => Sql::Null,
            (_, Value::Bool(value)) => Sql::Integer((*value).into()),
            (_, Value::Number(value)) => match value.as_i64() {
                Some(value) => Sql::Integer(value),
                None => Sql::Real(value.as_f64().unwrap_or_default()),
            },
            (_, value) => Sql::Text(text(value)),
        };
        let table = self.table;
        let key = self.key.join(", ");
        let places = |count: usize| vec!["?"; count].join(", ");
        let local = db
            .query_row(
                &format!(
                    "SELECT * FROM {table} WHERE ({key}) = ({})",
                    places(self.key.len())
                ),
                params_from_iter(self.key.iter().map(|name| value(name))),
                |row| Ok(self.read_row(row)),
            )
            .optional()?
            .transpose()?;
        let wins = local
            .as_ref()
            .is_none_or(|local| record.compare(local).is_gt());
        let kept = match &local {
            Some(local) if table == "plan" => {
                let (old, new) = if wins {
                    (local, record)
                } else {
                    (record, local)
                };
                match old.own_copy(new, &device(db)?) {
                    Some(copy) => self.merge(db, &copy)?,
                    None => false,
                }
            }
            _ => false,
        };
        if !wins {
            return Ok(kept);
        }
        let header = &record.header;
        let version = [
            ("created_at", Sql::Text(header.created_at.clone())),
            ("changed_at", Sql::Text(header.changed_at.clone())),
            ("deleted", Sql::Integer(header.deleted.into())),
            ("device_id", Sql::Text(header.device_id.clone())),
        ];
        let own = self
            .key
            .iter()
            .chain(self.fields)
            .map(|name| (*name, value(name)));
        let (names, values): (Vec<_>, Vec<_>) = own.chain(version).unzip();
        let update: Vec<_> = names
            .iter()
            .map(|name| format!("{name} = excluded.{name}"))
            .collect();
        db.execute(
            &format!(
                "INSERT INTO {table} ({}) VALUES ({}) ON CONFLICT ({key}) DO UPDATE SET {}",
                names.join(", "),
                places(names.len()),
                update.join(", ")
            ),
            params_from_iter(values),
        )?;
        Ok(true)
    }
}

impl Record {
    /// What the user changed in a library plan, when a newer version of that plan replaces it. Has
    /// the same id on every phone, so they don't each add one.
    fn own_copy(&self, new: &Self, device_id: &str) -> Option<Self> {
        let version = |record: &Self| record.body["version"].as_u64();
        let Header {
            created_at,
            changed_at,
            deleted,
            ..
        } = &self.header;
        let is_edited = is_library(self.body["id"].as_str()?) && changed_at != created_at;
        if !is_edited || *deleted || new.header.deleted || version(self) >= version(new) {
            return None;
        }
        let name = format!("{NAMESPACE}:own-copy:{changed_at}:{}", self.body);
        let id = Uuid::new_v5(&Uuid::NAMESPACE_URL, name.as_bytes()).to_string();
        let title: String = text(&self.body["title"])
            .chars()
            .take(60 - OWN_COPY.len())
            .collect();
        let mut body = self.body.clone();
        body["id"] = id.clone().into();
        body["version"] = 1.into();
        body["title"] = format!("{}{OWN_COPY}", title.trim_end()).into();
        Some(Self {
            header: Header {
                uuid: id,
                created_at: changed_at.clone(),
                changed_at: changed_at.clone(),
                deleted: false,
                device_id: device_id.into(),
            },
            body,
        })
    }

    /// The same order as mhealth::compare_versions
    fn compare(&self, other: &Self) -> Ordering {
        let version = |record: &Self| {
            let header = record.header.clone();
            let body = record.body.to_string();
            (
                header.changed_at,
                header.deleted,
                header.device_id,
                body,
                header.created_at,
            )
        };
        version(self).cmp(&version(other))
    }
}

/// Installs or updates a library plan. Its two times stay equal until the user changes it, and
/// both are synced, so every phone knows if a plan was edited.
pub fn install_plan(db: &Connection, plan: &Plan) -> Result<()> {
    let now = next_change("(SELECT changed_at FROM plan WHERE id = ?1)");
    let now: String = db.query_row(&format!("SELECT {now}"), [&plan.id], |row| row.get(0))?;
    let record = Record {
        header: Header {
            uuid: String::new(),
            created_at: now.clone(),
            changed_at: now,
            deleted: false,
            device_id: device(db)?,
        },
        body: serde_json::to_value(plan)?,
    };
    let [kind, ..] = &KINDS;
    kind.merge(db, &record)?;
    Ok(())
}

fn device(db: &Connection) -> rusqlite::Result<String> {
    db.query_row("SELECT id FROM device", [], |row| row.get(0))
}

fn read<T: DeserializeOwned>(body: &Value) -> Result<T> {
    Ok(T::deserialize(body)?)
}

fn text(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mhealth::tests::check_all_schemas, plan::tests::sample};

    const ID: &str = "0b6b6a3e-3c39-4f0e-9d0e-4b7c5f1f2a10";
    const ROUND: &str = "7d4a9f52-58f5-4b57-8a43-0a5c3f1c9b11";
    const TIME: &str = "2026-12-29T08:00:00+01:00";

    fn kind(table: &str) -> &'static Kind {
        KINDS.iter().find(|kind| kind.table == table).unwrap()
    }

    /// Bodies with every field and with as few as possible
    fn bodies() -> Vec<(&'static Kind, Value)> {
        let mut plan = sample();
        for optional in ["description", "goal", "author", "exercises", "assets"] {
            plan.as_object_mut().unwrap().remove(optional);
        }
        [
            ("plan", sample()),
            ("plan", plan),
            (
                "plan_round",
                json!({ "plan_id": "sample", "starts_on": "2026-12-28", "weekdays": "25" }),
            ),
            ("plan_round", json!({ "plan_id": "sample" })),
            (
                "logged_set",
                json!({ "round_id": ROUND, "week": 1, "day": 2, "item": 0, "exercise": "squat",
                        "reps": 8, "weight_kg": 60.0, "done_at": TIME }),
            ),
            (
                "logged_set",
                json!({ "round_id": ROUND, "week": 52, "day": 7, "item": 999,
                        "exercise": "plank", "seconds": 30, "done_at": TIME }),
            ),
            (
                "finished_workout",
                json!({ "round_id": ROUND, "week": 1, "day": 1 }),
            ),
            (
                "workout_change",
                json!({ "round_id": ROUND, "week": 1, "day": 1, "item": 1,
                        "exercise": "lunge", "skipped": false }),
            ),
            (
                "workout_change",
                json!({ "round_id": ROUND, "week": 1, "day": 1, "item": 1, "skipped": true }),
            ),
            (
                "exercise_settings",
                json!({ "exercise": "squat", "reps": 5, "weight_kg": 62.5, "rest_seconds": 0 }),
            ),
            ("exercise_settings", json!({ "exercise": "squat" })),
            (
                "goal",
                json!({ "kind": "cut", "target_kg": 75.0, "weekly_rate_kg": 0.5,
                        "started_at": TIME }),
            ),
            (
                "goal",
                json!({ "kind": "maintain", "target_kg": 75.5, "started_at": TIME }),
            ),
        ]
        .map(|(table, body)| (kind(table), body))
        .into()
    }

    fn point(kind: &Kind, body: Value) -> Value {
        let header = Header {
            uuid: kind.uuid(Some(ID.into()), &body),
            created_at: "2026-12-29T07:00:00.000Z".into(),
            changed_at: "2026-12-29T07:00:00.120Z".into(),
            deleted: false,
            device_id: ROUND.into(),
        };
        data_point([NAMESPACE, kind.schema, VERSION], header, body)
    }

    #[test]
    fn every_kind_validates_and_survives_the_database() {
        for (kind, body) in bodies() {
            let db = crate::db::open(":memory:".as_ref()).unwrap();
            let mut point = point(kind, body);
            for deleted in [false, true] {
                point["header"]["nextcloud_fitness"]["deleted"] = deleted.into();
                check_all_schemas(&point).unwrap();
                assert!(std::ptr::eq(Kind::of(&point).unwrap(), kind));

                let record = kind.read_point(&point).unwrap();
                assert!(kind.merge(&db, &record).unwrap());
                assert!(!kind.merge(&db, &record).unwrap(), "it is known now");
                let mut query = db
                    .prepare(&format!("SELECT * FROM {}", kind.table))
                    .unwrap();
                // A new column has to be added to KINDS too, or syncing would lose it.
                let columns = kind.key.len() + kind.fields.len() + 4;
                assert_eq!(query.column_count(), columns, "{}", kind.table);
                let mut rows = query.query([]).unwrap();
                let row = rows.next().unwrap().unwrap();
                assert_eq!(kind.to_data_point(kind.read_row(row).unwrap()), point);
                assert!(rows.next().unwrap().is_none());
            }
        }
    }

    #[test]
    fn a_wrong_value_is_refused() {
        for (table, field, wrong) in [
            ("plan", "id", json!("../sample")),
            ("plan", "schema", json!(2)),
            ("plan", "schedule", json!([])),
            ("plan", "unknown", json!(1)),
            ("plan_round", "plan_id", json!("")),
            ("plan_round", "plan_id", Value::Null),
            ("plan_round", "starts_on", json!("2026-12-29")),
            ("plan_round", "starts_on", json!("2026-13-01")),
            ("plan_round", "weekdays", json!("52")),
            ("logged_set", "round_id", json!("1")),
            ("logged_set", "week", json!(0)),
            ("logged_set", "week", json!(53)),
            ("logged_set", "day", json!(8)),
            ("logged_set", "item", json!(-1)),
            ("logged_set", "item", json!(1000)),
            ("logged_set", "exercise", json!("Squat")),
            ("logged_set", "reps", json!(1001)),
            ("logged_set", "reps", json!(8.5)),
            ("logged_set", "seconds", json!(5)),
            ("logged_set", "weight_kg", json!(1000.1)),
            ("logged_set", "weight_kg", json!("60")),
            ("logged_set", "done_at", json!("2026-12-29")),
            ("logged_set", "done_at", json!("9999-12-31T23:59:59-23:59")),
            ("finished_workout", "day", json!(0)),
            ("workout_change", "skipped", json!(1)),
            ("workout_change", "exercise", json!("a b")),
            ("exercise_settings", "exercise", json!("a/b")),
            ("exercise_settings", "reps", json!(101)),
            ("exercise_settings", "rest_seconds", json!(901)),
            ("goal", "kind", json!("bulk")),
            ("goal", "kind", json!("maintain")),
            ("goal", "target_kg", json!(19)),
            ("goal", "weekly_rate_kg", json!(2.1)),
            ("goal", "weekly_rate_kg", Value::Null),
            ("goal", "started_at", json!("1899-01-01T00:00:00Z")),
        ] {
            let (kind, mut body) = bodies()
                .into_iter()
                .find(|(kind, _)| kind.table == table)
                .unwrap();
            body[field] = wrong.clone();
            let point = point(kind, body);
            assert!(kind.read_point(&point).is_err(), "{table} {field} {wrong}");
        }
        for (kind, body) in bodies() {
            for path in ["uuid", "source_creation_date_time"] {
                let mut point = point(kind, body.clone());
                point["header"][path] = "nonsense".into();
                assert!(kind.read_point(&point).is_err(), "{path}");
            }
            let mut point = point(kind, body);
            point["header"]["schema_id"]["version"] = "1.1".into();
            assert!(Kind::of(&point).is_none());
        }
    }

    #[test]
    fn unknown_fields_are_dropped_and_numbers_are_written_one_way() {
        let settings = kind("exercise_settings");
        let body = json!({ "exercise": "squat", "weight_kg": 60, "reps": null, "mood": "good" });
        let mut point = point(settings, body);
        point["header"]["uuid"] = ID.into();
        let record = settings.read_point(&point).unwrap();
        assert_eq!(
            record.body.to_string(),
            r#"{"exercise":"squat","weight_kg":60.0}"#
        );
        assert_ne!(record.header.uuid, ID, "it follows from the exercise");
    }

    #[test]
    fn an_edited_library_plan_is_kept_in_any_order() {
        let plan = kind("plan");
        let version = |number: u32, changed: &str, deleted: bool| {
            let mut body = sample();
            body["version"] = number.into();
            let mut point = point(plan, body);
            let sync = &mut point["header"]["nextcloud_fitness"];
            sync["changed_date_time"] = format!("2026-12-29T07:00:0{changed}Z").into();
            sync["deleted"] = deleted.into();
            plan.read_point(&point).unwrap()
        };
        let rows = |versions: [&Record; 2]| {
            let db = crate::db::open(":memory:".as_ref()).unwrap();
            for version in versions {
                assert!(plan.merge(&db, version).unwrap());
                assert!(!plan.merge(&db, version).unwrap());
            }
            let mut query = db.prepare("SELECT body FROM plan ORDER BY id").unwrap();
            let rows = query.query_map([], |row| row.get(0)).unwrap();
            rows.collect::<rusqlite::Result<Vec<String>>>().unwrap()
        };
        let (edited, new) = (version(1, "1.000", false), version(2, "2.000", false));
        let kept = rows([&edited, &new]);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept, rows([&new, &edited]));
        let deleted = version(2, "2.000", true);
        assert_eq!(rows([&edited, &deleted]).len(), 1);
        let same = version(1, "2.000", false);
        assert_eq!(rows([&edited, &same]).len(), 1);
    }

    #[test]
    fn the_same_version_wins_in_any_order() {
        let settings = kind("exercise_settings");
        let version = |reps: u32, changed: u32, deleted: bool| {
            let mut point = point(settings, json!({ "exercise": "squat", "reps": reps }));
            let sync = &mut point["header"]["nextcloud_fitness"];
            sync["changed_date_time"] = format!("2026-12-29T07:00:00.{changed:03}Z").into();
            sync["deleted"] = deleted.into();
            settings.read_point(&point).unwrap()
        };
        let versions = [
            version(9, 1, true),
            version(5, 2, false),
            version(6, 2, false),
            version(4, 2, true),
        ];
        for first in 0..versions.len() {
            let db = crate::db::open(":memory:".as_ref()).unwrap();
            for version in versions.iter().cycle().skip(first).take(versions.len()) {
                settings.merge(&db, version).unwrap();
            }
            let left: (u32, bool) = db
                .query_row("SELECT reps, deleted FROM exercise_settings", [], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .unwrap();
            assert_eq!(left, (4, true));
        }
    }
}
