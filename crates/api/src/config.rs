use std::env;

pub struct Config {
    pub mongo_uri: String,
    pub port: u16,
    pub allowed_origins: Vec<String>,
    pub admin_token: Option<String>,
    pub gemini_key: Option<String>,
    pub gemini_model: String,
}

impl Config {
    pub fn from_env() -> Result<Config, String> {
        Ok(Config {
            mongo_uri: var("MONGO_URI").ok_or("MONGO_URI is not set")?,
            port: match var("PORT") {
                Some(p) => p.parse().map_err(|_| format!("PORT is not a port number: {p}"))?,
                None => 8000,
            },
            allowed_origins: var("ALLOWED_ORIGINS")
                .unwrap_or_else(|| "https://notashock.github.io,http://localhost:8080".into())
                .split(',')
                .map(|o| o.trim().trim_end_matches('/').to_owned())
                .filter(|o| !o.is_empty())
                .collect(),
            admin_token: var("ADMIN_TOKEN"),
            gemini_key: var("GEMINI_API_KEY"),
            gemini_model: var("GEMINI_MODEL").unwrap_or_else(|| "gemini-3.6-flash".into()),
        })
    }
}

fn var(name: &str) -> Option<String> {
    env::var(name).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}
