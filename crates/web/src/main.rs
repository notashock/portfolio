mod app;
mod chat;
mod greeting;
mod library;
mod markdown;
mod pages;

fn main() {
    leptos::mount::mount_to_body(app::App);
    // The app is on screen, so the static first paint can go.
    if let Some(boot) = leptos::prelude::document().get_element_by_id("boot") {
        boot.remove();
    }
}

/// Where the API lives. Set PORTFOLIO_API_URL at build time to point elsewhere.
pub const API: &str = match option_env!("PORTFOLIO_API_URL") {
    Some(url) if !url.is_empty() => url,
    _ => "https://portfolio-oxcr.onrender.com",
};

/// The path the site is served under. Matches `public_url` in Trunk.toml.
pub const BASE: &str = "/portfolio";

pub fn path(to: &str) -> String {
    format!("{BASE}{to}")
}

/// Browser storage, or None where it is blocked.
pub fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}
