use uuid::Uuid;

pub const PASSWORD: &str = "Str0ng!Pass#2026";

pub fn unique_email(prefix: &str) -> String {
    let n = Uuid::new_v4().simple().to_string();
    format!("{prefix}.{n}@musterbox.dev")
}

pub fn unique_username(prefix: &str) -> String {
    let n = Uuid::new_v4().simple().to_string();
    format!("{prefix}{}", &n[..8])
}
