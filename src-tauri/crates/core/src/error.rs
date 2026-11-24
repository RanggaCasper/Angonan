use crate::DeviceId;
use serde::{Deserialize, Serialize};
use specta::Type;

pub type AppResult<T> = Result<T, AppError>;

/// Error contract shared with the frontend: `code` is translated there,
/// `detail` is only for logs.
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize, Deserialize, Type)]
#[serde(tag = "code", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum AppError {
    #[error("device {id} not found")]
    DeviceNotFound { id: DeviceId },
    #[error("device {id} is offline")]
    DeviceOffline { id: DeviceId },
    #[error("device {id} has not authorized this computer")]
    Unauthorized { id: DeviceId },
    #[error("adb unavailable: {detail}")]
    AdbUnavailable { detail: String },
    #[error("stream failed on {id}: {detail}")]
    StreamFailed { id: DeviceId, detail: String },
    #[error("control failed on {id}: {detail}")]
    ControlFailed { id: DeviceId, detail: String },
    #[error("{feature} needs Android API {min_api}")]
    Unsupported { feature: String, min_api: u32 },
    #[error("module {module} is disabled")]
    ModuleDisabled { module: String },
    #[error("invalid {field}: {reason}")]
    Validation { field: String, reason: String },
    #[error("storage: {detail}")]
    Storage { detail: String },
    #[error("internal: {detail}")]
    Internal { detail: String },
}

impl AppError {
    pub fn internal(e: impl std::fmt::Display) -> Self {
        Self::Internal { detail: e.to_string() }
    }
    pub fn adb(e: impl std::fmt::Display) -> Self {
        Self::AdbUnavailable { detail: e.to_string() }
    }
    pub fn validation(field: &str, reason: &str) -> Self {
        Self::Validation { field: field.into(), reason: reason.into() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_with_a_code_tag() {
        let e = AppError::Unsupported { feature: "paste".into(), min_api: 24 };
        assert_eq!(
            serde_json::to_value(e).unwrap(),
            serde_json::json!({ "code": "unsupported", "feature": "paste", "minApi": 24 })
        );
    }
}
