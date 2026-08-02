#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use musterbox_e2e::harness::E2eHarness;
use serde_json::json;

// Tournament creation + registration: register → bootstrap (subscription) →
// create game (category required) → publish → create tournament (auto-falls
// back to the seeded BEST_OF_SERIES_1V1 competition format) → registration
// options → register → assert participant row.
#[tokio::test]
async fn tournament_create_and_register() {
    let harness = E2eHarness::new();
    let email = common::unique_email("tourn");
    let username = common::unique_username("tu");
    let (session, _) = harness
        .register_verified(&email, &username, common::PASSWORD)
        .await
        .unwrap();
    let user_id = session.user["id"]
        .as_str()
        .expect("user id present")
        .to_owned();
    harness.db_bootstrap(&user_id).await.unwrap();

    let category_id = harness
        .db_scalar("SELECT id FROM game_categories WHERE slug = 'e2e-fps' LIMIT 1;")
        .await
        .unwrap();
    assert!(!category_id.is_empty(), "seeded e2e-fps category missing");

    let game = harness
        .backend
        .post_authed(
            &session.access_token,
            "/tournaments/games",
            json!({ "name": format!("E2E Game {}", &username), "categoryId": category_id }),
        )
        .await
        .unwrap();
    let game_id = game["id"]
        .as_str()
        .or_else(|| game["game"]["id"].as_str())
        .expect("game id present")
        .to_owned();
    assert!(!game_id.is_empty());

    harness
        .backend
        .patch_authed(
            &session.access_token,
            &format!("/tournaments/games/{game_id}/publish"),
            json!({}),
        )
        .await
        .unwrap();

    let tournament = harness
        .backend
        .post_authed(
            &session.access_token,
            "/tournaments",
            json!({
                "name": format!("E2E Tournament {}", &username),
                "gameId": game_id,
                "entryMethod": "FREE",
            }),
        )
        .await
        .unwrap();
    let tournament_id = tournament["id"]
        .as_str()
        .expect("tournament id present")
        .to_owned();
    assert!(
        tournament["competitionConfigurationId"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );

    let opts = harness
        .backend
        .get_authed(
            &session.access_token,
            &format!("/tournaments/{tournament_id}/registration-options"),
        )
        .await
        .unwrap();
    assert!(opts.is_object());

    let registered = harness
        .backend
        .post_authed(
            &session.access_token,
            &format!("/tournaments/{tournament_id}/register"),
            json!({ "paymentMethod": "FREE" }),
        )
        .await
        .unwrap();
    assert!(
        registered["registrationId"]
            .as_str()
            .or_else(|| registered["participantId"].as_str())
            .or_else(|| registered["id"].as_str())
            .is_some_and(|s| !s.is_empty())
    );
}
