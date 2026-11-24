use crate::events::{InputEvent, TextResult, TextStatus};
use crate::hub::ControlHub;
use crate::protocol::CLIPBOARD_MAX;
use angonan_core::{AppError, AppResult, DeviceId};
use std::sync::Arc;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

const PARALLEL: usize = 32;
/// scrcpy presses PASTE only from Android 7 on.
const PASTE_API: u32 = 24;

#[derive(Debug, PartialEq, Eq)]
enum Plan {
    Paste,
    Inject,
    ClipboardOnly,
}

fn plan(api: Option<u32>, text: &str) -> Plan {
    match api {
        Some(api) if api < PASTE_API && text.is_ascii() => Plan::Inject,
        Some(api) if api < PASTE_API => Plan::ClipboardOnly,
        _ => Plan::Paste,
    }
}

/// Types the same text on many devices. One result per target, in order.
pub async fn send(hub: &Arc<ControlHub>, targets: Vec<DeviceId>, text: String) -> AppResult<Vec<TextResult>> {
    if text.is_empty() || text.len() > CLIPBOARD_MAX {
        return Err(AppError::validation("text", &format!("1..{CLIPBOARD_MAX} bytes")));
    }
    let limit = Arc::new(Semaphore::new(PARALLEL));
    let text: Arc<str> = text.into();
    let mut jobs = JoinSet::new();
    let count = targets.len();
    for (n, id) in targets.into_iter().enumerate() {
        let (hub, text, limit) = (hub.clone(), text.clone(), limit.clone());
        jobs.spawn(async move {
            let _permit = limit.acquire().await;
            let (status, error) = match one(&hub, &id, &text).await {
                Ok(status) => (status, None),
                Err(e) => (TextStatus::Failed, Some(e)),
            };
            (n, TextResult { id, status, error })
        });
    }
    let mut out: Vec<Option<TextResult>> = vec![None; count];
    while let Some(done) = jobs.join_next().await {
        let (n, r) = done.map_err(AppError::internal)?;
        out[n] = Some(r);
    }
    Ok(out.into_iter().flatten().collect())
}

async fn one(hub: &Arc<ControlHub>, id: &DeviceId, text: &str) -> AppResult<TextStatus> {
    let session = hub.ensure(id).await?;
    let _lease = session.lease();
    match plan(hub.device(id).and_then(|d| d.api_level), text) {
        Plan::Paste => session.set_clipboard(text, true).await.map(|()| TextStatus::Sent),
        Plan::ClipboardOnly => {
            session.set_clipboard(text, false).await.map(|()| TextStatus::ManualPaste)
        }
        Plan::Inject => {
            session.input(&InputEvent::Text(text.to_owned()));
            Ok(TextStatus::Sent)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooses_the_method_by_android_version() {
        assert_eq!(plan(Some(34), "halo"), Plan::Paste);
        assert_eq!(plan(Some(24), "🙂"), Plan::Paste);
        assert_eq!(plan(None, "🙂"), Plan::Paste);
        assert_eq!(plan(Some(23), "halo 123"), Plan::Inject);
        assert_eq!(plan(Some(23), "halo 🙂"), Plan::ClipboardOnly);
    }
}
