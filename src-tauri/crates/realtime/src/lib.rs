//! Authenticated WebSocket on 127.0.0.1 for traffic that must stay ordered or
//! reach Web Workers: video out, input in. Roles are served by injected handlers.

use angonan_core::ports::{RealtimeConn, RealtimeHandler, RealtimeOut};
use angonan_core::{AppError, AppResult};
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;

const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
const QUEUE: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RealtimeEndpoint {
    pub url: String,
    pub token: String,
}

/// First message of every connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct RealtimeHello {
    pub token: String,
    pub role: String,
}

type Handlers = HashMap<&'static str, Arc<dyn RealtimeHandler>>;

pub struct RealtimeServer {
    listener: TcpListener,
    endpoint: RealtimeEndpoint,
    origins: Vec<String>,
    handlers: Handlers,
}

impl RealtimeServer {
    pub async fn bind(origins: Vec<String>, handlers: Vec<Arc<dyn RealtimeHandler>>) -> AppResult<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(AppError::internal)?;
        let port = listener.local_addr().map_err(AppError::internal)?.port();
        let token: String = rand::rng().random::<[u8; 32]>().iter().map(|b| format!("{b:02x}")).collect();
        Ok(Self {
            listener,
            endpoint: RealtimeEndpoint { url: format!("ws://127.0.0.1:{port}"), token },
            origins,
            handlers: handlers.into_iter().map(|h| (h.role(), h)).collect(),
        })
    }

    pub fn endpoint(&self) -> RealtimeEndpoint {
        self.endpoint.clone()
    }

    pub async fn run(self) {
        let shared = Arc::new((self.origins, self.handlers, self.endpoint.token));
        loop {
            match self.listener.accept().await {
                Ok((sock, _)) => {
                    let _ = sock.set_nodelay(true);
                    let shared = shared.clone();
                    tokio::spawn(async move {
                        if let Err(e) = serve(sock, &shared.0, &shared.1, &shared.2).await {
                            tracing::debug!("realtime: {e}");
                        }
                    });
                }
                Err(e) => {
                    tracing::warn!("realtime accept: {e}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }
}

async fn serve(
    sock: TcpStream,
    origins: &[String],
    handlers: &Handlers,
    token: &str,
) -> AppResult<()> {
    #[allow(clippy::result_large_err)] // signature fixed by tungstenite
    let check = |req: &Request, res: Response| {
        let origin = req.headers().get("origin").and_then(|o| o.to_str().ok());
        if origin.is_some_and(|o| origins.iter().any(|a| a == o)) {
            return Ok(res);
        }
        let mut denied = ErrorResponse::new(None);
        *denied.status_mut() = StatusCode::FORBIDDEN;
        Err(denied)
    };
    let accept = tokio_tungstenite::accept_hdr_async(sock, check);
    let mut ws = tokio::time::timeout(HELLO_TIMEOUT, accept)
        .await
        .map_err(|_| AppError::internal("handshake timeout"))?
        .map_err(AppError::internal)?;

    let first = tokio::time::timeout(HELLO_TIMEOUT, ws.next())
        .await
        .map_err(|_| AppError::internal("hello timeout"))?;
    let Some(Ok(Message::Text(text))) = first else {
        return Err(AppError::internal("no hello"));
    };
    let hello: RealtimeHello = serde_json::from_str(&text).map_err(AppError::internal)?;
    if hello.token != token {
        return Err(AppError::internal("bad token"));
    }
    let Some(handler) = handlers.get(hello.role.as_str()).cloned() else {
        let _ = ws.close(None).await;
        return Err(AppError::ModuleDisabled { module: hello.role });
    };

    let (mut sink, mut source) = ws.split();
    let (in_tx, incoming) = mpsc::channel(QUEUE);
    let (outgoing, mut out_rx) = mpsc::channel(QUEUE);
    let reader = async {
        while let Some(Ok(msg)) = source.next().await {
            match msg {
                Message::Text(t) if in_tx.send(t.to_string()).await.is_err() => break,
                Message::Close(_) => break,
                _ => {}
            }
        }
        // Dropping the sender tells the handler that the client is gone.
        drop(in_tx);
    };
    let writer = async {
        while let Some(out) = out_rx.recv().await {
            let msg = match out {
                RealtimeOut::Binary(b) => Message::Binary(b),
                RealtimeOut::Text(t) => Message::Text(t.into()),
            };
            if sink.send(msg).await.is_err() {
                break;
            }
        }
    };
    // The connection ends when the handler does; the handler ends when the reader does.
    let serve = handler.serve(RealtimeConn { incoming, outgoing });
    tokio::select! {
        _ = async { tokio::join!(reader, serve) } => {}
        _ = writer => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bytes::Bytes;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    struct Echo(mpsc::UnboundedSender<&'static str>);

    #[async_trait]
    impl RealtimeHandler for Echo {
        fn role(&self) -> &'static str {
            "echo"
        }
        async fn serve(&self, mut conn: RealtimeConn) {
            while let Some(m) = conn.incoming.recv().await {
                let _ = conn.outgoing.send(RealtimeOut::Binary(Bytes::from(m))).await;
            }
            let _ = self.0.send("closed");
        }
    }

    const ORIGIN: &str = "http://tauri.localhost";
    type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

    async fn server() -> (RealtimeEndpoint, mpsc::UnboundedReceiver<&'static str>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let s = RealtimeServer::bind(vec![ORIGIN.into()], vec![Arc::new(Echo(tx))]).await.unwrap();
        let e = s.endpoint();
        tokio::spawn(s.run());
        (e, rx)
    }

    async fn dial(e: &RealtimeEndpoint, origin: &str) -> Result<Ws, tokio_tungstenite::tungstenite::Error> {
        let mut req = e.url.as_str().into_client_request()?;
        req.headers_mut().insert("origin", origin.parse().unwrap());
        Ok(tokio_tungstenite::connect_async(req).await?.0)
    }

    fn hello(token: &str, role: &str) -> Message {
        let h = RealtimeHello { token: token.into(), role: role.into() };
        Message::Text(serde_json::to_string(&h).unwrap().into())
    }

    #[tokio::test]
    async fn routes_messages_in_order_and_signals_close() {
        let (e, mut closed) = server().await;
        let mut ws = dial(&e, ORIGIN).await.unwrap();
        ws.send(hello(&e.token, "echo")).await.unwrap();
        for i in 0..50 {
            ws.send(Message::Text(i.to_string().into())).await.unwrap();
        }
        for i in 0..50 {
            let m = ws.next().await.unwrap().unwrap();
            assert_eq!(m.into_data(), Bytes::from(i.to_string()));
        }
        ws.close(None).await.unwrap();
        assert_eq!(closed.recv().await, Some("closed"));
    }

    #[tokio::test]
    async fn rejects_foreign_origins() {
        let (e, _c) = server().await;
        assert!(dial(&e, "https://evil.example").await.is_err());
        assert!(tokio_tungstenite::connect_async(&e.url).await.is_err());
    }

    #[tokio::test]
    async fn rejects_bad_tokens_and_unknown_roles() {
        let (e, _c) = server().await;
        for h in [hello("nope", "echo"), hello(&e.token, "video"), Message::Text("{}".into())] {
            let mut ws = dial(&e, ORIGIN).await.unwrap();
            ws.send(h).await.unwrap();
            let next = tokio::time::timeout(Duration::from_secs(2), ws.next()).await.unwrap();
            assert!(!matches!(next, Some(Ok(Message::Binary(_) | Message::Text(_)))));
        }
    }
}
