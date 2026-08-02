use std::sync::Arc;
use std::time::Duration;

use musterbox_sdk::wallet::{WalletStream, WalletStreamState};
use musterbox_session::{InMemoryCredentialStore, SessionManager};

fn main() {
    let token = std::env::var("WALLET_TOKEN").unwrap_or_else(|_| {
        eprintln!("WALLET_TOKEN env var is required");
        std::process::exit(1);
    });
    let url = std::env::var("WALLET_URL").unwrap_or_else(|_| "ws://localhost:4101/ws".into());
    let session = Arc::new(SessionManager::new(
        Arc::new(InMemoryCredentialStore::new()),
        "tic-tac-toe".into(),
        80,
    ));
    session
        .authenticate(token, String::new(), None, 3_600_000, 3_600_000)
        .unwrap_or_else(|e| {
            eprintln!("authenticate failed: {e}");
            std::process::exit(1);
        });

    let stream = WalletStream::new(url, Arc::clone(&session), 3000, 1000, 5);
    println!("state before start: {:?}", stream.state());
    let started = stream.start();
    println!("start returned: {started}");

    for i in 0..60 {
        std::thread::sleep(Duration::from_millis(250));
        let state = stream.state();
        let updates = stream.poll_updates(10);
        for u in &updates {
            println!("EVENT t={} {} -> {}", i * 250, u.event_type, u.payload);
        }
        if i % 8 == 0 {
            println!("t={} state={:?}", i * 250, state);
        }
        if state == WalletStreamState::Failed {
            println!("stream failed; giving up");
            break;
        }
    }
    let _ = stream.stop();
    println!("stopped, state now: {:?}", stream.state());
}
