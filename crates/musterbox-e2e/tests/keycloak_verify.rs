#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use musterbox_e2e::harness::E2eHarness;

#[tokio::test]
async fn registration_is_verifiable_via_keycloak() {
    let harness = E2eHarness::new();
    let email = common::unique_email("kcv");
    let (session, _) = harness
        .register_verified(&email, &common::unique_username("kuser"), common::PASSWORD)
        .await
        .unwrap();
    assert!(!session.access_token.is_empty());

    let id = harness
        .keycloak
        .wait_until_visible(&email, 5)
        .await
        .unwrap();
    assert!(id.is_some_and(|s| !s.is_empty()));

    harness.keycloak.verify_email(&email).await.unwrap();
}
