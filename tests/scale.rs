//! A locale map is a hash-indexed map, like the PHP array it mirrors: parsing, reading and
//! deserializing a large untrusted map stays linear. A quadratic map takes minutes here.

use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use translatable_for_rust_laravel::Translations;

const KEYS: usize = 100_000;

/// A generous bound: a linear build of 100k entries takes well under a second even unoptimized;
/// a quadratic one does ~5·10⁹ string comparisons.
const BOUND: Duration = Duration::from_secs(15);

fn big_map() -> Value {
    let mut object = Map::new();
    for index in 0..KEYS {
        object.insert(format!("en-{index:07}"), Value::String("x".to_owned()));
    }
    Value::Object(object)
}

#[test]
fn a_large_untrusted_map_parses_reads_and_deserializes_in_linear_time() {
    let value = big_map();
    let json = value.to_string();

    let started = Instant::now();
    let parsed = Translations::parse(&value).unwrap();
    let read = Translations::read(&value);
    let from_json = Translations::read_json(&json);
    let deserialized: Translations = serde_json::from_str(&json).unwrap();
    let elapsed = started.elapsed();

    assert_eq!(parsed.len(), KEYS);
    assert_eq!(read.len(), KEYS);
    assert_eq!(from_json.len(), KEYS);
    assert_eq!(deserialized, parsed);
    assert_eq!(parsed.get("en-0099999"), Some("x"));
    assert!(elapsed < BOUND, "{KEYS} keys took {elapsed:?}");
}

#[test]
fn the_index_follows_every_edit() {
    let mut map = Translations::from_pairs([("en", "A"), ("sk", "B"), ("de", "C")]).unwrap();
    assert_eq!(map.remove("en").as_deref(), Some("A"));
    assert_eq!(map.get("sk"), Some("B"));
    assert_eq!(map.get("de"), Some("C"));
    assert_eq!(map.locales(), ["sk", "de"]);
    map.set("sk", Some("B2")).unwrap();
    map.set("en", Some("A2")).unwrap();
    assert_eq!(map.locales(), ["sk", "de", "en"]);
    map.set("de", None).unwrap();
    assert_eq!(map.get("de"), None);
    assert_eq!(map.get("en"), Some("A2"));
    assert_eq!(map.locales(), ["sk", "en"]);
    assert!(map.contains("sk"));
    assert_eq!(map.remove("xx"), None);
}
