//! The router's records, kept in memory: a store over the app's own one.
//! An object whose place says `- from: GET /api/live cards` is filled from
//! the router's server (wickd); the refresher (refresher.rs) asks it every
//! two seconds and puts each answer here, in `RouterCache`. Every other
//! document (the preferences, the themes, the page) is the app's own, kept
//! by the store underneath, as before.
//!
//! What a tool asks the router to do is not done here: it is written as
//! `router/ask` and waits in the cache's outbox until the refresher sends
//! it. So a tool stays a plain call on a store, the same on every target,
//! and the state at any moment is the cache: what the router said last,
//! when, what it refused, and what waits to be sent.

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::{Map, Value, json};
use skeleton_core::router::{self, Source};
use skeleton_core::ui::{PLACES, Place};

use super::{Found, Store};

/// The name a tool writes an ask for the router as.
pub const ASK: &str = "router/ask";

/// The name the router's link is read as: which router, and how it stands.
pub const LINK: &str = "router/link";

/// What the app holds of the router: one named place, read whole.
#[derive(Clone, Debug, Default, Serialize)]
pub struct RouterCache {
    /// The router read, e.g. "http://127.0.0.1:8088"; `None`: none, so the
    /// pages show what ships in `ui/data` (the demo).
    pub address: Option<String>,
    /// The router's last answer to each route, by route.
    pub answers: BTreeMap<String, Value>,
    /// When the last answer came, in the router's own words ("10:41:03 UTC").
    pub read_at: Option<String>,
    /// Why the last reading or ask did not go through; `None` when it did.
    pub trouble: Option<String>,
    /// What the router said to the last ask.
    pub said: Option<String>,
    /// Asks waiting to be sent, oldest first.
    pub outbox: Vec<Ask>,
    /// How many minutes this machine's clock is ahead of UTC, read once at
    /// start (`clock::offset`): the router's times are shown in it.
    pub offset: i32,
}

/// One thing asked of the router: a route it takes a POST on, and the
/// JSON sent with it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Ask {
    pub route: String,
    pub body: Value,
}

/// The app's own store, with the router's places over it.
pub struct Remote<'a> {
    pub own: &'a dyn Store,
    pub router: &'a Mutex<RouterCache>,
}

impl RouterCache {
    /// The routes the places are filled from, each once.
    pub fn routes() -> Vec<String> {
        let mut routes: Vec<String> = PLACES.iter().filter_map(|place| Source::read(place.from?).ok()).map(|source| source.route).collect();
        routes.dedup();
        routes.sort();
        routes.dedup();
        routes
    }

    /// The records of `place` from the router's last answer, as a kept
    /// document holds them; `None` when the place is not the router's, or
    /// no answer has come yet. A record that ships with the app and is not
    /// in the answer is kept as one that says nothing, which removes it:
    /// the demo's records never show beside the router's.
    fn document(&self, place: &Place) -> Option<Result<Value, String>> {
        let source = Source::read(place.from?).ok()?;
        let answer = self.answers.get(&source.route)?;
        let records = source.part_of(answer).and_then(|part| router::records(place.name, part, self.offset));
        Some(records.map(|records| {
            let mut tree = Map::new();
            for record in records {
                let values: Map<String, Value> = record.values.into_iter().map(|(name, words)| (name, Value::from(words))).collect();
                tree.insert(record.id, Value::Object(values));
            }
            for id in place.shipped_ids() {
                tree.entry(id.to_string()).or_insert_with(|| json!({}));
            }
            Value::Object(tree)
        }))
    }

    /// How the link stands, as the live object `link` shows it.
    pub fn link(&self) -> Value {
        let state = match (&self.address, &self.trouble, &self.read_at) {
            (None, _, _) => "not connected: the pages show the demo".to_string(),
            (Some(_), Some(_), _) => "the last reading did not come through".to_string(),
            (Some(_), None, Some(at)) => format!("read at {}", router::local_time(at, self.offset)),
            (Some(_), None, None) => "reading...".to_string(),
        };
        json!({ "address": self.address, "state": state, "trouble": self.trouble, "said": self.said })
    }
}

/// The place a document name keeps the records of: `data/tiles` is `tiles`.
fn place_of(name: &str) -> Option<&'static Place> {
    Place::named(name.strip_prefix("data/")?).ok()
}

impl Store for Remote<'_> {
    fn read(&self, name: &str) -> Option<Found> {
        let cache = lock(self.router);
        if name == LINK {
            return Some(Found { tree: cache.link(), notes: Vec::new(), format: None });
        }
        if cache.address.is_some() {
            if let Some(document) = place_of(name).and_then(|place| cache.document(place)) {
                return Some(match document {
                    Ok(tree) => Found { tree, notes: Vec::new(), format: None },
                    // What the app showed before stays; the note says why.
                    Err(problem) => Found { tree: Value::Null, notes: vec![problem], format: None },
                });
            }
        }
        drop(cache);
        self.own.read(name)
    }

    fn write(&self, name: &str, format: Option<&str>, tree: &Value, defaults: &Value) -> Result<(), String> {
        if name == ASK {
            return ask(&mut lock(self.router), tree);
        }
        if let Some(place) = place_of(name).filter(|place| place.from.is_some()) {
            return Err(format!("{}: the router keeps these; change them on the router", place.name));
        }
        self.own.write(name, format, tree, defaults)
    }

    fn names(&self, folder: &str) -> Vec<String> {
        self.own.names(folder)
    }

    fn read_bytes(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        self.own.read_bytes(name)
    }

    fn write_bytes(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.own.write_bytes(name, bytes)
    }

    fn remove_bytes(&self, name: &str) -> Result<(), String> {
        self.own.remove_bytes(name)
    }

    fn files(&self, folder: &str) -> Vec<String> {
        self.own.files(folder)
    }
}

/// Put an ask last in the outbox: `{ "route": "/api/keep", "body": {} }`.
/// Refused when no router is read (the demo has none), or the route is not
/// one of the router's own.
fn ask(cache: &mut RouterCache, tree: &Value) -> Result<(), String> {
    if cache.address.is_none() {
        return Err("No router is connected, so nothing is asked of one: these pages show the demo.".to_string());
    }
    let route =
        tree.get("route").and_then(Value::as_str).filter(|route| route.starts_with("/api/")).ok_or("an ask names a route under /api/")?;
    cache.outbox.push(Ask { route: route.to_string(), body: tree.get("body").cloned().unwrap_or_else(|| json!({})) });
    Ok(())
}

/// The cache, even when a thread holding it once panicked: what it holds is
/// plain data, whole after each change.
pub fn lock(router: &Mutex<RouterCache>) -> std::sync::MutexGuard<'_, RouterCache> {
    router.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use crate::store::Sqlite;
    use skeleton_core::{Document, Records};

    fn connected(answer: Value) -> Mutex<RouterCache> {
        let mut cache = RouterCache { address: Some("http://127.0.0.1:8088".to_string()), ..RouterCache::default() };
        cache.answers.insert("/api/live".to_string(), answer);
        Mutex::new(cache)
    }

    #[test]
    fn the_routers_answer_replaces_the_demo() {
        let own = Sqlite::in_memory();
        let router = connected(
            json!({ "verdict": { "lit": "on", "line": "Internet OK", "parts": [] }, "cards": [{ "tile": "ping", "lit": "on", "line": "12 ms" }] }),
        );
        let remote = Remote { own: &own, router: &router };
        let tiles = Records::from_tree(remote.read("data/tiles").unwrap().tree);
        let shown: Vec<&str> = tiles.records.iter().filter(|record| !record.values.is_empty()).map(|record| record.id.as_str()).collect();
        assert_eq!(shown, ["ping"]);
        // Each shipped tile is kept as one that says nothing: removed.
        assert!(tiles.records.iter().any(|record| record.id == "tile-01-way-in" && record.values.is_empty()));
        // Not connected: the app's own store, so the demo.
        lock(&router).address = None;
        assert!(remote.read("data/tiles").is_none());
    }

    #[test]
    fn an_answer_of_the_wrong_shape_is_a_note() {
        let own = Sqlite::in_memory();
        let router = connected(json!({ "cards": "not a list" }));
        let remote = Remote { own: &own, router: &router };
        assert_eq!(remote.read("data/tiles").unwrap().notes, ["tiles: the router's answer is not a list"]);
    }

    #[test]
    fn an_ask_waits_in_the_outbox_and_the_routers_places_are_not_written() {
        let own = Sqlite::in_memory();
        let router = Mutex::new(RouterCache::default());
        let remote = Remote { own: &own, router: &router };
        let keep = json!({ "route": "/api/keep", "body": {} });
        assert!(remote.write(ASK, None, &keep, &Value::Null).unwrap_err().contains("No router"));
        lock(&router).address = Some("http://127.0.0.1:8088".to_string());
        remote.write(ASK, None, &keep, &Value::Null).unwrap();
        assert_eq!(lock(&router).outbox, [Ask { route: "/api/keep".to_string(), body: json!({}) }]);
        assert!(remote.write(ASK, None, &json!({ "route": "/login" }), &Value::Null).is_err());
        assert!(remote.write("data/tiles", None, &json!({}), &Value::Null).unwrap_err().contains("router keeps"));
        assert_eq!(RouterCache::routes(), ["/api/jobs", "/api/live", "/api/plans"]);
    }
}
