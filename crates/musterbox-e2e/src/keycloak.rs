use crate::config::E2eConfig;
use serde_json::{Value, json};
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum KeycloakError {
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("admin token: {0}")]
    AdminToken(String),
    #[error("email not found after retries: {email}")]
    EmailNotFound { email: String },
    #[error("verify request failed with HTTP {status}: {body}")]
    VerifyFailed { status: u16, body: String },
}

pub struct KeycloakAdmin {
    http: reqwest::Client,
    base: String,
    realm: String,
    admin_user: String,
    admin_pass: String,
    client_id: String,
}

impl KeycloakAdmin {
    pub fn new(cfg: &E2eConfig) -> Self {
        Self {
            http: reqwest::Client::new(),
            base: cfg.keycloak_base.clone(),
            realm: cfg.realm.clone(),
            admin_user: cfg.admin_user.clone(),
            admin_pass: cfg.admin_pass.clone(),
            client_id: cfg.keycloak_client.clone(),
        }
    }

    pub async fn admin_token(&self) -> Result<String, KeycloakError> {
        let url = format!("{}/realms/master/protocol/openid-connect/token", self.base);
        let resp = self
            .http
            .post(url)
            .form(&[
                ("grant_type", "password"),
                ("client_id", self.client_id.as_str()),
                ("username", self.admin_user.as_str()),
                ("password", self.admin_pass.as_str()),
            ])
            .send()
            .await?;
        let body: Value = resp.json().await?;
        body.get("access_token")
            .and_then(|t| t.as_str())
            .map(str::to_owned)
            .ok_or_else(|| KeycloakError::AdminToken(body.to_string()))
    }

    pub async fn user_id_by_email(&self, email: &str) -> Result<Option<String>, KeycloakError> {
        let token = self.admin_token().await?;
        let url = format!(
            "{}/admin/realms/{}/users?email={}",
            self.base, self.realm, email
        );
        let resp = self.http.get(url).bearer_auth(token).send().await?;
        let users: Vec<Value> = resp.json().await?;
        Ok(users
            .first()
            .and_then(|u| u.get("id"))
            .and_then(|i| i.as_str())
            .map(str::to_owned))
    }

    pub async fn verify_email(&self, email: &str) -> Result<(), KeycloakError> {
        let token = self.admin_token().await?;
        let user_id =
            self.user_id_by_email(email)
                .await?
                .ok_or_else(|| KeycloakError::EmailNotFound {
                    email: email.into(),
                })?;
        let url = format!(
            "{}/admin/realms/{}/users/{}",
            self.base, self.realm, user_id
        );
        let payload = json!({ "emailVerified": true, "requiredActions": [] });
        let status = self
            .http
            .put(url)
            .bearer_auth(token)
            .json(&payload)
            .send()
            .await?;
        if status.status().is_success() {
            Ok(())
        } else {
            Err(KeycloakError::VerifyFailed {
                status: status.status().as_u16(),
                body: status.text().await.unwrap_or_default(),
            })
        }
    }

    pub async fn wait_until_visible(
        &self,
        email: &str,
        attempts: u32,
    ) -> Result<Option<String>, KeycloakError> {
        for i in 0..attempts {
            if let Some(id) = self.user_id_by_email(email).await? {
                return Ok(Some(id));
            }
            tokio::time::sleep(Duration::from_millis(500 + u64::from(i) * 250)).await;
        }
        Ok(None)
    }
}
