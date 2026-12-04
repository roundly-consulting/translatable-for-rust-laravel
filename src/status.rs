//! The "which locales are still missing" badge: the PHP twin's `<x-translatable-status>`
//! Blade component.

use std::fmt::Write;

use package_toolkit_for_rust_laravel::translation::trans;
use serde::Serialize;

use crate::NAMESPACE;

/// A model's translation status: the status columns that still miss a supported locale.
///
/// Get it from [`HasTranslations::translation_status`](crate::HasTranslations::translation_status),
/// then render it into a template with [`to_html`](TranslationStatus::to_html), or serialize it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TranslationStatus {
    /// `(column, missing locales)` for every column that misses one, in order.
    pub missing: Vec<(String, Vec<String>)>,
}

impl TranslationStatus {
    /// The status from every status column's missing locales; complete columns are left out.
    pub fn new(missing: impl IntoIterator<Item = (impl Into<String>, Vec<String>)>) -> Self {
        Self {
            missing: missing
                .into_iter()
                .filter(|(_, locales)| !locales.is_empty())
                .map(|(column, locales)| (column.into(), locales))
                .collect(),
        }
    }

    /// Whether every status column has every supported locale.
    pub const fn is_complete(&self) -> bool {
        self.missing.is_empty()
    }

    /// The PHP twin's markup and classes: a `translatable-status--complete` badge with the
    /// translated "complete" line, or a `translatable-status--incomplete` badge with one
    /// `translatable-status__field` per column (`name: sk, de`). Text is HTML-escaped.
    pub fn to_html(&self) -> String {
        if self.is_complete() {
            return format!(
                "<span class=\"translatable-status translatable-status--complete\">{}</span>",
                escape(&trans(&format!("{NAMESPACE}::status.complete")))
            );
        }
        let mut fields = String::new();
        for (column, locales) in &self.missing {
            let column = escape(column);
            let _ = write!(
                fields,
                "<span class=\"translatable-status__field\" data-field=\"{column}\">{column}: {}</span>",
                escape(&locales.join(", "))
            );
        }
        format!("<span class=\"translatable-status translatable-status--incomplete\">{fields}</span>")
    }
}

/// Blade's `{{ }}`: `htmlspecialchars` with `ENT_QUOTES`.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#039;"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_escaped_like_blade() {
        assert_eq!(escape("a&b<c>\"d\"'e'"), "a&amp;b&lt;c&gt;&quot;d&quot;&#039;e&#039;");
    }
}
