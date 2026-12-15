//! The inputs of the API: the PHP twin's data transfer objects.

use serde::{Deserialize, Serialize};

/// One field's changes: `(locale, value)` pairs, in order; `None` or `""` removes the locale.
pub type LocaleChanges = Vec<(String, Option<String>)>;

/// A set of translation changes for
/// [`HasTranslations::apply_translations`](crate::HasTranslations::apply_translations):
/// `field => locale => value`. Each supplied locale is set (`None` or `""` removes it) and the
/// model's other locales are kept; `apply_translations` saves the changed columns in one update.
/// The update writes whole columns, so two requests that loaded the same row are
/// last-write-wins.
///
/// As JSON it is the PHP DTO's shape, in order: `{"fields": {"name": {"en": "x", "sk": null}}}`.
/// The list form `{"fields": [["name", [["en", "x"]]]]}` reads too.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslationChanges {
    /// `(field, [(locale, value)])`, in order.
    #[serde(with = "ordered")]
    pub fields: Vec<(String, LocaleChanges)>,
}

impl TranslationChanges {
    /// No changes.
    pub const fn new() -> Self {
        Self { fields: Vec::new() }
    }

    /// Adds the changes of `field`.
    #[must_use]
    pub fn field<F, L, V>(mut self, field: F, changes: impl IntoIterator<Item = (L, V)>) -> Self
    where
        F: Into<String>,
        L: Into<String>,
        V: Into<Option<String>>,
    {
        self.fields.push((
            field.into(),
            changes
                .into_iter()
                .map(|(locale, value)| (locale.into(), value.into()))
                .collect(),
        ));
        self
    }
}

/// A per-locale, case-insensitive search across translatable fields, for
/// [`TranslatableApi::search`](crate::TranslatableApi::search).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslationSearch {
    /// The fields to search: bare column names.
    pub fields: Vec<String>,
    /// The text to find, matched literally (`%` and `_` match only themselves).
    pub term: String,
}

impl TranslationSearch {
    /// A search for `term` in `fields`.
    pub fn new(fields: impl IntoIterator<Item = impl Into<String>>, term: impl Into<String>) -> Self {
        Self {
            fields: fields.into_iter().map(Into::into).collect(),
            term: term.into(),
        }
    }
}

/// `Vec<(key, value)>` as a JSON object that keeps its order; a list of pairs reads too.
mod ordered {
    use std::fmt;
    use std::marker::PhantomData;

    use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
    use serde::ser::{Serialize, SerializeMap, Serializer};

    use super::LocaleChanges;

    pub fn serialize<S: Serializer>(fields: &[(String, LocaleChanges)], serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(fields.len()))?;
        for (field, changes) in fields {
            map.serialize_entry(field, &Pairs(changes))?;
        }
        map.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<(String, LocaleChanges)>, D::Error> {
        deserializer
            .deserialize_any(PairsVisitor::<Changes>(PhantomData))
            .map(|pairs| {
                pairs
                    .into_iter()
                    .map(|(field, Changes(changes))| (field, changes))
                    .collect()
            })
    }

    /// A field's changes, written as an object.
    struct Pairs<'a>(&'a LocaleChanges);

    impl Serialize for Pairs<'_> {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let mut map = serializer.serialize_map(Some(self.0.len()))?;
            for (locale, value) in self.0 {
                map.serialize_entry(locale, value)?;
            }
            map.end()
        }
    }

    /// A field's changes, read from an object or a list of pairs.
    struct Changes(LocaleChanges);

    impl<'de> Deserialize<'de> for Changes {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            deserializer
                .deserialize_any(PairsVisitor::<Option<String>>(PhantomData))
                .map(Changes)
        }
    }

    /// Reads `(String, V)` pairs from an object (in order) or a list of pairs.
    struct PairsVisitor<V>(PhantomData<V>);

    impl<'de, V: Deserialize<'de>> Visitor<'de> for PairsVisitor<V> {
        type Value = Vec<(String, V)>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("an object or a list of [key, value] pairs")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut pairs = Vec::with_capacity(map.size_hint().unwrap_or(0).min(64));
            while let Some(pair) = map.next_entry()? {
                pairs.push(pair);
            }
            Ok(pairs)
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut pairs = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(64));
            while let Some(pair) = seq.next_element()? {
                pairs.push(pair);
            }
            Ok(pairs)
        }
    }
}
