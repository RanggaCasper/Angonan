//! SQLite behind the `Database` port. Knows nothing about what modules store.

use angonan_core::ports::{Database, Migration, SqlValue};
use angonan_core::{AppError, AppResult};
use rusqlite::types::{ToSqlOutput, Value, ValueRef};
use rusqlite::{Connection, ToSql, params_from_iter};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

pub struct SqliteDatabase {
    conn: Mutex<Connection>,
}

struct Param<'a>(&'a SqlValue);

impl ToSql for Param<'_> {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(match self.0 {
            SqlValue::Null => ToSqlOutput::Owned(Value::Null),
            SqlValue::Int(i) => ToSqlOutput::Owned(Value::Integer(*i)),
            SqlValue::Real(r) => ToSqlOutput::Owned(Value::Real(*r)),
            SqlValue::Text(s) => ToSqlOutput::Borrowed(ValueRef::Text(s.as_bytes())),
        })
    }
}

fn err(e: rusqlite::Error) -> AppError {
    AppError::Storage { detail: e.to_string() }
}

impl SqliteDatabase {
    pub fn open(path: &Path) -> AppResult<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| AppError::Storage { detail: e.to_string() })?;
        }
        Self::init(Connection::open(path).map_err(err)?)
    }

    pub fn in_memory() -> AppResult<Self> {
        Self::init(Connection::open_in_memory().map_err(err)?)
    }

    fn init(conn: Connection) -> AppResult<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 3000;
             CREATE TABLE IF NOT EXISTS schema_migrations (
                namespace TEXT NOT NULL,
                version INTEGER NOT NULL,
                PRIMARY KEY (namespace, version)
             );",
        )
        .map_err(err)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().expect("database poisoned")
    }
}

impl Database for SqliteDatabase {
    fn migrate(&self, namespace: &str, migrations: &[Migration]) -> AppResult<()> {
        let mut conn = self.lock();
        let tx = conn.transaction().map_err(err)?;
        for m in migrations {
            let done: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE namespace = ?1 AND version = ?2)",
                    (namespace, m.version),
                    |r| r.get(0),
                )
                .map_err(err)?;
            if !done {
                tx.execute_batch(m.sql).map_err(err)?;
                tx.execute(
                    "INSERT INTO schema_migrations (namespace, version) VALUES (?1, ?2)",
                    (namespace, m.version),
                )
                .map_err(err)?;
            }
        }
        tx.commit().map_err(err)
    }

    fn execute(&self, sql: &str, params: &[SqlValue]) -> AppResult<usize> {
        self.lock().execute(sql, params_from_iter(params.iter().map(Param))).map_err(err)
    }

    fn query(&self, sql: &str, params: &[SqlValue]) -> AppResult<Vec<Vec<SqlValue>>> {
        let conn = self.lock();
        let mut stmt = conn.prepare_cached(sql).map_err(err)?;
        let columns = stmt.column_count();
        let rows = stmt
            .query_map(params_from_iter(params.iter().map(Param)), |row| {
                (0..columns)
                    .map(|i| {
                        Ok(match row.get_ref(i)? {
                            ValueRef::Null | ValueRef::Blob(_) => SqlValue::Null,
                            ValueRef::Integer(v) => SqlValue::Int(v),
                            ValueRef::Real(v) => SqlValue::Real(v),
                            ValueRef::Text(t) => {
                                SqlValue::Text(String::from_utf8_lossy(t).into_owned())
                            }
                        })
                    })
                    .collect()
            })
            .map_err(err)?;
        rows.collect::<Result<_, _>>().map_err(err)
    }

    fn transaction(&self, statements: &[(&str, Vec<SqlValue>)]) -> AppResult<()> {
        let mut conn = self.lock();
        let tx = conn.transaction().map_err(err)?;
        for (sql, params) in statements {
            tx.execute(sql, params_from_iter(params.iter().map(Param))).map_err(err)?;
        }
        tx.commit().map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V1: Migration = Migration { version: 1, sql: "CREATE TABLE t_a (id INTEGER PRIMARY KEY, name TEXT UNIQUE)" };
    const V2: Migration = Migration { version: 2, sql: "ALTER TABLE t_a ADD COLUMN note TEXT" };

    #[test]
    fn migrations_run_once_and_in_steps() {
        let db = SqliteDatabase::in_memory().unwrap();
        db.migrate("t", &[V1]).unwrap();
        db.migrate("t", &[V1, V2]).unwrap();
        db.migrate("t", &[V1, V2]).unwrap();
        db.execute("INSERT INTO t_a (name, note) VALUES (?1, ?2)", &["x".into(), SqlValue::Null]).unwrap();
        assert_eq!(
            db.query("SELECT name, note FROM t_a", &[]).unwrap(),
            vec![vec![SqlValue::Text("x".into()), SqlValue::Null]]
        );
    }

    #[test]
    fn failed_migration_leaves_nothing_behind() {
        let db = SqliteDatabase::in_memory().unwrap();
        let bad = Migration { version: 2, sql: "CREATE TABLE t_b (id); BROKEN" };
        assert!(db.migrate("t", &[V1, bad]).is_err());
        assert!(db.query("SELECT * FROM t_a", &[]).is_err());
    }

    #[test]
    fn transaction_is_all_or_nothing() {
        let db = SqliteDatabase::in_memory().unwrap();
        db.migrate("t", &[V1]).unwrap();
        let insert = "INSERT INTO t_a (name) VALUES (?1)";
        assert!(db.transaction(&[(insert, vec!["x".into()]), (insert, vec!["x".into()])]).is_err());
        assert!(db.query("SELECT * FROM t_a", &[]).unwrap().is_empty());
    }

    #[test]
    fn data_survives_reopen_in_a_path_with_spaces_and_dots() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("M. Pengguna Spasi").join("angonan.db");
        {
            let db = SqliteDatabase::open(&path).unwrap();
            db.migrate("t", &[V1]).unwrap();
            db.execute("INSERT INTO t_a (name) VALUES ('halo 🙂')", &[]).unwrap();
        }
        let db = SqliteDatabase::open(&path).unwrap();
        db.migrate("t", &[V1]).unwrap();
        assert_eq!(db.query("SELECT name FROM t_a", &[]).unwrap()[0][0].as_text(), Some("halo 🙂"));
    }
}
