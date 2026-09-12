use musterbox_config::Environment;

use crate::error::TransportError;

pub trait EndpointResolver: Send + Sync {
    fn resolve_control_plane_url(&self, path: &str) -> Result<String, TransportError>;
    fn environment(&self) -> Environment;
    /// Return the control-plane base URL (no trailing slash, path components
    /// stripped). Used to derive service-specific base URLs such as the
    /// authentication API endpoint.
    fn control_plane_base_url(&self) -> String;
}

#[derive(Debug, Clone)]
pub struct DefaultEndpointResolver {
    environment: Environment,
    base_url: String,
    custom_overrides: Vec<(String, String)>,
}

impl DefaultEndpointResolver {
    pub fn new(environment: Environment) -> Self {
        let base_url = default_base_url(&environment);
        Self {
            environment,
            base_url,
            custom_overrides: Vec::new(),
        }
    }

    pub fn with_base_url(environment: Environment, base_url: String) -> Self {
        Self {
            environment,
            base_url,
            custom_overrides: Vec::new(),
        }
    }

    pub fn with_override(mut self, path_prefix: &str, url: &str) -> Self {
        self.custom_overrides
            .push((path_prefix.to_string(), url.to_string()));
        self
    }

    fn resolve_override(&self, path: &str) -> Option<String> {
        for (prefix, url) in &self.custom_overrides {
            if path.starts_with(prefix) {
                let remaining = path.strip_prefix(prefix).unwrap_or("");
                return Some(format!("{}{}", url.trim_end_matches('/'), remaining));
            }
        }
        None
    }
}

impl EndpointResolver for DefaultEndpointResolver {
    fn resolve_control_plane_url(&self, path: &str) -> Result<String, TransportError> {
        if let Some(url) = self.resolve_override(path) {
            return Ok(url);
        }

        let clean_path = path.trim_start_matches('/');
        let url = format!("{}/{}", self.base_url.trim_end_matches('/'), clean_path);
        Ok(url)
    }

    fn environment(&self) -> Environment {
        self.environment
    }

    fn control_plane_base_url(&self) -> String {
        self.base_url.trim_end_matches('/').to_string()
    }
}

fn default_base_url(environment: &Environment) -> String {
    match environment {
        Environment::Local => "http://localhost:8081".to_string(),
        Environment::Sandbox => "https://sandbox-api.musterbox.dev".to_string(),
        Environment::Staging => "https://staging-api.musterbox.dev".to_string(),
        Environment::Production => "https://api.musterbox.com".to_string(),
    }
}

impl std::fmt::Display for DefaultEndpointResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let redacted = crate::redact::redact_url(&self.base_url);
        write!(f, "DefaultEndpointResolver({})", redacted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_local() {
        let r = DefaultEndpointResolver::new(Environment::Local);
        assert_eq!(
            r.resolve_control_plane_url("/health").unwrap(),
            "http://localhost:8081/health"
        );
    }

    #[test]
    fn resolves_sandbox() {
        let r = DefaultEndpointResolver::new(Environment::Sandbox);
        assert_eq!(
            r.resolve_control_plane_url("v1/session").unwrap(),
            "https://sandbox-api.musterbox.dev/v1/session"
        );
    }

    #[test]
    fn strips_leading_slash() {
        let r = DefaultEndpointResolver::new(Environment::Local);
        assert_eq!(
            r.resolve_control_plane_url("//health").unwrap(),
            "http://localhost:8081/health"
        );
    }

    #[test]
    fn custom_override() {
        let r = DefaultEndpointResolver::new(Environment::Sandbox)
            .with_override("/v1/health", "http://localhost:9000");
        assert_eq!(
            r.resolve_control_plane_url("/v1/health/ping").unwrap(),
            "http://localhost:9000/ping"
        );
    }

    #[test]
    fn environment_roundtrip() {
        let r = DefaultEndpointResolver::new(Environment::Staging);
        assert_eq!(r.environment(), Environment::Staging);
    }

    #[test]
    fn base_url_returns_trimmed() {
        let r =
            DefaultEndpointResolver::with_base_url(Environment::Sandbox, "https://x.dev/".into());
        assert_eq!(r.control_plane_base_url(), "https://x.dev");
    }
}
