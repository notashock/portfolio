//! Loads projects, skills and experience, and keeps a copy in the browser.
//!
//! The API runs on a free host that sleeps when idle. So a returning visitor
//! sees the saved copy at once while a fresh one loads, and a first-time
//! visitor's request is retried while the server wakes up.

use gloo_net::http::Request;
use gloo_timers::future::TimeoutFuture;
use leptos::{prelude::*, task::spawn_local};
use portfolio_shared::{Entry, Kind};

use crate::{API, storage};

/// Pauses between tries, in milliseconds: about a minute in total.
const PAUSES: [u32; 6] = [2_000, 4_000, 8_000, 12_000, 15_000, 20_000];

#[derive(Clone, Debug, PartialEq)]
pub enum Shelf {
    Loading,
    Ready(Vec<Entry>),
    Failed,
}

#[derive(Clone, Copy)]
struct Slot {
    shelf: RwSignal<Shelf>,
    asked: StoredValue<bool>,
}

#[derive(Clone, Copy)]
pub struct Library([Slot; 3]);

impl Library {
    pub fn new() -> Self {
        Library(
            Kind::ALL.map(|_| Slot { shelf: RwSignal::new(Shelf::Loading), asked: StoredValue::new(false) }),
        )
    }

    /// The entries of one kind. The first call starts the download.
    pub fn open(&self, kind: Kind) -> ReadSignal<Shelf> {
        let slot = self.slot(kind);
        if !slot.asked.get_value() {
            slot.asked.set_value(true);
            if let Some(saved) = load(kind) {
                slot.shelf.set(Shelf::Ready(saved));
            }
            fetch(kind, slot.shelf);
        }
        slot.shelf.read_only()
    }

    pub fn retry(&self, kind: Kind) {
        let slot = self.slot(kind);
        slot.shelf.set(Shelf::Loading);
        fetch(kind, slot.shelf);
    }

    fn slot(&self, kind: Kind) -> Slot {
        self.0[Kind::ALL.iter().position(|k| *k == kind).unwrap_or_default()]
    }
}

fn fetch(kind: Kind, shelf: RwSignal<Shelf>) {
    spawn_local(async move {
        let mut pauses = PAUSES.iter();
        loop {
            if let Some(entries) = request(kind).await {
                save(kind, &entries);
                shelf.set(Shelf::Ready(entries));
                return;
            }
            match pauses.next() {
                Some(ms) => TimeoutFuture::new(*ms).await,
                None => break,
            }
        }
        // A saved copy is better than an error.
        if shelf.with_untracked(|s| *s == Shelf::Loading) {
            shelf.set(Shelf::Failed);
        }
    });
}

async fn request(kind: Kind) -> Option<Vec<Entry>> {
    let reply = Request::get(&format!("{API}/{}", kind.slug())).send().await.ok()?;
    if !reply.ok() {
        return None;
    }
    reply.json().await.ok()
}

fn key(kind: Kind) -> String {
    format!("portfolio:{}", kind.slug())
}

fn load(kind: Kind) -> Option<Vec<Entry>> {
    let json = storage()?.get_item(&key(kind)).ok()??;
    serde_json::from_str(&json).ok()
}

fn save(kind: Kind, entries: &[Entry]) {
    if let (Some(s), Ok(json)) = (storage(), serde_json::to_string(entries)) {
        s.set_item(&key(kind), &json).ok();
    }
}
