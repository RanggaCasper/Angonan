use crate::ports::{Database, Migration, SqlValue};
use crate::{AppError, AppResult, EventBus};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VideoProfile {
    /// Longest side in pixels.
    pub max_size: u32,
    pub max_fps: u32,
    pub bit_rate: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AdbSettings {
    pub port: u16,
    /// Use this adb binary instead of the bundled one.
    pub path: Option<String>,
}

impl Default for AdbSettings {
    fn default() -> Self {
        Self { port: 5037, path: None }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceSettings {
    pub thumb: VideoProfile,
    pub full: VideoProfile,
    /// Video sessions that may start at the same time.
    pub max_concurrent_starts: u32,
    /// How long a hidden stream stays warm before its server is stopped.
    pub warm_seconds: u32,
    pub decoder_workers: u32,
    pub max_control_windows: u32,
}

impl Default for PerformanceSettings {
    fn default() -> Self {
        Self {
            thumb: VideoProfile { max_size: 360, max_fps: 15, bit_rate: 400_000 },
            full: VideoProfile { max_size: 1920, max_fps: 60, bit_rate: 8_000_000 },
            max_concurrent_starts: 8,
            warm_seconds: 5,
            decoder_workers: 3,
            max_control_windows: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub language: String,
    pub adb: AdbSettings,
    pub performance: PerformanceSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "id".into(),
            adb: AdbSettings::default(),
            performance: PerformanceSettings::default(),
        }
    }
}

impl Settings {
    /// Reads stored JSON; fields missing from an older version get defaults.
    fn from_stored(json: &str) -> Option<Self> {
        let mut base = serde_json::to_value(Self::default()).ok()?;
        merge(&mut base, serde_json::from_str(json).ok()?);
        let settings: Self = serde_json::from_value(base).ok()?;
        settings.validate().ok().map(|()| settings)
    }

    pub fn validate(&self) -> AppResult<()> {
        if !matches!(self.language.as_str(), "id" | "en") {
            return Err(AppError::validation("language", "id|en"));
        }
        if self.adb.port < 1024 {
            return Err(AppError::validation("adb.port", "1024..65535"));
        }
        let p = &self.performance;
        for (name, v) in [("thumb", &p.thumb), ("full", &p.full)] {
            for (field, value, lo, hi) in [
                ("maxSize", v.max_size, 120, 4096),
                ("maxFps", v.max_fps, 1, 120),
                ("bitRate", v.bit_rate, 100_000, 50_000_000),
            ] {
                if value < lo || value > hi {
                    return Err(AppError::validation(
                        &format!("{name}.{field}"),
                        &format!("{lo}..{hi}"),
                    ));
                }
            }
        }
        for (name, v, lo, hi) in [
            ("maxConcurrentStarts", p.max_concurrent_starts, 1, 64),
            ("warmSeconds", p.warm_seconds, 0, 300),
            ("decoderWorkers", p.decoder_workers, 1, 8),
            ("maxControlWindows", p.max_control_windows, 1, 16),
        ] {
            if v < lo || v > hi {
                return Err(AppError::validation(name, &format!("{lo}..{hi}")));
            }
        }
        Ok(())
    }
}

fn merge(base: &mut serde_json::Value, patch: serde_json::Value) {
    match (base, patch) {
        (serde_json::Value::Object(b), serde_json::Value::Object(p)) => {
            for (k, v) in p {
                merge(b.entry(k).or_insert(serde_json::Value::Null), v);
            }
        }
        (b, p) => *b = p,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct SettingsChanged(pub Settings);

/// Current settings, persisted through the `Database` port.
pub struct SettingsStore {
    current: RwLock<Settings>,
    db: Arc<dyn Database>,
    bus: EventBus,
}

impl SettingsStore {
    pub fn load(db: Arc<dyn Database>, bus: EventBus) -> AppResult<Self> {
        db.migrate(
            "settings",
            &[Migration {
                version: 1,
                sql: "CREATE TABLE settings_kv (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
            }],
        )?;
        let rows = db.query("SELECT value FROM settings_kv WHERE key = 'settings'", &[])?;
        // A corrupt or outdated row must never stop the app from starting.
        let current = rows
            .first()
            .and_then(|r| r.first())
            .and_then(SqlValue::as_text)
            .and_then(Settings::from_stored)
            .unwrap_or_default();
        Ok(Self { current: RwLock::new(current), db, bus })
    }

    pub fn get(&self) -> Settings {
        self.current.read().expect("settings poisoned").clone()
    }

    pub fn set(&self, next: Settings) -> AppResult<Settings> {
        next.validate()?;
        let json = serde_json::to_string(&next).map_err(AppError::internal)?;
        self.db.execute(
            "INSERT INTO settings_kv (key, value) VALUES ('settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            &[json.into()],
        )?;
        *self.current.write().expect("settings poisoned") = next.clone();
        self.bus.publish(SettingsChanged(next.clone()));
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_stored_settings_are_completed_with_defaults() {
        let s = Settings::from_stored(r#"{"language":"en","adb":{"port":5040}}"#).unwrap();
        assert_eq!(s.language, "en");
        assert_eq!(s.adb, AdbSettings { port: 5040, path: None });
        assert_eq!(s.performance, PerformanceSettings::default());
    }

    #[test]
    fn corrupt_or_invalid_stored_settings_are_rejected() {
        assert!(Settings::from_stored("{oops").is_none());
        assert!(Settings::from_stored(r#"{"adb":{"port":1}}"#).is_none());
    }

    #[test]
    fn rejects_out_of_range_values() {
        Settings::default().validate().unwrap();
        let mut s = Settings::default();
        s.performance.thumb.max_fps = 0;
        assert!(matches!(s.validate(), Err(AppError::Validation { .. })));
        let mut s = Settings::default();
        s.performance.decoder_workers = 99;
        assert!(s.validate().is_err());
    }
}
