use leptos::prelude::*;
use leptos_meta::provide_meta_context;
use leptos_router::{
    components::{Route, Router, Routes},
    hooks::use_location,
    path,
};
use portfolio_shared::Kind;

use crate::{BASE, chat, library::Library, pages, path, storage};

const NAV: [(&str, &str); 5] = [
    ("/projects", "Projects"),
    ("/skills", "Skills"),
    ("/experience", "Experience"),
    ("/about", "About"),
    ("/contact", "Contact"),
];

pub const EMAIL: &str = "ashubavireddy2015@gmail.com";
pub const GITHUB: &str = "https://github.com/notashock";
pub const LINKEDIN: &str = "https://www.linkedin.com/in/ashok-babu-bavireddy-346846258/";

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    provide_context(Library::new());
    provide_context(chat::Conversation::new());

    view! {
        <Router base=BASE>
            <Shell />
        </Router>
    }
}

#[component]
fn Shell() -> impl IntoView {
    let location = use_location();
    // The path inside the site, such as "/projects".
    let here = Memo::new(move |_| {
        let p = location.pathname.get();
        let p = p.strip_prefix(BASE).unwrap_or(&p).trim_end_matches('/').to_owned();
        if p.is_empty() { "/".to_owned() } else { p }
    });

    // After a page change, start at the top and move keyboard and screen reader
    // focus to the new content. Not on first load, where the browser does it.
    let main = NodeRef::<leptos::html::Main>::new();
    Effect::new(move |before: Option<String>| {
        let now = here.get();
        if before.is_some_and(|b| b != now) {
            window().scroll_to_with_x_and_y(0.0, 0.0);
            if let Some(main) = main.get_untracked() {
                main.focus().ok();
            }
        }
        now
    });

    let current = move |to: &'static str| {
        move || {
            let h = here.get();
            let within =
                h == to || h.strip_prefix("/details").is_some_and(|d| d.starts_with(&format!("{to}/")));
            within.then_some("page")
        }
    };
    let links = move || {
        NAV.map(|(to, name)| view! { <a href=path(to) aria-current=current(to)>{name}</a> }).collect_view()
    };
    let chatting = move || here.get() == "/chat";

    view! {
        <a class="skip" href="#main">"Skip to content"</a>
        <header class="bar">
            <a class="brand" href=path("/")>"Ashok Babu Bavireddy"</a>
            <nav class="nav-top" aria-label="Main">{links}</nav>
            <a class="ask" href=path("/chat") aria-current=current("/chat")>"Ask"</a>
            <ThemeToggle />
        </header>

        <main id="main" node_ref=main tabindex="-1" class:chatting=chatting>
            <Routes fallback=pages::NotFound>
                <Route path=path!("/") view=pages::Home />
                <Route path=path!("/projects") view=pages::Projects />
                <Route path=path!("/skills") view=pages::Skills />
                <Route path=path!("/experience") view=pages::Experience />
                <Route path=path!("/details/:kind/:id") view=pages::Details />
                <Route path=path!("/about") view=pages::About />
                <Route path=path!("/contact") view=pages::Contact />
                <Route path=path!("/chat") view=chat::ChatPage />
            </Routes>
        </main>

        <Show when=move || !chatting()>
            <footer>
                <div class="wrap foot">
                    <p>"© " {js_sys::Date::new_0().get_full_year()} " Ashok Babu Bavireddy. Built with Rust."</p>
                    <p class="foot-links">
                        <a href=GITHUB>"GitHub"</a>
                        <a href=LINKEDIN>"LinkedIn"</a>
                        <a href=format!("mailto:{EMAIL}")>"Email"</a>
                    </p>
                </div>
            </footer>
        </Show>

        <nav class="nav-bottom" aria-label="Main">{links}</nav>
    }
}

#[component]
fn ThemeToggle() -> impl IntoView {
    let root = document().document_element();
    let start = root.as_ref().and_then(|r| r.get_attribute("data-theme"));
    let dark = RwSignal::new(start.as_deref() == Some("dark"));
    let flip = move |_| {
        dark.update(|d| *d = !*d);
        let theme = if dark.get_untracked() { "dark" } else { "light" };
        if let Some(root) = &root {
            root.set_attribute("data-theme", theme).ok();
        }
        if let Some(s) = storage() {
            s.set_item("theme", theme).ok();
        }
    };
    view! {
        <button
            class="theme"
            on:click=flip
            aria-label=move || if dark.get() { "Use light theme" } else { "Use dark theme" }
        >
            <svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor" aria-hidden="true">
                <Show
                    when=move || dark.get()
                    fallback=|| view! { <path d="M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5z" /> }
                >
                    <circle cx="12" cy="12" r="5" />
                    <path
                        d="M12 1v3M12 20v3M1 12h3M20 12h3M4.2 4.2l2.1 2.1M17.7 17.7l2.1 2.1M19.8 4.2l-2.1 2.1M6.3 17.7l-2.1 2.1"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                    />
                </Show>
            </svg>
        </button>
    }
}

pub fn details_path(kind: Kind, id: &str) -> String {
    path(&format!("/details/{}/{id}", kind.slug()))
}
