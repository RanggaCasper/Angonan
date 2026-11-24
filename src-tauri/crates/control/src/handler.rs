use crate::events::InputClientMsg;
use crate::hub::ControlHub;
use crate::session::{Lease, Session};
use crate::sync::SyncManager;
use angonan_core::DeviceId;
use angonan_core::ports::{RealtimeConn, RealtimeHandler};
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Arc;

/// `input` role of the realtime socket. Messages are applied strictly in order.
pub struct InputHandler {
    hub: Arc<ControlHub>,
    sync: Arc<SyncManager>,
}

impl InputHandler {
    pub fn new(hub: Arc<ControlHub>, sync: Arc<SyncManager>) -> Arc<Self> {
        Arc::new(Self { hub, sync })
    }
}

#[async_trait]
impl RealtimeHandler for InputHandler {
    fn role(&self) -> &'static str {
        "input"
    }

    async fn serve(&self, mut conn: RealtimeConn) {
        let mut held: HashMap<DeviceId, (Arc<Session>, Lease)> = HashMap::new();
        while let Some(text) = conn.incoming.recv().await {
            let (id, event) = match serde_json::from_str::<InputClientMsg>(&text) {
                Ok(m) => m.split(),
                Err(e) => {
                    tracing::warn!("input message: {e}");
                    continue;
                }
            };
            let open = held.get(&id).is_some_and(|(s, _)| !s.is_closed());
            if !open {
                match self.hub.ensure(&id).await {
                    Ok(s) => {
                        let lease = s.lease();
                        held.insert(id.clone(), (s, lease));
                    }
                    // Already reported through ControlState.
                    Err(_) => {
                        held.remove(&id);
                        continue;
                    }
                }
            }
            if let Some(event) = event {
                self.sync.dispatch(&id, &event);
            }
        }
        for id in held.keys() {
            self.sync.release_input(id);
        }
    }
}
