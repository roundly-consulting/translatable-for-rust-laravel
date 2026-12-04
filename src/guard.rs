//! The allowlists a locale key and a SQL identifier must pass before they reach a JSON-path
//! column expression: the PHP twin's `LocaleGuard`. Building blocks; hosts call
//! [`TranslatableApi::ensure_locale`](crate::TranslatableApi::ensure_locale).

use std::sync::LazyLock;

use regex::Regex;

use crate::TranslatableError;

/// A BCP-47-like locale key: a 2–3 letter primary subtag plus optional `_`/`-` subtags of 2–8
/// letters or digits (`en`, `sk`, `en_US`, `pt-BR`, `zh_Hans_CN`). Nothing else: no quotes,
/// spaces, markup, SQL or trailing newline.
static FORMAT: LazyLock<Regex> = LazyLock::new(|| pattern(r"\A[a-z]{2,3}(?:[_-][A-Za-z0-9]{2,8})*\z"));

/// A bare SQL identifier: letters, digits and underscores, not starting with a digit.
static IDENTIFIER: LazyLock<Regex> = LazyLock::new(|| pattern(r"\A[A-Za-z_][A-Za-z0-9_]*\z"));

fn pattern(source: &str) -> Regex {
    // The patterns are literals; a failure here is a programmer error caught by the tests.
    Regex::new(source).unwrap_or_else(|error| unreachable!("invalid built-in pattern: {error}"))
}

/// Whether `locale` is a well-formed locale key.
pub fn is_valid(locale: &str) -> bool {
    FORMAT.is_match(locale)
}

/// `locale` when it is well-formed, and (when `supported` is given) one of the supported locales.
///
/// # Errors
///
/// [`TranslatableError::InvalidLocale`] for a malformed key, and
/// [`TranslatableError::UnsupportedLocale`] for a key outside `supported`.
pub fn ensure(locale: &str, supported: Option<&[String]>) -> Result<String, TranslatableError> {
    if !is_valid(locale) {
        return Err(TranslatableError::InvalidLocale {
            locale: locale.to_owned(),
        });
    }
    if let Some(supported) = supported
        && !supported.iter().any(|candidate| candidate == locale)
    {
        return Err(TranslatableError::UnsupportedLocale {
            locale: locale.to_owned(),
        });
    }
    Ok(locale.to_owned())
}

/// Whether `identifier` is a bare SQL identifier.
pub fn is_valid_identifier(identifier: &str) -> bool {
    IDENTIFIER.is_match(identifier)
}

/// `identifier` when it is a bare SQL identifier.
///
/// # Errors
///
/// [`TranslatableError::InvalidIdentifier`] otherwise.
pub fn ensure_identifier(identifier: &str, kind: &'static str) -> Result<String, TranslatableError> {
    if is_valid_identifier(identifier) {
        Ok(identifier.to_owned())
    } else {
        Err(TranslatableError::InvalidIdentifier {
            kind,
            identifier: identifier.to_owned(),
        })
    }
}
