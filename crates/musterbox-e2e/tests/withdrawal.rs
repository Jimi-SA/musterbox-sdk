#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use musterbox_e2e::harness::E2eHarness;
use serde_json::json;

// Full self-custody withdrawal lifecycle against the isolated stack:
// register → keycloak verify → login → bind wallet pubkey (shared e2e-user
// keypair) → subscription+KYC bootstrap → OTP → PIN → issue unsigned tx →
// client-side sign → submit → assert COMPLETED on-chain.
#[tokio::test]
async fn withdrawal_lifecycle_full() {
    let harness = E2eHarness::new();
    let email = common::unique_email("wdraw");
    let username = common::unique_username("wd");
    let (session, _) = harness
        .register_verified(&email, &username, common::PASSWORD)
        .await
        .unwrap();
    let user_id = session.user["id"]
        .as_str()
        .expect("user id present")
        .to_owned();

    let reg = harness.register_wallet_pubkey(&session).await.unwrap();
    assert_eq!(
        reg["publicKey"].as_str(),
        Some(harness.config.solana_user_pubkey.as_str())
    );
    assert!(
        reg["depositAddress"]
            .as_str()
            .is_some_and(|a| !a.is_empty())
    );

    harness.db_bootstrap(&user_id).await.unwrap();
    harness
        .wallet_set_pin(&session, &email, "123456")
        .await
        .unwrap();

    let unsigned = harness
        .backend
        .post_authed(
            &session.access_token,
            "/wallet/create-unsigned-withdrawal-tx",
            json!({
                "amount": 5,
                "destinationAddress": "4Dv5sKoCSJctgAXfWRvBesgHvw8GWdoTXVoHP6wbNrTv",
                "idempotencyKey": format!("rust-withdraw-{}", user_id),
                "pinCode": "123456"
            }),
        )
        .await
        .unwrap();
    let transaction_id = unsigned["transactionId"]
        .as_str()
        .expect("transactionId present")
        .to_owned();
    let unsigned_tx = unsigned["unsignedTx"]
        .as_str()
        .expect("unsignedTx present")
        .to_owned();
    assert_eq!(unsigned["netAmount"].as_f64(), Some(4.5));

    let signed = harness.sign_unsigned_tx(&unsigned_tx).await.unwrap();
    assert!(!signed.is_empty());

    let submitted = harness
        .backend
        .post_authed(
            &session.access_token,
            "/wallet/submit-signed-tx",
            json!({ "transactionId": transaction_id, "signedTransaction": signed }),
        )
        .await
        .unwrap();
    assert_eq!(
        submitted["transaction"]["status"].as_str(),
        Some("COMPLETED")
    );
    assert!(
        submitted["txSignature"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
}
