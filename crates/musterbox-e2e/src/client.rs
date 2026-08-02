use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("api returned HTTP {status} for {path}: {body}")]
    Status {
        status: u16,
        path: String,
        body: String,
    },
}

#[derive(Debug, Serialize)]
pub struct RegisterRequest {
    pub email: String,
    pub username: String,
    pub password: String,
    pub country: String,
    pub accept_terms: bool,
}

#[derive(Debug, Serialize)]
pub struct LoginRequest {
    pub identifier: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub user: Value,
    #[serde(default)]
    pub requires_otp: bool,
    #[serde(default)]
    pub message: Option<String>,
}

pub struct BackendClient {
    http: reqwest::Client,
    base: String,
}

impl BackendClient {
    pub fn new(base: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            base,
        }
    }

    pub async fn register(&self, req: &RegisterRequest) -> Result<Value, ApiError> {
        let path = "/user/register";
        let resp = self
            .http
            .post(format!("{}{}", self.base, path))
            .json(req)
            .send()
            .await?;
        let status = resp.status();
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        if status.is_success() {
            Ok(body)
        } else {
            Err(ApiError::Status {
                status: status.as_u16(),
                path: path.into(),
                body: body.to_string(),
            })
        }
    }

    pub async fn login(&self, req: &LoginRequest) -> Result<LoginResponse, ApiError> {
        let path = "/user/login";
        let resp = self
            .http
            .post(format!("{}{}", self.base, path))
            .header("User-Agent", "musterbox-e2e")
            .json(req)
            .send()
            .await?;
        let status = resp.status();
        let body: Value = resp.json().await.unwrap_or(Value::Null);
        if status.is_success() {
            serde_json::from_value(body).map_err(|e| ApiError::Status {
                status: status.as_u16(),
                path: path.into(),
                body: e.to_string(),
            })
        } else {
            Err(ApiError::Status {
                status: status.as_u16(),
                path: path.into(),
                body: body.to_string(),
            })
        }
    }

    pub async fn post_authed(
        &self,
        token: &str,
        path: &str,
        body: Value,
    ) -> Result<Value, ApiError> {
        let resp = self
            .http
            .post(format!("{}{}", self.base, path))
            .bearer_auth(token)
            .json(&body)
            .send()
            .await?;
        let status = resp.status();
        let out: Value = resp.json().await.unwrap_or(Value::Null);
        if status.is_success() {
            Ok(out)
        } else {
            Err(ApiError::Status {
                status: status.as_u16(),
                path: path.into(),
                body: out.to_string(),
            })
        }
    }

    pub async fn get_authed(&self, token: &str, path: &str) -> Result<Value, ApiError> {
        let resp = self
            .http
            .get(format!("{}{}", self.base, path))
            .bearer_auth(token)
            .send()
            .await?;
        let status = resp.status();
        let out: Value = resp.json().await.unwrap_or(Value::Null);
        if status.is_success() {
            Ok(out)
        } else {
            Err(ApiError::Status {
                status: status.as_u16(),
                path: path.into(),
                body: out.to_string(),
            })
        }
    }

    pub async fn patch_authed(
        &self,
        token: &str,
        path: &str,
        body: Value,
    ) -> Result<Value, ApiError> {
        let resp = self
            .http
            .patch(format!("{}{}", self.base, path))
            .bearer_auth(token)
            .json(&body)
            .send()
            .await?;
        let status = resp.status();
        let out: Value = resp.json().await.unwrap_or(Value::Null);
        if status.is_success() {
            Ok(out)
        } else {
            Err(ApiError::Status {
                status: status.as_u16(),
                path: path.into(),
                body: out.to_string(),
            })
        }
    }
}
