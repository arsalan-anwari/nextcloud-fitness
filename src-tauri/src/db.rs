use std::{
    error::Error,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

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
    CREATE TABLE goal (
        id TEXT PRIMARY KEY,
        kind TEXT NOT NULL,
        target_kg REAL NOT NULL,
        weekly_rate_kg REAL,
        started_at TEXT NOT NULL,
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
    "
    CREATE TABLE sync_state (account TEXT NOT NULL, last_success TEXT) STRICT;
    CREATE TABLE sync_remote (
        path TEXT PRIMARY KEY,
        etag TEXT NOT NULL,
        size INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE sync_upload (
        id TEXT PRIMARY KEY,
        changed_at TEXT NOT NULL,
        path TEXT NOT NULL
    ) STRICT;
",
    "
    DELETE FROM sync_remote;
    ALTER TABLE sync_remote ADD COLUMN broken INTEGER NOT NULL DEFAULT 0 CHECK (broken IN (0, 1));
    CREATE INDEX logged_set_workout ON logged_set (round_id, week, day);
",
    "
    -- The Monday of the first week, and the chosen training days like '1245'
    ALTER TABLE plan_round ADD COLUMN starts_on TEXT;
    ALTER TABLE plan_round ADD COLUMN weekdays TEXT;
",
];

/// Also after a panic elsewhere, which has already rolled back its transaction
pub fn lock(db: &Mutex<Connection>) -> MutexGuard<'_, Connection> {
    db.lock().unwrap_or_else(PoisonError::into_inner)
}

/// SQL for the time of a change. Always later than the version it replaces, so a slow clock
/// can't make a change lose in a sync.
pub fn next_change(replaced: &str) -> String {
    format!(
        "max(strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
         coalesce(strftime('%Y-%m-%dT%H:%M:%fZ', {replaced}, '+0.001 seconds'), ''))"
    )
}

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
    fn an_existing_database_gets_the_goal_table_and_keeps_its_data() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &MIGRATIONS[..2]).unwrap();
        db.execute_batch(
            "INSERT INTO measurement (id, metric, value, measured_at, device_id)
             VALUES ('m', 'weight', 82.4, '2026-12-29T08:00:00Z', 'a');
             INSERT INTO plan (id, body, device_id) VALUES ('p', '{}', 'a');",
        )
        .unwrap();
        assert!(!db.table_exists(None, "goal").unwrap());

        migrate(&mut db, MIGRATIONS).unwrap();
        assert_eq!(version(&db), MIGRATIONS.len() as u32);
        assert!(db.table_exists(None, "goal").unwrap());
        let kept: (f64, u32) = db
            .query_row(
                "SELECT value, (SELECT count(*) FROM plan) FROM measurement",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(kept, (82.4, 1));
    }

    #[test]
    fn an_existing_database_gets_the_sync_tables_and_keeps_its_data() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &MIGRATIONS[..4]).unwrap();
        db.execute_batch(
            "INSERT INTO device (id) VALUES ('a');
             INSERT INTO measurement (id, metric, value, measured_at, device_id)
             VALUES ('m', 'weight', 82.4, '2026-12-29T08:00:00Z', 'a');
             INSERT INTO goal (id, kind, target_kg, started_at, device_id)
             VALUES ('g', 'cut', 75, '2026-12-29', 'a');",
        )
        .unwrap();

        migrate(&mut db, MIGRATIONS).unwrap();
        assert_eq!(version(&db), MIGRATIONS.len() as u32);
        for table in ["sync_state", "sync_remote", "sync_upload"] {
            let rows: u32 = db
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(rows, 0, "{table}");
        }
        let kept: (f64, String, u32) = db
            .query_row(
                "SELECT value, (SELECT id FROM device), (SELECT count(*) FROM goal)
                 FROM measurement",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(kept, (82.4, "a".into(), 1));
    }

    #[test]
    fn everything_is_read_again_after_the_workout_folders_are_added() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &MIGRATIONS[..5]).unwrap();
        db.execute_batch(
            "INSERT INTO sync_state (account) VALUES ('me');
             INSERT INTO sync_remote (path, etag, size) VALUES ('a', '\"1\"', 0);
             INSERT INTO sync_upload (id, changed_at, path) VALUES ('m', '2026', 'a/b.json');
             INSERT INTO logged_set (id, round_id, week, day, exercise, reps, done_at, device_id)
             VALUES ('s', 'r', 1, 1, 'squat', 8, '2026-12-29T08:00:00Z', 'a');",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        assert_eq!(version(&db), MIGRATIONS.len() as u32);
        let left: (u32, u32, u32) = db
            .query_row(
                "SELECT (SELECT count(*) FROM sync_remote), (SELECT count(*) FROM sync_upload),
                 (SELECT count(*) FROM logged_set)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(left, (0, 1, 1));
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
