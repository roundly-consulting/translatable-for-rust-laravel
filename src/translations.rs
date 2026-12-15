//! The column type: a locale map stored as a plain JSON object.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use laravel::db;
use serde::de::{Deserialize, Deserializer};
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::Value;
use sluggable_for_rust_laravel::{LocaleMap, LocaleMapValue};

use crate::config::Settings;
use crate::{TranslatableError, guard, php, resolver};

/// A locale map (`{"en": "Investing", "sk": "Investovanie"}`): the type of a translatable column.
///
/// Back it with `table.json(..)` (`Translations`) or `table.json(..).nullable()`
/// (`Option<Translations>`); PostgreSQL may use `table.jsonb(..)`, as the PHP twin's macro does. The entries keep their order, like a PHP array, so the JSON written
/// is what the PHP twin writes: blank values dropped, `{}` when empty, unicode and slashes
/// unescaped. The one byte difference is U+2028/U+2029, which PHP writes escaped (`\u2028`) and
/// this crate writes raw: the same JSON content, read back alike by both.
///
/// Reading is lenient, like the PHP twin's: `null`, `""`, booleans, arrays and objects stored
/// under a locale are skipped, numbers read as PHP prints them (`5`, `1.5`, `1.0E+20`), a later
/// duplicate key wins, and a stored value that isn't a JSON object reads as empty. Equality
/// ignores the order of the entries.
///
/// Like the PHP array it mirrors, it is hash-indexed: building, reading and deserializing a map of
/// `n` locales is linear in `n`, so a large untrusted map can't cost quadratic time.
#[derive(Clone, Default, db::Json)]
pub struct Translations {
    entries: Vec<(String, String)>,
    /// The position of each locale in `entries`.
    index: HashMap<String, usize>,
}

impl Translations {
    /// An empty map.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            index: HashMap::new(),
        }
    }

    /// A map from `(locale, value)` pairs, in order. A blank value is left out, and a later pair
    /// for the same locale replaces the earlier value in its place.
    ///
    /// # Errors
    ///
    /// [`TranslatableError::InvalidLocale`] for a malformed locale key.
    pub fn from_pairs<K: AsRef<str>, V: AsRef<str>>(
        pairs: impl IntoIterator<Item = (K, V)>,
    ) -> Result<Self, TranslatableError> {
        let mut map = Self::new();
        for (locale, value) in pairs {
            map.set(locale.as_ref(), Some(value.as_ref()))?;
        }
        Ok(map)
    }

    /// The map a stored JSON value holds, read the way the PHP twin's model reads it (see the type
    /// docs). Use it for raw maps from a cache or an API too.
    pub fn read(value: &Value) -> Self {
        let mut map = Self::new();
        match value {
            Value::Object(object) => {
                for (locale, value) in object {
                    map.put_readable(locale, value);
                }
            }
            // A JSON list decodes to a PHP list, whose keys are its indexes.
            Value::Array(list) => {
                for (index, value) in list.iter().enumerate() {
                    map.put_readable(&index.to_string(), value);
                }
            }
            _ => {}
        }
        map
    }

    /// The map stored as `json`, or an empty map when it isn't valid JSON.
    pub fn read_json(json: &str) -> Self {
        serde_json::from_str::<Value>(json).map_or_else(|_| Self::new(), |value| Self::read(&value))
    }

    /// The map untrusted JSON describes, with the PHP twin's write rules: every key must be a
    /// well-formed locale, `null` and `""` are left out, strings are kept, ints and floats become
    /// PHP's string for them, and anything else is refused.
    ///
    /// # Errors
    ///
    /// [`TranslatableError::InvalidLocale`] for a malformed key,
    /// [`TranslatableError::InvalidTranslationValue`] for a boolean, array or object value, and
    /// [`TranslatableError::NotALocaleMap`] when `value` is neither an object nor a list.
    pub fn parse(value: &Value) -> Result<Self, TranslatableError> {
        let mut map = Self::new();
        let entries: Vec<(String, &Value)> = match value {
            Value::Object(object) => object.iter().map(|(locale, value)| (locale.clone(), value)).collect(),
            Value::Array(list) => list
                .iter()
                .enumerate()
                .map(|(index, value)| (index.to_string(), value))
                .collect(),
            other => {
                return Err(TranslatableError::NotALocaleMap {
                    kind: php::debug_type(other),
                });
            }
        };
        for (locale, value) in entries {
            guard::ensure(&locale, None)?;
            match value {
                Value::Null => {}
                Value::String(text) => map.put(&locale, text.clone()),
                Value::Number(number) => map.put(&locale, php::number(number)),
                other => {
                    return Err(TranslatableError::InvalidTranslationValue {
                        locale,
                        kind: php::debug_type(other),
                    });
                }
            }
        }
        Ok(map)
    }

    /// The value for `locale`, exactly (no fallback).
    pub fn get(&self, locale: &str) -> Option<&str> {
        let position = *self.index.get(locale)?;
        self.entries.get(position).map(|(_, value)| value.as_str())
    }

    /// Whether the map has a value for `locale`.
    pub fn contains(&self, locale: &str) -> bool {
        self.get(locale).is_some()
    }

    /// The locales with a value, in order.
    pub fn locales(&self) -> Vec<&str> {
        self.entries.iter().map(|(locale, _)| locale.as_str()).collect()
    }

    /// The `(locale, value)` entries, in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .map(|(locale, value)| (locale.as_str(), value.as_str()))
    }

    /// How many locales have a value.
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no locale has a value.
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Sets the value for `locale`; `None` or `""` removes it. An existing locale keeps its place,
    /// a new one goes last. The key's format is checked; the supported-locales check of
    /// `strict_locales` is the API's ([`TranslatableApi`](crate::TranslatableApi)).
    ///
    /// # Errors
    ///
    /// [`TranslatableError::InvalidLocale`] for a malformed locale key.
    pub fn set(&mut self, locale: &str, value: Option<&str>) -> Result<(), TranslatableError> {
        guard::ensure(locale, None)?;
        match value {
            Some(value) if !value.is_empty() => self.put(locale, value.to_owned()),
            _ => {
                self.remove(locale);
            }
        }
        Ok(())
    }

    /// Removes `locale`, returning its value.
    pub fn remove(&mut self, locale: &str) -> Option<String> {
        let position = self.index.remove(locale)?;
        let (_, value) = self.entries.remove(position);
        for later in self.index.values_mut().filter(|later| **later > position) {
            *later -= 1;
        }
        Some(value)
    }

    /// The map as a sorted `BTreeMap`.
    pub fn to_map(&self) -> BTreeMap<String, String> {
        self.entries.iter().cloned().collect()
    }

    /// Inserts a non-blank value, keeping an existing locale's place.
    pub(crate) fn put(&mut self, locale: &str, value: String) {
        if value.is_empty() {
            return;
        }
        if let Some(entry) = self
            .index
            .get(locale)
            .and_then(|position| self.entries.get_mut(*position))
        {
            entry.1 = value;
            return;
        }
        self.index.insert(locale.to_owned(), self.entries.len());
        self.entries.push((locale.to_owned(), value));
    }

    fn put_readable(&mut self, locale: &str, value: &Value) {
        if let Some(value) = readable(value) {
            self.put(locale, value);
        }
    }
}

/// What counts as a translation on a read: a non-empty string, or a number as PHP prints it
/// (the PHP twin's `TranslationValue::readable`).
pub(crate) fn readable(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) => Some(php::number(number)),
        _ => None,
    }
}

impl PartialEq for Translations {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().all(|(locale, value)| other.get(locale) == Some(value))
    }
}

impl Eq for Translations {}

impl fmt::Debug for Translations {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_map().entries(self.iter()).finish()
    }
}

impl Serialize for Translations {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.entries.len()))?;
        for (locale, value) in &self.entries {
            map.serialize_entry(locale, value)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Translations {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Value::deserialize(deserializer).map(|value| Self::read(&value))
    }
}

/// Lets sluggable read and write a `Translations` slug or source column (its `LocaleMapValue`
/// seam, the PHP twin's `ProvidesLocaleMaps`).
impl LocaleMapValue for Translations {
    fn to_locale_map(&self) -> LocaleMap {
        self.to_map()
    }

    fn from_locale_map(map: LocaleMap) -> Self {
        let mut translations = Self::new();
        for (locale, value) in map {
            translations.put(&locale, value);
        }
        translations
    }
}

/// Serializes a `Translations` field as its value in the current locale through the configured
/// fallback chain, like the PHP twin's `toArray()`, instead of the stored map:
/// `#[serde(serialize_with = "translatable_for_rust_laravel::serialize_resolved")]`.
///
/// Use it on response output only, never on a model that is cached or queued as JSON: the map is
/// gone once serialized. It reads the configured locales (`TRANSLATABLE_LOCALES`), not a bound
/// [`SupportedLocales`](crate::SupportedLocales).
///
/// # Errors
///
/// The serializer's.
pub fn serialize_resolved<S: Serializer>(value: &Translations, serializer: S) -> Result<S::Ok, S::Error> {
    let settings = Settings::current();
    resolver::resolve(
        value,
        &package_toolkit_for_rust_laravel::locale::current(),
        settings.fallback_locale.as_deref(),
        settings.mode,
        &settings.locales,
    )
    .serialize(serializer)
}

/// [`serialize_resolved`] for an `Option<Translations>` field (`None` serializes as `null`).
///
/// # Errors
///
/// The serializer's.
pub fn serialize_resolved_option<S: Serializer>(
    value: &Option<Translations>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => serialize_resolved(value, serializer),
        None => serializer.serialize_none(),
    }
}
