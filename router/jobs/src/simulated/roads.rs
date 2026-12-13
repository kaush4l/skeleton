//! The simulated machine's roads: the ones plans make or remove.
//!
//! In plain words: a road says "to reach this network, go through that
//! router". When a plan runs `ip route replace <to> via <router> …` (or
//! `ip route del <to> …`), the simulated machine keeps it, and the next
//! `ip -j -4 route show table all` (or `-6`) lists it first, on the
//! connection whose network holds the next router when the command named
//! none. The gatekeeper and address sharing then read a network behind a
//! home device as inside on the laptop too (round-5 NET-24, asked by the
//! firewall lane). Every road no plan touched answers as recorded.
//!
//! Expert terms: ip-route(8) `replace` and `del`, with `via`, `dev`,
//! `metric`, `table` and `proto`; `ip -j route`'s fields (`dst`, `gateway`,
//! `dev`, `protocol`, `metric`, `table`, `flags`). The main table is not
//! named in `ip -j`'s answer.

use std::collections::BTreeMap;
use std::net::IpAddr;

use serde_json::{json, Map, Value};

use crate::net::Cidr;

/// The table a road is in when the command names none.
const MAIN: &str = "main";

/// A road by family (IPv6 or not), table and destination.
type Key = (bool, String, String);

/// The roads plans made (`Some`) or removed (`None`).
#[derive(Default)]
pub struct Roads {
    changed: BTreeMap<Key, Option<Value>>,
}

impl Roads {
    /// Keep what `ip <args>` does to the roads, if it is a road command.
    pub fn run(&mut self, args: &[&str], recorded: &dyn Fn(bool) -> Option<&'static str>) {
        let (ipv6, rest) = match args {
            ["-6", rest @ ..] => (true, rest),
            ["-4", rest @ ..] => (false, rest),
            rest => (false, rest),
        };
        let ["route", verb @ ("replace" | "del"), to, options @ ..] = rest else { return };
        let word = |name: &str| options.iter().position(|w| *w == name).and_then(|at| options.get(at + 1)).map(|w| w.to_string());
        let table = word("table").unwrap_or_else(|| MAIN.to_string());
        let key = (ipv6, table.clone(), to.to_string());
        if *verb == "del" {
            self.changed.insert(key, None);
            return;
        }
        let gateway = word("via");
        let dev = word("dev").or_else(|| gateway.as_deref().and_then(|via| holder(via, recorded(ipv6).unwrap_or("[]"))));
        let mut road = Map::new();
        road.insert("dst".into(), json!(to));
        road.extend(gateway.map(|via| ("gateway".to_string(), json!(via))));
        road.extend(dev.map(|dev| ("dev".to_string(), json!(dev))));
        road.insert("protocol".into(), json!(word("proto").unwrap_or_else(|| "boot".into())));
        road.extend(word("metric").and_then(|m| m.parse::<u64>().ok()).map(|m| ("metric".to_string(), json!(m))));
        if table != MAIN {
            road.insert("table".into(), json!(table));
        }
        road.insert("flags".into(), json!([]));
        self.changed.insert(key, Some(Value::Object(road)));
    }

    /// `ip -j -4|-6 route show table all`: the roads plans made first, then
    /// the recorded ones no plan replaced or removed.
    pub fn answer(&self, recorded: &str, ipv6: bool) -> String {
        let mine: Vec<(&Key, &Option<Value>)> = self.changed.iter().filter(|((v6, ..), _)| *v6 == ipv6).collect();
        if mine.is_empty() {
            return recorded.to_string();
        }
        let Ok(Value::Array(items)) = serde_json::from_str::<Value>(recorded) else { return recorded.to_string() };
        let touched = |item: &Value| {
            let table = item["table"].as_str().unwrap_or(MAIN);
            mine.iter().any(|((_, t, dst), _)| t == table && item["dst"].as_str() == Some(dst.as_str()))
        };
        let mut roads: Vec<Value> = mine.iter().filter_map(|(_, road)| (*road).clone()).collect();
        roads.extend(items.into_iter().filter(|item| !touched(item)));
        Value::Array(roads).to_string()
    }
}

/// The connection whose network (a recorded road with no next router)
/// holds `via`.
fn holder(via: &str, recorded: &str) -> Option<String> {
    let via: IpAddr = via.parse().ok()?;
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(recorded) else { return None };
    items.iter().filter(|r| r.get("gateway").is_none()).find_map(|r| {
        let network = Cidr::parse(r["dst"].as_str()?)?;
        (network.prefix > 0 && network.contains(via)).then(|| r["dev"].as_str().map(String::from)).flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECORDED: &str = r#"[{"dst":"default","gateway":"192.168.8.1","dev":"wlx0","protocol":"dhcp","flags":[]},{"dst":"10.77.0.0/24","dev":"br-wick","protocol":"kernel","flags":[]}]"#;

    #[test]
    fn a_road_a_plan_makes_is_listed_first_on_the_connection_of_its_next_router() {
        let mut roads = Roads::default();
        roads.run(&["route", "replace", "10.88.0.0/24", "via", "10.77.0.2", "metric", "0", "table", "main", "proto", "static"], &|_| {
            Some(RECORDED)
        });
        let text = roads.answer(RECORDED, false);
        // Compared as JSON: the order of an object's keys is serde_json's
        // to pick (the workspace's app asks it to keep the written order).
        let first: serde_json::Value =
            serde_json::from_str::<Vec<serde_json::Value>>(&text).unwrap_or_default().into_iter().next().unwrap_or_default();
        let wanted: serde_json::Value = serde_json::from_str(
            r#"{"dev":"br-wick","dst":"10.88.0.0/24","flags":[],"gateway":"10.77.0.2","metric":0,"protocol":"static"}"#,
        )
        .unwrap_or_default();
        assert_eq!(first, wanted, "{text}");
        assert_eq!(roads.answer("[]", true), "[]", "IPv6 untouched");
        roads.run(&["route", "del", "10.88.0.0/24", "via", "10.77.0.2", "table", "main"], &|_| Some(RECORDED));
        assert!(!roads.answer(RECORDED, false).contains("10.88.0.0"));
    }
}
