#[derive(Debug, Clone)]
pub struct E2eConfig {
    pub api_base: String,
    pub keycloak_base: String,
    pub realm: String,
    pub admin_user: String,
    pub admin_pass: String,
    pub keycloak_client: String,
    pub keycloak_secret: String,
    pub mailpit_base: String,
    pub scripts_dir: String,
    pub solana_web3_path: String,
    pub solana_user_keypair: String,
    pub solana_user_pubkey: String,
}

impl Default for E2eConfig {
    fn default() -> Self {
        let base_dir = "/Users/mac/App_Projects/Musterbox_Server/backend/scripts/e2e".to_string();
        Self {
            api_base: "http://localhost:4100/api/v1".into(),
            keycloak_base: "http://localhost:8081/auth".into(),
            realm: "MusterBox".into(),
            admin_user: "admin".into(),
            admin_pass: "AdminPassword123".into(),
            keycloak_client: "musterbox-backend".into(),
            keycloak_secret: "musterbox-e2e-backend-secret".into(),
            mailpit_base: "http://localhost:8025/api/v1".into(),
            scripts_dir: base_dir.clone(),
            solana_web3_path: format!("{base_dir}/../../node_modules/@solana/web3.js"),
            solana_user_keypair: format!("{base_dir}/solana/keys/e2e-user.json"),
            solana_user_pubkey: "AJm6T28fUpUMgaGud3WFgDCDj2gxoSRdtz1AtPbZEiEL".into(),
        }
    }
}

impl E2eConfig {
    pub fn from_env() -> Self {
        let base = Self::default();
        Self {
            api_base: std::env::var("MB_E2E_API_BASE").unwrap_or(base.api_base),
            keycloak_base: std::env::var("MB_E2E_KEYCLOAK_BASE").unwrap_or(base.keycloak_base),
            realm: std::env::var("MB_E2E_REALM").unwrap_or(base.realm),
            admin_user: std::env::var("MB_E2E_ADMIN_USER").unwrap_or(base.admin_user),
            admin_pass: std::env::var("MB_E2E_ADMIN_PASS").unwrap_or(base.admin_pass),
            keycloak_client: std::env::var("MB_E2E_KEYCLOAK_CLIENT")
                .unwrap_or(base.keycloak_client),
            keycloak_secret: std::env::var("MB_E2E_KEYCLOAK_SECRET")
                .unwrap_or(base.keycloak_secret),
            mailpit_base: std::env::var("MB_E2E_MAILPIT_BASE").unwrap_or(base.mailpit_base),
            scripts_dir: std::env::var("MB_E2E_SCRIPTS_DIR").unwrap_or(base.scripts_dir),
            solana_web3_path: std::env::var("MB_E2E_SOLANA_WEB3_PATH")
                .unwrap_or(base.solana_web3_path),
            solana_user_keypair: std::env::var("MB_E2E_SOLANA_USER_KEYPAIR")
                .unwrap_or(base.solana_user_keypair),
            solana_user_pubkey: std::env::var("MB_E2E_SOLANA_USER_PUBKEY")
                .unwrap_or(base.solana_user_pubkey),
        }
    }
}
