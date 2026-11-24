use crate::model::*;
use angonan_core::ports::{Database, Migration, SqlValue};
use angonan_core::{AppError, AppResult};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::sync::Arc;

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: "
        CREATE TABLE automation_macro (
            id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, steps TEXT NOT NULL
        );
        CREATE TABLE automation_script (
            id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, code TEXT NOT NULL
        );
        CREATE TABLE automation_schedule (
            id INTEGER PRIMARY KEY AUTOINCREMENT, spec TEXT NOT NULL, last_at REAL, last_result TEXT
        );",
}];

pub struct Store(Arc<dyn Database>);

fn json<T: Serialize>(v: &T) -> AppResult<SqlValue> {
    serde_json::to_string(v).map(SqlValue::Text).map_err(AppError::internal)
}

fn parse<T: DeserializeOwned>(v: &SqlValue) -> AppResult<T> {
    serde_json::from_str(v.as_text().unwrap_or_default())
        .map_err(|e| AppError::Storage { detail: e.to_string() })
}

fn id_of(v: &SqlValue) -> u32 {
    v.as_int().unwrap_or(0) as u32
}

fn text(v: &SqlValue) -> String {
    v.as_text().unwrap_or_default().to_owned()
}

fn unknown() -> AppError {
    AppError::validation("id", "unknown")
}

impl Store {
    pub fn new(db: Arc<dyn Database>) -> AppResult<Self> {
        db.migrate("automation", MIGRATIONS)?;
        Ok(Self(db))
    }

    fn delete(&self, sql: &str, id: u32) -> AppResult<()> {
        self.0.execute(sql, &[(id as i64).into()]).map(drop)
    }

    pub fn macros(&self) -> AppResult<Vec<MacroInfo>> {
        let rows = self
            .0
            .query("SELECT id, name, steps FROM automation_macro ORDER BY name COLLATE NOCASE, id", &[])?;
        rows.iter()
            .map(|r| {
                let steps: Vec<MacroStep> = parse(&r[2])?;
                Ok(MacroInfo {
                    id: id_of(&r[0]),
                    name: text(&r[1]),
                    steps: steps.len() as u32,
                    duration_ms: duration(&steps),
                })
            })
            .collect()
    }

    pub fn macro_steps(&self, id: u32) -> AppResult<(String, Vec<MacroStep>)> {
        let rows =
            self.0.query("SELECT name, steps FROM automation_macro WHERE id = ?1", &[(id as i64).into()])?;
        let r = rows.first().ok_or_else(unknown)?;
        Ok((text(&r[0]), parse(&r[1])?))
    }

    pub fn add_macro(&self, name: &str, steps: &[MacroStep]) -> AppResult<()> {
        let name = check_name(name)?;
        self.0
            .execute(
                "INSERT INTO automation_macro (name, steps) VALUES (?1, ?2)",
                &[name.into(), json(&steps)?],
            )
            .map(drop)
    }

    pub fn rename_macro(&self, id: u32, name: &str) -> AppResult<()> {
        let name = check_name(name)?;
        match self.0.execute(
            "UPDATE automation_macro SET name = ?1 WHERE id = ?2",
            &[name.into(), (id as i64).into()],
        )? {
            0 => Err(unknown()),
            _ => Ok(()),
        }
    }

    pub fn remove_macro(&self, id: u32) -> AppResult<()> {
        self.delete("DELETE FROM automation_macro WHERE id = ?1", id)
    }

    pub fn scripts(&self) -> AppResult<Vec<Script>> {
        let rows = self
            .0
            .query("SELECT id, name, code FROM automation_script ORDER BY name COLLATE NOCASE, id", &[])?;
        Ok(rows.iter().map(|r| Script { id: id_of(&r[0]), name: text(&r[1]), code: text(&r[2]) }).collect())
    }

    pub fn script(&self, id: u32) -> AppResult<Script> {
        self.scripts()?.into_iter().find(|s| s.id == id).ok_or_else(unknown)
    }

    /// Returns the id.
    pub fn save_script(&self, id: Option<u32>, name: &str, code: &str) -> AppResult<u32> {
        let name = check_name(name)?;
        if code.len() > CODE_MAX {
            return Err(AppError::validation("code", &format!("0..{CODE_MAX} bytes")));
        }
        if let Some(id) = id {
            let n = self.0.execute(
                "UPDATE automation_script SET name = ?1, code = ?2 WHERE id = ?3",
                &[name.into(), code.into(), (id as i64).into()],
            )?;
            return if n == 0 { Err(unknown()) } else { Ok(id) };
        }
        self.0.execute(
            "INSERT INTO automation_script (name, code) VALUES (?1, ?2)",
            &[name.into(), code.into()],
        )?;
        let rows = self.0.query("SELECT MAX(id) FROM automation_script", &[])?;
        Ok(rows.first().map_or(0, |r| id_of(&r[0])))
    }

    pub fn remove_script(&self, id: u32) -> AppResult<()> {
        self.delete("DELETE FROM automation_script WHERE id = ?1", id)
    }

    /// `next_at` is left empty; it is not stored.
    pub fn schedules(&self) -> AppResult<Vec<Schedule>> {
        let rows = self
            .0
            .query("SELECT id, spec, last_at, last_result FROM automation_schedule ORDER BY id", &[])?;
        rows.iter()
            .map(|r| {
                Ok(Schedule {
                    id: id_of(&r[0]),
                    spec: parse(&r[1])?,
                    next_at: None,
                    last_at: match r[2] {
                        SqlValue::Real(v) => Some(v),
                        SqlValue::Int(v) => Some(v as f64),
                        _ => None,
                    },
                    last_result: match r[3] {
                        SqlValue::Text(_) => Some(parse(&r[3])?),
                        _ => None,
                    },
                })
            })
            .collect()
    }

    pub fn save_schedule(&self, id: Option<u32>, spec: &ScheduleSpec) -> AppResult<()> {
        let n = match id {
            Some(id) => self.0.execute(
                "UPDATE automation_schedule SET spec = ?1 WHERE id = ?2",
                &[json(spec)?, (id as i64).into()],
            )?,
            None => self.0.execute("INSERT INTO automation_schedule (spec) VALUES (?1)", &[json(spec)?])?,
        };
        if n == 0 { Err(unknown()) } else { Ok(()) }
    }

    pub fn note_schedule(&self, id: u32, at: f64, result: ScheduleResult) -> AppResult<()> {
        self.0
            .execute(
                "UPDATE automation_schedule SET last_at = ?1, last_result = ?2 WHERE id = ?3",
                &[SqlValue::Real(at), json(&result)?, (id as i64).into()],
            )
            .map(drop)
    }

    pub fn forget_result(&self, id: u32) -> AppResult<()> {
        self.delete("UPDATE automation_schedule SET last_at = NULL, last_result = NULL WHERE id = ?1", id)
    }

    pub fn remove_schedule(&self, id: u32) -> AppResult<()> {
        self.delete("DELETE FROM automation_schedule WHERE id = ?1", id)
    }
}
