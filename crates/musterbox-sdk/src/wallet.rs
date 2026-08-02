use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::sync::Notify;
use tokio::time::timeout;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use tracing::{debug, info, warn};

use musterbox_session::SessionManager;

/// WebSocket protocol version spoken to the wallet gateway.
const PROTOCOL_VERSION: &str = "1.0";

/// Lifecycle state of the wallet balance stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum WalletStreamState {
    /// Not started or already stopped.
    Stopped = 0,
    /// Connecting or reconnecting.
    Connecting = 1,
    /// Authenticated and receiving updates.
    Connected = 2,
    /// Failed and gave up.
    Failed = 3,
}

/// A single wallet event delivered from the gateway.
#[derive(Debug, Clone)]
pub struct WalletUpdate {
    /// Event type: `balanceUpdate` or `transactionUpdate`.
    pub event_type: String,
    /// Raw payload delivered by the gateway.
    pub payload: serde_json::Value,
    /// Local receipt timestamp in milliseconds.
    pub received_at_ms: u64,
}

struct WalletStreamInner {
    url: String,
    session: Arc<SessionManager>,
    state: AtomicU8,
    queue: Mutex<VecDeque<WalletUpdate>>,
    shutdown: Arc<AtomicBool>,
    stop_notify: Arc<Notify>,
    connect_timeout_ms: u64,
    reconnect_delay_ms: u64,
    max_reconnect_attempts: u32,
    handle: Mutex<Option<std::thread::JoinHandle<()>>>,
}
#[derive(Clone)]
pub struct WalletStream {
    inner: Arc<WalletStreamInner>,
}

impl std::fmt::Debug for WalletStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WalletStream")
            .field("url", &self.inner.url)
            .field("state", &self.state())
            .finish_non_exhaustive()
    }
}

impl WalletStream {
    /// Create a new wallet stream.
    ///
    /// The stream does not connect until [`Self::start`] is called.
    #[must_use]
    pub fn new(
        url: String,
        session: Arc<SessionManager>,
        connect_timeout_ms: u64,
        reconnect_delay_ms: u64,
        max_reconnect_attempts: u32,
    ) -> Self {
        Self {
            inner: Arc::new(WalletStreamInner {
                url,
                session,
                state: AtomicU8::new(WalletStreamState::Stopped as u8),
                queue: Mutex::new(VecDeque::new()),
                shutdown: Arc::new(AtomicBool::new(true)),
                stop_notify: Arc::new(Notify::new()),
                connect_timeout_ms,
                reconnect_delay_ms,
                max_reconnect_attempts,
                handle: Mutex::new(None),
            }),
        }
    }

    /// Begin the background connection loop.
    ///
    /// Returns `false` if the stream is already running.
    #[must_use]
    pub fn start(&self) -> bool {
        let mut handle = self.inner.handle.lock().unwrap();
        if handle.is_some() {
            return false;
        }
        self.inner.shutdown.store(false, Ordering::SeqCst);
        let inner = Arc::clone(&self.inner);
        let stop_notify = Arc::clone(&self.inner.stop_notify);
        let thread = std::thread::Builder::new()
            .name("musterbox-wallet-stream".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        set_state(&inner, WalletStreamState::Failed);
                        warn!("wallet stream runtime failed to start: {e}");
                        return;
                    }
                };
                runtime.block_on(run_loop(inner, stop_notify));
            });
        match thread {
            Ok(handle_thread) => {
                *handle = Some(handle_thread);
                true
            }
            Err(e) => {
                warn!("wallet stream thread spawn failed: {e}");
                set_state(&self.inner, WalletStreamState::Failed);
                false
            }
        }
    }

    /// Stop the background connection loop and drain any thread.
    #[must_use]
    pub fn stop(&self) -> bool {
        let handle = {
            let mut h = self.inner.handle.lock().unwrap();
            h.take()
        };
        let Some(handle_thread) = handle else {
            return false;
        };
        self.inner.shutdown.store(true, Ordering::SeqCst);
        self.inner.stop_notify.notify_waiters();
        let _ = handle_thread.join();
        set_state(&self.inner, WalletStreamState::Stopped);
        true
    }

    /// Drain up to `max` buffered wallet updates.
    #[must_use]
    pub fn poll_updates(&self, max: usize) -> Vec<WalletUpdate> {
        if max == 0 {
            return Vec::new();
        }
        let mut queue = self.inner.queue.lock().unwrap();
        let take = queue.len().min(max);
        queue.drain(..take).collect()
    }

    /// Current stream state.
    #[must_use]
    pub fn state(&self) -> WalletStreamState {
        let state = self.inner.state.load(Ordering::SeqCst);
        match state {
            1 => WalletStreamState::Connecting,
            2 => WalletStreamState::Connected,
            3 => WalletStreamState::Failed,
            _ => WalletStreamState::Stopped,
        }
    }

    /// Whether the stream is currently connected.
    #[must_use]
    pub fn is_connected(&self) -> bool {
        self.state() == WalletStreamState::Connected
    }
}

fn set_state(inner: &WalletStreamInner, state: WalletStreamState) {
    inner.state.store(state as u8, Ordering::SeqCst);
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

async fn run_loop(inner: Arc<WalletStreamInner>, stop_notify: Arc<Notify>) {
    let mut reconnect_attempt: u32 = 0;

    loop {
        if inner.shutdown.load(Ordering::SeqCst) {
            return;
        }
        set_state(&inner, WalletStreamState::Connecting);
        if connect_once(&inner, &stop_notify).await.is_ok() {
            reconnect_attempt = 0;
        } else {
            reconnect_attempt += 1;
            if reconnect_attempt >= inner.max_reconnect_attempts {
                warn!("wallet stream gave up after {reconnect_attempt} attempts");
                set_state(&inner, WalletStreamState::Failed);
                return;
            }
            debug!("wallet stream reconnect attempt {reconnect_attempt}");
            if !wait_before_reconnect(&inner, &stop_notify).await {
                return;
            }
        }
    }
}

async fn connect_once(inner: &Arc<WalletStreamInner>, stop_notify: &Arc<Notify>) -> Result<(), ()> {
    let ws_url = if inner.url.starts_with("ws://") || inner.url.starts_with("wss://") {
        inner.url.clone()
    } else {
        format!("wss://{}/ws", inner.url.trim_end_matches('/'))
    };

    let (ws_stream, _) = match timeout(
        Duration::from_millis(inner.connect_timeout_ms),
        connect_async(&ws_url),
    )
    .await
    {
        Ok(Ok(ok)) => ok,
        Ok(Err(e)) => {
            debug!("wallet stream connect failed: {e}");
            return Err(());
        }
        Err(_) => {
            debug!("wallet stream connect timeout");
            return Err(());
        }
    };

    info!("wallet stream connected to {ws_url}");
    let (mut writer, mut reader) = ws_stream.split();

    let token = inner.session.access_token().ok().flatten();
    let Some(token) = token else {
        warn!("wallet stream: no access token available");
        return Err(());
    };

    let auth_msg = serde_json::json!({
        "type": "authenticate",
        "token": token,
        "game_id": inner.session.game_id,
        "protocol_version": PROTOCOL_VERSION,
    });
    if writer
        .send(Message::Text(auth_msg.to_string()))
        .await
        .is_err()
    {
        return Err(());
    }

    set_state(inner, WalletStreamState::Connected);

    loop {
        if inner.shutdown.load(Ordering::SeqCst) {
            return Ok(());
        }
        let next = tokio::select! {
            _ = stop_notify.notified() => {
                return Ok(());
            }
            msg = reader.next() => msg,
        };
        let Some(Ok(msg)) = next else {
            debug!("wallet stream read closed or errored");
            return Err(());
        };
        match msg {
            Message::Text(text) => {
                handle_text_message(inner, &text);
            }
            Message::Ping(payload) => {
                if writer.send(Message::Pong(payload)).await.is_err() {
                    return Err(());
                }
            }
            Message::Close(_) => {
                debug!("wallet stream close frame received");
                return Err(());
            }
            _ => {}
        }
    }
}

fn handle_text_message(inner: &Arc<WalletStreamInner>, text: &str) {
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(text) else {
        debug!("wallet stream: unparseable message");
        return;
    };
    let event_type = parsed
        .get("type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    if event_type == "balanceUpdate" || event_type == "transactionUpdate" {
        let update = WalletUpdate {
            event_type,
            payload: parsed,
            received_at_ms: now_ms(),
        };
        let mut queue = inner.queue.lock().unwrap();
        if queue.len() < 1024 {
            queue.push_back(update);
        }
        debug!("wallet stream event received");
    }
}

async fn wait_before_reconnect(inner: &Arc<WalletStreamInner>, stop_notify: &Arc<Notify>) -> bool {
    tokio::select! {
        _ = stop_notify.notified() => false,
        _ = tokio::time::sleep(Duration::from_millis(inner.reconnect_delay_ms)) => {
            !inner.shutdown.load(Ordering::SeqCst)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musterbox_session::SessionManager;

    #[test]
    fn state_round_trips() {
        let session = Arc::new(SessionManager::new(
            Arc::new(musterbox_session::InMemoryCredentialStore::new()),
            "test-game".into(),
            80,
        ));
        let stream = WalletStream::new("ws://localhost:1/ws".into(), session, 100, 10, 1);
        assert_eq!(stream.state(), WalletStreamState::Stopped);
        assert!(!stream.is_connected());
        assert!(!stream.stop());
    }

    #[test]
    fn poll_empty_queue() {
        let session = Arc::new(SessionManager::new(
            Arc::new(musterbox_session::InMemoryCredentialStore::new()),
            "test-game".into(),
            80,
        ));
        let stream = WalletStream::new("ws://localhost:1/ws".into(), session, 100, 10, 1);
        assert!(stream.poll_updates(10).is_empty());
    }
}
