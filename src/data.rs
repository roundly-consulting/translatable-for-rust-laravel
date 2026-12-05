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
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslationChanges {
    /// `(field, [(locale, value)])`, in order.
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
