//! Saved texts for simultaneous typing.

use angonan_core::ports::{Database, Migration};
use angonan_core::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Arc;

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: "CREATE TABLE templates_text (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            body TEXT NOT NULL
        )",
}];

const NAME_MAX: usize = 80;
const BODY_MAX: usize = 100_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TextTemplate {
    pub id: u32,
    pub name: String,
    pub body: String,
}

pub struct TemplatesService {
    db: Arc<dyn Database>,
}

impl TemplatesService {
    pub fn new(db: Arc<dyn Database>) -> AppResult<Self> {
        db.migrate("templates", MIGRATIONS)?;
        Ok(Self { db })
    }

    pub fn list(&self) -> AppResult<Vec<TextTemplate>> {
        let rows = self
            .db
            .query("SELECT id, name, body FROM templates_text ORDER BY name COLLATE NOCASE, id", &[])?;
        Ok(rows
            .iter()
            .map(|r| TextTemplate {
                id: r[0].as_int().unwrap_or(0) as u32,
                name: r[1].as_text().unwrap_or_default().to_owned(),
                body: r[2].as_text().unwrap_or_default().to_owned(),
            })
            .collect())
    }

    /// `id: None` creates a template.
    pub fn save(&self, id: Option<u32>, name: &str, body: &str) -> AppResult<Vec<TextTemplate>> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > NAME_MAX {
            return Err(AppError::validation("name", &format!("1..{NAME_MAX}")));
        }
        if body.is_empty() || body.len() > BODY_MAX {
            return Err(AppError::validation("body", &format!("1..{BODY_MAX} bytes")));
        }
        match id {
            None => {
                self.db.execute(
                    "INSERT INTO templates_text (name, body) VALUES (?1, ?2)",
                    &[name.into(), body.into()],
                )?;
            }
            Some(id) => {
                let n = self.db.execute(
                    "UPDATE templates_text SET name = ?1, body = ?2 WHERE id = ?3",
                    &[name.into(), body.into(), (id as i64).into()],
                )?;
                if n == 0 {
                    return Err(AppError::validation("id", "unknown"));
                }
            }
        }
        self.list()
    }

    pub fn remove(&self, id: u32) -> AppResult<Vec<TextTemplate>> {
        self.db.execute("DELETE FROM templates_text WHERE id = ?1", &[(id as i64).into()])?;
        self.list()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use angonan_core::ports::SqlValue;

    struct NoDb;
    impl Database for NoDb {
        fn migrate(&self, _: &str, _: &[Migration]) -> AppResult<()> {
            Ok(())
        }
        fn execute(&self, _: &str, _: &[SqlValue]) -> AppResult<usize> {
            Ok(0)
        }
        fn query(&self, _: &str, _: &[SqlValue]) -> AppResult<Vec<Vec<SqlValue>>> {
            Ok(vec![vec![1i64.into(), "n".into(), "halo 🙂".into()]])
        }
        fn transaction(&self, _: &[(&str, Vec<SqlValue>)]) -> AppResult<()> {
            Ok(())
        }
    }

    #[test]
    fn validates_input() {
        let t = TemplatesService::new(Arc::new(NoDb)).unwrap();
        assert!(t.save(None, "  ", "x").is_err());
        assert!(t.save(None, "n", "").is_err());
        assert!(t.save(None, &"n".repeat(81), "x").is_err());
        assert!(t.save(Some(9), "n", "x").is_err(), "unknown id");
        assert_eq!(t.save(None, "n", "x").unwrap()[0].body, "halo 🙂");
    }
}
