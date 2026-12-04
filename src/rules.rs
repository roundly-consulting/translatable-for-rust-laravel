//! The validation rule for a locale-map form field: the PHP twin's `filledRule()`.

use laravel::validation::{Field, InputValue, Message, RuleError, ValidationRule};
use package_toolkit_for_rust_laravel::translation::trans;

use crate::NAMESPACE;

/// At least one locale of the field is a non-blank string (`translatable::validation.filled`).
///
/// The PHP twin's `rules()` is the framework's own here: take the field as a
/// `HashMap<String, Option<String>>` and put the per-locale rules in `each(..)`:
///
/// ```ignore
/// #[laravel::input]
/// #[validate(anyone)]
/// pub struct StoreTopic {
///     #[validate(required, FilledTranslations, each(max_length(120)))]
///     pub name: HashMap<String, Option<String>>,
/// }
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct FilledTranslations;

impl ValidationRule for FilledTranslations {
    // The trait's method is async; this rule needs no I/O.
    #[allow(clippy::unused_async_trait_impl)]
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if field.value.is_some_and(is_filled) {
            Ok(())
        } else {
            Err(field.reject(Message::new(trans(&format!("{NAMESPACE}::validation.filled")))))
        }
    }
}

/// Whether `value` is an object or a list with a non-empty string in it.
fn is_filled(value: &InputValue) -> bool {
    let filled = |value: &InputValue| value.as_str().is_some_and(|text| !text.is_empty());
    match value {
        InputValue::Object(object) => object.values().any(filled),
        InputValue::Array(list) => list.iter().any(filled),
        _ => false,
    }
}
