use std::time::Duration;

use leptos::prelude::*;

struct Hello {
    text: &'static str,
    code: &'static str,
    language: &'static str,
    /// Shrinks long words so that every greeting fits the same space.
    fit: f32,
}

const fn hello(text: &'static str, code: &'static str, language: &'static str, fit: f32) -> Hello {
    Hello { text, code, language, fit }
}

/// Telugu comes first: it is where the greeting starts and where it settles.
const HELLOS: [Hello; 8] = [
    hello("నమస్తే", "te", "Telugu", 1.0),
    hello("வணக்கம்", "ta", "Tamil", 0.58),
    hello("ನಮಸ್ಕಾರ", "kn", "Kannada", 0.8),
    hello("नमस्ते", "hi", "Hindi", 1.0),
    hello("നമസ്കാരം", "ml", "Malayalam", 0.55),
    hello("こんにちは", "ja", "Japanese", 0.56),
    hello("안녕하세요", "ko", "Korean", 0.58),
    hello("Hello", "en", "English", 1.0),
];

/// A greeting that goes once through the languages, settles on Telugu, and
/// then changes only when it is pressed.
#[component]
pub fn Greeting() -> impl IntoView {
    let index = RwSignal::new(0usize);
    let touring = RwSignal::new(!prefers_less_motion());

    let timer = set_interval_with_handle(
        move || {
            if touring.get_untracked() {
                index.update(|i| *i = (*i + 1) % HELLOS.len());
                if index.get_untracked() == 0 {
                    touring.set(false);
                }
            }
        },
        Duration::from_millis(1800),
    )
    .ok();
    on_cleanup(move || {
        if let Some(t) = timer {
            t.clear();
        }
    });

    let next = move |_| {
        touring.set(false);
        index.update(|i| *i = (*i + 1) % HELLOS.len());
    };
    let now = move || &HELLOS[index.get()];

    view! {
        <button class="greeting" on:click=next title="Next language" style=move || format!("--fit: {}", now().fit)>
            <span lang=move || now().code>{move || now().text}</span>
            <small>{move || now().language}</small>
        </button>
    }
}

fn prefers_less_motion() -> bool {
    window().match_media("(prefers-reduced-motion: reduce)").ok().flatten().is_some_and(|m| m.matches())
}
