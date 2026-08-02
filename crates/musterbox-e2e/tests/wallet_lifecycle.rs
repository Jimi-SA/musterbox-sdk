#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use musterbox_e2e::harness::E2eHarness;
use serde_json::json;

#[tokio::test]
async fn wallet_lifecycle_full() {
    let harness = E2eHarness::new();
    let email = common::unique_email("wallet");
    let username = common::unique_username("wuser");
    let (session, reg_resp) = harness
        .register_verified(&email, &username, common::PASSWORD)
        .await
        .unwrap();
    assert_eq!(reg_resp["user"]["role"].as_str(), Some("gamer"));
    assert!(
        reg_resp["user"]["referral_code"]
            .as_str()
            .is_some_and(|c| !c.is_empty())
    );

    assert!(!session.access_token.is_empty());
    assert!(!session.refresh_token.is_empty());
    assert_eq!(session.user["is_email_verified"].as_bool(), Some(true));
    assert_eq!(session.user["needs_onboarding"].as_bool(), Some(false));

    let setup = harness
        .backend
        .post_authed(&session.access_token, "/wallet/setup", json!({}))
        .await
        .unwrap();
    let wallet = &setup["wallet"];
    assert!(wallet["id"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(wallet["userId"].as_str().is_some_and(|s| !s.is_empty()));
    assert_eq!(setup["alreadySetup"].as_bool(), Some(false));

    let mnemonic = harness
        .backend
        .post_authed(
            &session.access_token,
            "/wallet/generate-mnemonic",
            json!({}),
        )
        .await
        .unwrap();
    let public_key = mnemonic["publicKey"]
        .as_str()
        .expect("publicKey present")
        .to_owned();
    assert!(!public_key.is_empty());
    assert!(
        mnemonic["mnemonic"]
            .as_str()
            .is_some_and(|m| m.split_whitespace().count() >= 12)
    );

    let reg = harness
        .backend
        .post_authed(
            &session.access_token,
            "/wallet/public-key",
            json!({ "publicKey": public_key }),
        )
        .await
        .unwrap();
    let deposit = reg["depositAddress"]
        .as_str()
        .expect("depositAddress present");
    assert!(deposit.len() >= 32);
    assert_eq!(reg["network"].as_str(), Some("solana"));

    let balance = harness
        .backend
        .get_authed(&session.access_token, "/wallet/balance")
        .await
        .unwrap();
    assert_eq!(balance["publicKey"].as_str(), Some(public_key.as_str()));
    assert_eq!(balance["seedPhraseBackedUp"].as_bool(), Some(true));
    assert_eq!(balance["kycStatus"].as_str(), Some("not_started"));

    let addr = harness
        .backend
        .get_authed(&session.access_token, "/wallet/deposit/address?asset=USDC")
        .await
        .unwrap();
    assert!(addr["address"].as_str().is_some_and(|a| !a.is_empty()));
}
