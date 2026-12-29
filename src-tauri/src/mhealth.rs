use std::cmp::Ordering;

use rusqlite::Row;
use serde_json::{Value, json, value::RawValue};
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::measurements::{Result, check_value, normalize_time};

const WEIGHT: [&str; 3] = ["omh", "body-weight", "3.0"];
const BODY_FAT: [&str; 3] = ["omh", "body-fat-percentage", "2.0"];
const CIRCUMFERENCE: [&str; 3] = ["nextcloud-fitness", "body-circumference", "1.0"];
pub const FOLDERS: [&str; 3] = [WEIGHT[1], BODY_FAT[1], CIRCUMFERENCE[1]];
const SITES: [&str; 6] = ["waist", "hips", "chest", "upper_arm", "thigh", "neck"];

/// One row of the measurement table
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub metric: String,
    pub value: f64,
    pub measured_at: String,
    pub created_at: String,
    pub changed_at: String,
    pub deleted: bool,
    pub device_id: String,
}

impl Entry {
    pub fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            metric: row.get("metric")?,
            value: row.get("value")?,
            measured_at: row.get("measured_at")?,
            created_at: row.get("created_at")?,
            changed_at: row.get("changed_at")?,
            deleted: row.get("deleted")?,
            device_id: row.get("device_id")?,
        })
    }
}

/// Orders two versions of the same entry, the greater one wins
pub fn compare_versions(a: &Entry, b: &Entry) -> Ordering {
    // Comparing text works because every changed_at is UTC with exactly three decimals.
    a.changed_at
        .cmp(&b.changed_at)
        .then(a.deleted.cmp(&b.deleted))
        .then_with(|| a.device_id.cmp(&b.device_id))
        .then(a.value.total_cmp(&b.value))
        .then_with(|| a.measured_at.cmp(&b.measured_at))
        .then_with(|| a.metric.cmp(&b.metric))
        .then_with(|| a.created_at.cmp(&b.created_at))
}

pub fn to_data_point(entry: &Entry) -> Result<Value> {
    check_value(&entry.metric, entry.value)?;
    let ([namespace, name, version], field, unit) = match entry.metric.as_str() {
        "weight" => (WEIGHT, "body_weight", "kg"),
        "body_fat" => (BODY_FAT, "body_fat_percentage", "%"),
        site if SITES.contains(&site) => (CIRCUMFERENCE, "body_circumference", "cm"),
        metric => return Err(format!("no schema for {metric}").into()),
    };
    let mut body = json!({
        field: { "value": entry.value, "unit": unit },
        "effective_time_frame": { "date_time": entry.measured_at },
    });
    if name == CIRCUMFERENCE[1] {
        body["body_site"] = entry.metric.replace('_', " ").into();
    }
    Ok(data_point(
        [namespace, name, version],
        Header {
            uuid: entry.id.clone(),
            created_at: entry.created_at.clone(),
            changed_at: entry.changed_at.clone(),
            deleted: entry.deleted,
            device_id: entry.device_id.clone(),
        },
        body,
    ))
}

/// Which version of a data point this is
#[derive(Clone)]
pub struct Header {
    pub uuid: String,
    pub created_at: String,
    pub changed_at: String,
    pub deleted: bool,
    pub device_id: String,
}

pub fn data_point([namespace, name, version]: [&str; 3], header: Header, body: Value) -> Value {
    json!({
        "header": {
            "uuid": header.uuid,
            "schema_id": { "namespace": namespace, "name": name, "version": version },
            "source_creation_date_time": header.created_at,
            "modality": "self-reported",
            "nextcloud_fitness": {
                "changed_date_time": header.changed_at,
                "deleted": header.deleted,
                "device_id": header.device_id,
            },
        },
        "body": body,
    })
}

/// Reads a JSON array of data points. A bad data point gives an error in its own place.
pub fn read_file(file: &[u8]) -> Result<impl Iterator<Item = Result<Value>>> {
    // Parsed one by one, because a number like 1e999 would otherwise fail the whole file.
    let points: Vec<&RawValue> = serde_json::from_slice(file)?;
    Ok(points
        .into_iter()
        .map(|point| Ok(serde_json::from_str(point.get())?)))
}

pub fn schema_id(point: &Value) -> Result<[&str; 3]> {
    Ok([
        text(point, "/header/schema_id/namespace")?,
        text(point, "/header/schema_id/name")?,
        text(point, "/header/schema_id/version")?,
    ])
}

/// All times are in the format SQLite writes
pub fn header(point: &Value) -> Result<Header> {
    let created = date(point, "/header/source_creation_date_time")?;
    let (changed, deleted, device_id) = match point.pointer("/header/nextcloud_fitness") {
        None => (created, false, Uuid::nil().to_string()),
        Some(sync) => (
            date(sync, "/changed_date_time")?,
            sync["deleted"]
                .as_bool()
                .ok_or("deleted is missing or not a boolean")?,
            uuid(sync, "/device_id")?,
        ),
    };
    Ok(Header {
        uuid: uuid(point, "/header/uuid")?,
        created_at: utc_millis(created),
        changed_at: utc_millis(changed),
        deleted,
        device_id,
    })
}

pub fn from_data_point(point: &Value) -> Result<Entry> {
    let header = header(point)?;
    let (metric, value) = match schema_id(point)? {
        WEIGHT => (
            "weight",
            unit_value(point, "body_weight", "kg", kilograms_per)?,
        ),
        BODY_FAT => (
            "body_fat",
            unit_value(point, "body_fat_percentage", "%", |_| None)?,
        ),
        CIRCUMFERENCE => {
            let site = text(point, "/body/body_site")?;
            (
                SITES
                    .into_iter()
                    .find(|metric| metric.replace('_', " ") == site)
                    .ok_or("/body/body_site is not known")?,
                unit_value(point, "body_circumference", "cm", centimeters_per)?,
            )
        }
        _ => return Err("/header/schema_id is not supported".into()),
    };
    check_value(metric, value)?;

    // An average or a minimum over a week is not a measurement of its own.
    for path in [
        "/body/descriptive_statistic",
        "/body/effective_time_frame/time_interval",
    ] {
        if point.pointer(path).is_some() {
            return Err(format!("{path} is not supported").into());
        }
    }
    let measured_at = "/body/effective_time_frame/date_time";
    date(point, measured_at)?;

    Ok(Entry {
        id: header.uuid,
        metric: metric.into(),
        value,
        measured_at: normalize_time(text(point, measured_at)?)?,
        created_at: text(point, "/header/source_creation_date_time")?.into(),
        changed_at: header.changed_at,
        deleted: header.deleted,
        device_id: header.device_id,
    })
}

fn text<'a>(json: &'a Value, path: &str) -> Result<&'a str> {
    json.pointer(path)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{path} is missing or not a text").into())
}

pub fn uuid(json: &Value, path: &str) -> Result<String> {
    let id = Uuid::parse_str(text(json, path)?).map_err(|e| format!("{path}: {e}"))?;
    Ok(id.to_string())
}

pub fn date(json: &Value, path: &str) -> Result<OffsetDateTime> {
    let date =
        OffsetDateTime::parse(text(json, path)?, &Rfc3339).map_err(|e| format!("{path}: {e}"))?;
    // Converting a date near the year 9999 to UTC panics.
    if !(1900..2200).contains(&date.year()) {
        return Err(format!("{path} must be between 1900 and 2199").into());
    }
    Ok(date)
}

/// The format SQLite writes in created_at and changed_at
fn utc_millis(date: OffsetDateTime) -> String {
    let date = date.to_offset(UtcOffset::UTC);
    format!(
        "{}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        date.year(),
        u8::from(date.month()),
        date.day(),
        date.hour(),
        date.minute(),
        date.second(),
        date.millisecond()
    )
}

fn unit_value(
    point: &Value,
    field: &str,
    own_unit: &str,
    factor: fn(&str) -> Option<f64>,
) -> Result<f64> {
    let path = format!("/body/{field}/value");
    let value = point
        .pointer(&path)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("{path} is missing or not a number"))?;
    let path = format!("/body/{field}/unit");
    let unit = text(point, &path)?;
    if unit == own_unit {
        return Ok(value);
    }
    let factor = factor(unit).ok_or_else(|| format!("{path} is not supported"))?;
    Ok((value * factor * 100.0).round() / 100.0)
}

fn kilograms_per(unit: &str) -> Option<f64> {
    Some(match unit {
        "fg" => 1e-18,
        "pg" => 1e-15,
        "ng" => 1e-12,
        "ug" => 1e-9,
        "mg" => 1e-6,
        "g" => 1e-3,
        "Metric Ton" => 1e3,
        "gr" => 0.000_064_798_91,
        "oz" => 0.028_349_523_125,
        "lb" => 0.453_592_37,
        "Ton" => 907.184_74,
        _ => return None,
    })
}

fn centimeters_per(unit: &str) -> Option<f64> {
    Some(match unit {
        "fm" => 1e-13,
        "pm" => 1e-10,
        "nm" => 1e-7,
        "um" => 1e-4,
        "mm" => 0.1,
        "m" => 100.0,
        "km" => 1e5,
        "in" => 2.54,
        "ft" => 30.48,
        "yd" => 91.44,
        "mi" => 160_934.4,
        _ => return None,
    })
}

#[cfg(test)]
pub mod tests {
    use std::{fs, path::Path};

    use boon::{Compiler, Schemas};

    use super::*;

    const IEEE: &str = "https://w3id.org/ieee/ieee-1752-schema";
    const OMH: &str = "https://w3id.org/openmhealth/schemas/omh";
    const OWN: &str =
        "https://raw.githubusercontent.com/arsalan-anwari/nextcloud-fitness/main/docs/schemas";

    const PLAN: &str =
        "https://huggingface.co/datasets/arsalan-anwari/fitness-plans/resolve/main/schema";

    fn check_schema(url: &str, json: &Value) -> Result<(), String> {
        let mut compiler = Compiler::new();
        compiler.enable_format_assertions();
        for (base, dir) in [
            (IEEE, "tests/fixtures/schemas/ieee"),
            (OMH, "tests/fixtures/schemas/omh"),
            (OWN, "../docs/schemas"),
            (PLAN, "tests/fixtures/schemas/plan"),
        ] {
            for file in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(dir)).unwrap() {
                let file = file.unwrap();
                let schema = serde_json::from_slice(&fs::read(file.path()).unwrap()).unwrap();
                let url = format!("{base}/{}", file.file_name().to_str().unwrap());
                compiler.add_resource(&url, schema).unwrap();
            }
        }
        let mut schemas = Schemas::new();
        let index = compiler.compile(url, &mut schemas).unwrap();
        schemas.validate(json, index).map_err(|e| e.to_string())
    }

    pub fn check_all_schemas(point: &Value) -> Result<(), String> {
        let [namespace, name, version] = ["namespace", "name", "version"]
            .map(|key| point["header"]["schema_id"][key].as_str().unwrap());
        let base = if namespace == "omh" { OMH } else { OWN };
        check_schema(&format!("{IEEE}/data-point-1.0.json"), point)?;
        check_schema(&format!("{base}/{name}-{version}.json"), &point["body"])?;
        check_schema(
            &format!("{OWN}/sync-1.0.json"),
            &point["header"]["nextcloud_fitness"],
        )
    }

    fn entry(metric: &str, value: f64) -> Entry {
        Entry {
            id: "0b6b6a3e-3c39-4f0e-9d0e-4b7c5f1f2a10".into(),
            metric: metric.into(),
            value,
            measured_at: "2026-12-29T08:00:00+05:30".into(),
            created_at: "2026-12-29T02:30:05.120Z".into(),
            changed_at: "2026-12-29T02:30:05.120Z".into(),
            deleted: false,
            device_id: "7d4a9f52-58f5-4b57-8a43-0a5c3f1c9b11".into(),
        }
    }

    fn with(metric: &str, path: &str, value: Value) -> Value {
        let mut point = to_data_point(&entry(metric, 80.0)).unwrap();
        let (parent, key) = path.rsplit_once('/').unwrap();
        point.pointer_mut(parent).unwrap()[key] = value;
        point
    }

    #[test]
    fn every_metric_validates_and_survives_a_round_trip() {
        let edited = |mut e: Entry| {
            e.changed_at = "2026-12-30T10:00:00.007Z".into();
            e.device_id = "f3b0b7de-0f0c-4a27-9f39-6a2f3f0f7c22".into();
            e
        };
        let deleted = |e: Entry| Entry {
            deleted: true,
            ..edited(e)
        };
        for metric in ["weight", "body_fat"].into_iter().chain(SITES) {
            let new = entry(metric, 72.300_000_000_000_01);
            let entries = [new.clone(), edited(new.clone()), deleted(new)];
            let points: Vec<_> = entries.iter().map(|e| to_data_point(e).unwrap()).collect();
            for point in &points {
                check_all_schemas(point).unwrap();
            }
            let file = serde_json::to_vec(&points).unwrap();
            let read = read_file(&file).unwrap();
            let read: Vec<_> = read
                .map(|point| from_data_point(&point.unwrap()).unwrap())
                .collect();
            assert_eq!(read, entries);
        }
    }

    #[test]
    fn database_rows_survive_a_round_trip() {
        let db = crate::db::open(":memory:".as_ref()).unwrap();
        db.execute_batch(
            "INSERT INTO measurement (id, metric, value, measured_at, device_id)
             SELECT '0b6b6a3e-3c39-4f0e-9d0e-4b7c5f1f2a10', 'upper_arm', 34.5,
                    '2026-12-29T08:00:00-03:00', id FROM device",
        )
        .unwrap();
        let mut query = db.prepare("SELECT * FROM measurement").unwrap();
        // A new column has to be added to Entry too, or syncing would lose it.
        assert_eq!(query.column_count(), 8);
        let stored = query.query_row([], Entry::from_row).unwrap();
        let point = to_data_point(&stored).unwrap();
        check_all_schemas(&point).unwrap();
        assert_eq!(from_data_point(&point).unwrap(), stored);
    }

    #[test]
    fn the_documented_example_is_valid() {
        let doc = include_str!("../../docs/sync-format.md");
        let example = doc.split("```").nth(1).unwrap().trim_start_matches("json");
        let points: Vec<Value> = serde_json::from_str(example).unwrap();
        check_all_schemas(&points[0]).unwrap();
        let entry = from_data_point(&points[0]).unwrap();
        assert_eq!(to_data_point(&entry).unwrap(), points[0]);
    }

    #[test]
    fn the_validator_rejects_bad_data_points() {
        for (metric, path, value) in [
            ("weight", "/header/uuid", json!("1")),
            ("weight", "/header/modality", json!("guessed")),
            ("weight", "/body/body_weight/unit", json!("stone")),
            ("body_fat", "/body/body_fat_percentage/unit", json!("kg")),
            ("waist", "/body/body_site", json!("nose")),
            (
                "waist",
                "/body/effective_time_frame/date_time",
                json!("today"),
            ),
            ("waist", "/header/nextcloud_fitness/deleted", json!("no")),
        ] {
            assert!(
                check_all_schemas(&with(metric, path, value)).is_err(),
                "{path}"
            );
        }
    }

    #[test]
    fn rejects_unusable_entries_when_writing() {
        assert!(to_data_point(&entry("weight", f64::NAN)).is_err());
        assert!(to_data_point(&entry("height", 180.0)).is_err());
    }

    #[test]
    fn reads_data_points_of_other_apps() {
        let mut point = with("weight", "/header/nextcloud_fitness", Value::Null);
        let header = point["header"].as_object_mut().unwrap();
        header.remove("nextcloud_fitness");
        header.remove("modality");
        header.insert("uuid".into(), json!("0B6B6A3E-3C39-4F0E-9D0E-4B7C5F1F2A10"));
        header.insert("acquisition_rate".into(), json!("whatever"));
        header.insert(
            "source_creation_date_time".into(),
            json!("2026-12-29T09:00:00.1239+01:00"),
        );
        point["body"]["note"] = json!({ "text": "after breakfast" });
        assert_eq!(
            from_data_point(&point).unwrap(),
            Entry {
                created_at: "2026-12-29T09:00:00.1239+01:00".into(),
                changed_at: "2026-12-29T08:00:00.123Z".into(),
                device_id: Uuid::nil().to_string(),
                ..entry("weight", 80.0)
            }
        );
    }

    #[test]
    fn converts_every_official_unit() {
        let official = |file: &str| -> Vec<String> {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/schemas");
            let schema: Value =
                serde_json::from_slice(&fs::read(path.join(file)).unwrap()).unwrap();
            let units = schema.pointer("/allOf/1/properties/unit/enum").unwrap();
            serde_json::from_value(units.clone()).unwrap()
        };
        for unit in official("omh/mass-unit-value-1.x.json") {
            assert!(unit == "kg" || kilograms_per(&unit).is_some(), "{unit}");
        }
        for unit in official("ieee/length-unit-value-1.0.json") {
            assert!(unit == "cm" || centimeters_per(&unit).is_some(), "{unit}");
        }

        for (metric, field, value, unit, expected) in [
            ("weight", "body_weight", 180.5, "lb", 81.87),
            ("weight", "body_weight", 82_400.0, "g", 82.4),
            ("weight", "body_weight", 2888.0, "oz", 81.87),
            ("weight", "body_weight", 1_263_500.0, "gr", 81.87),
            ("weight", "body_weight", 0.09, "Ton", 81.65),
            ("weight", "body_weight", 82.123_456, "kg", 82.123_456),
            ("waist", "body_circumference", 33.5, "in", 85.09),
            ("waist", "body_circumference", 851.0, "mm", 85.1),
            ("waist", "body_circumference", 3.0, "ft", 91.44),
        ] {
            let point = with(
                metric,
                &format!("/body/{field}"),
                json!({ "value": value, "unit": unit }),
            );
            assert_eq!(from_data_point(&point).unwrap().value, expected, "{unit}");
        }
    }

    #[test]
    fn rejects_bad_data_points() {
        let time = "/body/effective_time_frame/date_time";
        for (metric, path, value) in [
            ("weight", "/header", json!([])),
            ("weight", "/header/uuid", json!("1")),
            ("weight", "/header/schema_id", json!("omh:body-weight:3.0")),
            ("weight", "/header/schema_id/version", json!("4.0")),
            ("weight", "/header/source_creation_date_time", Value::Null),
            ("weight", "/header/nextcloud_fitness", Value::Null),
            ("weight", "/header/nextcloud_fitness/deleted", json!(1)),
            ("weight", "/header/nextcloud_fitness/device_id", json!("me")),
            (
                "weight",
                "/header/nextcloud_fitness/changed_date_time",
                json!("9999-12-31T23:59:59-01:00"),
            ),
            ("weight", "/body", Value::Null),
            ("weight", "/body/body_weight", json!(80)),
            ("weight", "/body/body_weight/value", Value::Null),
            ("weight", "/body/body_weight/value", json!("80")),
            ("weight", "/body/body_weight/value", json!(-80)),
            ("weight", "/body/body_weight/value", json!(1e300)),
            ("weight", "/body/body_weight/unit", Value::Null),
            ("weight", "/body/body_weight/unit", json!("stone")),
            ("weight", "/body/body_weight/unit", json!("cm")),
            ("weight", "/body/descriptive_statistic", json!("average")),
            ("weight", "/body/effective_time_frame", Value::Null),
            (
                "weight",
                "/body/effective_time_frame/time_interval",
                json!({}),
            ),
            ("weight", time, json!("yesterday")),
            ("weight", time, json!("2026-02-30T08:00:00Z")),
            ("weight", time, json!("2026-12-29T08:00:00")),
            ("weight", time, json!("0001-01-01T00:00:00+01:00")),
            ("body_fat", "/body/body_fat_percentage/unit", json!("1")),
            ("body_fat", "/body/body_fat_percentage/value", json!(100.1)),
            ("waist", "/body/body_site", json!("nose")),
            ("waist", "/body/body_site", Value::Null),
            ("waist", "/body/body_circumference/unit", json!("kg")),
        ] {
            let point = with(metric, path, value);
            assert!(from_data_point(&point).is_err(), "{path} {point}");
        }
        assert!(from_data_point(&Value::Null).is_err());
    }

    #[test]
    fn a_bad_data_point_does_not_hide_the_others() {
        let good = to_data_point(&entry("weight", 80.0)).unwrap().to_string();
        let infinite = good.replace("80.0", "1e999");
        let deep = "[".repeat(1000) + &"]".repeat(1000);
        assert_ne!(good, infinite);
        let file = format!("[{infinite},{deep},7,{good}]");
        let read = read_file(file.as_bytes()).unwrap();
        let ok: Vec<_> = read
            .map(|point| point.is_ok_and(|point| from_data_point(&point).is_ok()))
            .collect();
        assert_eq!(ok, [false, false, false, true]);
        assert!(read_file(b"{}").is_err());
        assert!(read_file(b"[").is_err());
        assert!(read_file(&[b'[', b'"', 0xff, b'"', b']']).is_err());
    }

    #[test]
    fn the_same_version_wins_in_any_order() {
        let base = entry("weight", 80.0);
        // From losing to winning
        let versions = [
            base.clone(),
            Entry {
                value: 81.0,
                ..base.clone()
            },
            Entry {
                device_id: "f3b0b7de-0f0c-4a27-9f39-6a2f3f0f7c22".into(),
                ..base.clone()
            },
            Entry {
                deleted: true,
                ..base.clone()
            },
            Entry {
                changed_at: "2026-12-29T02:30:05.121Z".into(),
                ..base.clone()
            },
        ];
        for (i, a) in versions.iter().enumerate() {
            for (j, b) in versions.iter().enumerate() {
                assert_eq!(compare_versions(a, b), i.cmp(&j), "{i} {j}");
            }
        }
        for field in ["metric", "measured_at", "created_at"] {
            let mut other = base.clone();
            match field {
                "metric" => other.metric = "waist".into(),
                "measured_at" => other.measured_at = "2026-12-29T02:30:00Z".into(),
                _ => other.created_at = "2026-12-29T02:30:05.12Z".into(),
            }
            assert_ne!(compare_versions(&base, &other), Ordering::Equal, "{field}");
        }
    }
}
