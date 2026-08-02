use crate::client::{BackendClient, LoginRequest, LoginResponse, RegisterRequest};
use crate::config::E2eConfig;
use crate::keycloak::{KeycloakAdmin, KeycloakError};
use serde_json::{Value, json};
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum HarnessError {
    #[error("api: {0}")]
    Api(#[from] crate::client::ApiError),
    #[error("keycloak: {0}")]
    Keycloak(#[from] KeycloakError),
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("command `{cmd}` failed with status {status}: {stderr}")]
    Command {
        cmd: String,
        status: i32,
        stderr: String,
    },
    #[error("expected field {field} missing in {body}")]
    MissingField { field: &'static str, body: String },
    #[error("verification code for {email} not found after {attempts} attempts")]
    OtpNotFound { email: String, attempts: u32 },
    #[error("expected {expected}, got {actual}")]
    Mismatch { expected: String, actual: String },
}

pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    pub user: Value,
}

pub struct E2eHarness {
    pub backend: BackendClient,
    pub keycloak: KeycloakAdmin,
    pub config: E2eConfig,
}

impl E2eHarness {
    pub fn new() -> Self {
        let config = E2eConfig::from_env();
        let backend = BackendClient::new(config.api_base.clone());
        let keycloak = KeycloakAdmin::new(&config);
        Self {
            backend,
            keycloak,
            config,
        }
    }

    pub fn with_config(config: E2eConfig) -> Self {
        let backend = BackendClient::new(config.api_base.clone());
        let keycloak = KeycloakAdmin::new(&config);
        Self {
            backend,
            keycloak,
            config,
        }
    }

    pub async fn register_verified(
        &self,
        email: &str,
        username: &str,
        password: &str,
    ) -> Result<(Session, Value), HarnessError> {
        let reg = RegisterRequest {
            email: email.into(),
            username: username.into(),
            password: password.into(),
            country: "US".into(),
            accept_terms: true,
        };
        let reg_body = match self.backend.register(&reg).await {
            Ok(body) => body,
            Err(crate::client::ApiError::Status { status: 409, .. }) => Value::Null,
            Err(e) => return Err(e.into()),
        };
        self.keycloak.wait_until_visible(email, 20).await?;
        self.keycloak.verify_email(email).await?;
        let session = self.login(email, password).await?;
        Ok((session, reg_body))
    }

    pub async fn login(&self, identifier: &str, password: &str) -> Result<Session, HarnessError> {
        let req = LoginRequest {
            identifier: identifier.into(),
            password: password.into(),
        };
        let LoginResponse {
            access_token,
            refresh_token,
            user,
            ..
        } = self.backend.login(&req).await?;
        Ok(Session {
            access_token,
            refresh_token,
            user,
        })
    }

    /// Runs db-user-bootstrap.sh: grants an active e2e-developer subscription and
    /// marks the wallet KYC-verified (mirrors billing + Didit webhook side effects).
    pub async fn db_bootstrap(&self, user_id: &str) -> Result<(), HarnessError> {
        let script = format!("{}/db-user-bootstrap.sh", self.config.scripts_dir);
        let pg_bin = "/Applications/Postgres.app/Contents/Versions/latest/bin";
        let output = tokio::process::Command::new(&script)
            .arg(user_id)
            .env(
                "PATH",
                format!("{pg_bin}:{}", std::env::var("PATH").unwrap_or_default()),
            )
            .env("PGPASSWORD", "MasterDBPassword123")
            .output()
            .await?;
        if !output.status.success() {
            return Err(HarnessError::Command {
                cmd: format!("{script} {user_id}"),
                status: output.status.code().unwrap_or(-1),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            });
        }
        Ok(())
    }

    /// Runs a scalar psql query against the e2e database (used to fetch seeded
    /// master-data ids whose UUIDs are random per database). Returns the trimmed
    /// first value, or an empty string when no row matched.
    pub async fn db_scalar(&self, sql: &str) -> Result<String, HarnessError> {
        let pg_bin = "/Applications/Postgres.app/Contents/Versions/latest/bin";
        let output = tokio::process::Command::new(format!("{pg_bin}/psql"))
            .args([
                "-h",
                "localhost",
                "-p",
                "5434",
                "-U",
                "postgres",
                "-d",
                "musterbox_e2e",
                "-tA",
                "-c",
                sql,
            ])
            .env("PGPASSWORD", "MasterDBPassword123")
            .output()
            .await?;
        if !output.status.success() {
            return Err(HarnessError::Command {
                cmd: format!("psql {sql}"),
                status: output.status.code().unwrap_or(-1),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            });
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    /// Binds the shared e2e-user Solana keypair pubkey as this user's wallet.
    /// Any previous owner of the pubkey is released first so tests are idempotent
    /// across runs in the isolated database.
    pub async fn register_wallet_pubkey(&self, session: &Session) -> Result<Value, HarnessError> {
        let sql = format!(
            "DELETE FROM user_wallets WHERE public_key = '{}'; DELETE FROM user_crypto_deposit_addresses WHERE address = '{}';",
            self.config.solana_user_pubkey, self.config.solana_user_pubkey
        );
        self.db_scalar(&sql).await?;
        Ok(self
            .backend
            .post_authed(
                &session.access_token,
                "/wallet/public-key",
                json!({ "publicKey": self.config.solana_user_pubkey }),
            )
            .await?)
    }

    /// Polls Mailpit for the latest verification email addressed to `email` and
    /// extracts the 6-digit OTP code from its snippet.
    pub async fn mailpit_wait_for_otp(
        &self,
        email: &str,
        attempts: u32,
    ) -> Result<String, HarnessError> {
        let client = reqwest::Client::new();
        let url = format!(
            "{}/messages?search=to:{}&limit=1",
            self.config.mailpit_base, email
        );
        for _ in 0..attempts {
            let resp = client.get(&url).send().await?;
            let body: Value = resp.json().await.unwrap_or(Value::Null);
            if let Some(msgs) = body.get("messages").and_then(|m| m.as_array()) {
                if let Some(msg) = msgs.first() {
                    let snippet = msg.get("Snippet").and_then(|s| s.as_str()).unwrap_or("");
                    if let Some(code) = extract_six_digit_code(snippet) {
                        return Ok(code);
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(750)).await;
        }
        Err(HarnessError::OtpNotFound {
            email: email.into(),
            attempts,
        })
    }

    /// Full PIN setup: request an OTP (emailed via Mailpit), set the PIN, verify.
    pub async fn wallet_set_pin(
        &self,
        session: &Session,
        email: &str,
        pin: &str,
    ) -> Result<(), HarnessError> {
        let otp_resp = self
            .backend
            .post_authed(&session.access_token, "/wallet/withdrawal/otp", json!({}))
            .await?;
        let reference = otp_resp["reference"]
            .as_str()
            .ok_or_else(|| HarnessError::MissingField {
                field: "reference",
                body: otp_resp.to_string(),
            })?
            .to_owned();
        let code = self.mailpit_wait_for_otp(email, 20).await?;
        self.backend
            .post_authed(
                &session.access_token,
                "/wallet/pin/set",
                json!({ "otpReference": reference, "otpCode": code, "pin": pin }),
            )
            .await?;
        let verified = self
            .backend
            .post_authed(
                &session.access_token,
                "/wallet/pin/verify",
                json!({ "pin": pin }),
            )
            .await?;
        if verified["valid"].as_bool() != Some(true) {
            return Err(HarnessError::Mismatch {
                expected: "pin valid".into(),
                actual: verified.to_string(),
            });
        }
        Ok(())
    }

    /// Signs a backend-issued unsigned withdrawal transaction with the shared
    /// e2e-user keypair via scripts/e2e/sign-withdrawal.mjs (uses the backend's
    /// @solana/web3.js). Returns base64 of the partially-signed tx.
    pub async fn sign_unsigned_tx(&self, unsigned_tx_base64: &str) -> Result<String, HarnessError> {
        let signer = format!("{}/sign-withdrawal.mjs", self.config.scripts_dir);
        let output = tokio::process::Command::new("node")
            .arg(&signer)
            .arg(unsigned_tx_base64)
            .arg(&self.config.solana_user_keypair)
            .env("SOLANA_WEB3_PATH", &self.config.solana_web3_path)
            .output()
            .await?;
        if !output.status.success() {
            return Err(HarnessError::Command {
                cmd: format!("node {signer}"),
                status: output.status.code().unwrap_or(-1),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            });
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }
}

fn extract_six_digit_code(haystack: &str) -> Option<String> {
    let bytes = haystack.as_bytes();
    let mut i = 0;
    while i + 6 <= bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let run = i - start;
            let prev_not_digit = start == 0 || !bytes[start - 1].is_ascii_digit();
            let next_not_digit = i >= bytes.len() || !bytes[i].is_ascii_digit();
            if run == 6 && prev_not_digit && next_not_digit {
                return Some(haystack[start..i].to_owned());
            }
        } else {
            i += 1;
        }
    }
    None
}

impl Default for E2eHarness {
    fn default() -> Self {
        Self::new()
    }
}
