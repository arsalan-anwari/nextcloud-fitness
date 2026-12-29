use std::{error::Error, path::Path};

use rusqlite::Connection;
use uuid::Uuid;

// Applied in order and tracked in user_version, so append new ones and never edit a released one.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE device (id TEXT NOT NULL) STRICT;
    CREATE TABLE measurement (
        id TEXT PRIMARY KEY,
        metric TEXT NOT NULL,
        value REAL NOT NULL,
        measured_at TEXT NOT NULL,
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
        device_id TEXT NOT NULL
    ) STRICT;
",
    "
    CREATE TABLE plan (
        id TEXT PRIMARY KEY,
        body TEXT NOT NULL,
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
        device_id TEXT NOT NULL
    ) STRICT;
    CREATE TABLE plan_round (
        id TEXT PRIMARY KEY,
        plan_id TEXT NOT NULL,
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
        device_id TEXT NOT NULL
    ) STRICT;
    CREATE TABLE exercise_settings (
        exercise TEXT PRIMARY KEY,
        reps INTEGER,
        weight_kg REAL,
        rest_seconds INTEGER,
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
        device_id TEXT NOT NULL
    ) STRICT;
    CREATE TABLE logged_set (
        id TEXT PRIMARY KEY,
        round_id TEXT NOT NULL,
        week INTEGER NOT NULL,
        day INTEGER NOT NULL,
        exercise TEXT NOT NULL,
        reps INTEGER,
        seconds INTEGER,
        weight_kg REAL,
        done_at TEXT NOT NULL,
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
        device_id TEXT NOT NULL
    ) STRICT;
    CREATE TABLE finished_workout (
        id TEXT PRIMARY KEY,
        round_id TEXT NOT NULL,
        week INTEGER NOT NULL,
        day INTEGER NOT NULL,
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
        device_id TEXT NOT NULL
    ) STRICT;
",
    "
    ALTER TABLE logged_set ADD COLUMN item INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE workout_change (
        round_id TEXT NOT NULL,
        week INTEGER NOT NULL,
        day INTEGER NOT NULL,
        item INTEGER NOT NULL,
        exercise TEXT,
        skipped INTEGER NOT NULL CHECK (skipped IN (0, 1)),
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        changed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
        device_id TEXT NOT NULL,
        PRIMARY KEY (round_id, week, day, item)
    ) STRICT;
",
];

pub fn open(path: &Path) -> Result<Connection, Box<dyn Error>> {
    let mut db = Connection::open(path)?;
    migrate(&mut db, MIGRATIONS)?;
    db.execute(
        "INSERT INTO device (id) SELECT ?1 WHERE NOT EXISTS (SELECT 1 FROM device)",
        [Uuid::new_v4().to_string()],
    )?;
    Ok(db)
}

fn migrate(db: &mut Connection, migrations: &[&str]) -> rusqlite::Result<()> {
    let version: u32 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    for (next, sql) in (1u32..).zip(migrations).skip(version as usize) {
        let tx = db.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", next)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(db: &Connection) -> u32 {
        db.pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn migrations_keep_data_and_roll_back_on_failure() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &MIGRATIONS[..1]).unwrap();
        assert_eq!(version(&db), 1);
        db.execute("INSERT INTO device (id) VALUES ('a')", [])
            .unwrap();

        let second = "ALTER TABLE device ADD COLUMN name TEXT NOT NULL DEFAULT 'phone';";
        let steps = [MIGRATIONS[0], second];
        migrate(&mut db, &steps).unwrap();
        migrate(&mut db, &steps).unwrap();
        assert_eq!(version(&db), 2);

        let broken = "CREATE TABLE extra (id TEXT); nonsense;";
        assert!(migrate(&mut db, &[MIGRATIONS[0], second, broken]).is_err());
        assert_eq!(version(&db), 2);
        assert!(!db.table_exists(None, "extra").unwrap());

        let row: (String, String) = db
            .query_row("SELECT id, name FROM device", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        assert_eq!(row, ("a".into(), "phone".into()));
    }

    #[test]
    fn device_id_survives_reopening() {
        let path = std::env::temp_dir().join(format!("{}.db", Uuid::new_v4()));
        let device = || -> String {
            open(&path)
                .unwrap()
                .query_row("SELECT id FROM device", [], |row| row.get(0))
                .unwrap()
        };
        let first = device();
        let second = device();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(first, second);
    }
}
