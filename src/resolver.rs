//! Resolves a locale map to one value through the fallback chain: the PHP twin's
//! `FallbackResolver`.

use crate::{FallbackMode, Translations};

/// The value for `locale`; then, per `mode`, the value for `fallback`; then (for
/// [`FallbackMode::Any`]) the first value in `order` (the supported locales), then in the other
/// stored locales sorted by byte order. Never the map's own order, which PostgreSQL and MySQL
/// rewrite, so the answer is the same on every engine. `fallback` is `None` for no fallback locale.
pub(crate) fn resolve(
    map: &Translations,
    locale: &str,
    fallback: Option<&str>,
    mode: FallbackMode,
    order: &[String],
) -> Option<String> {
    let exact = map.get(locale);
    if exact.is_some() || mode == FallbackMode::None {
        return exact.map(str::to_owned);
    }

    // PHP's "no fallback locale" is the key `''`, which a stored map may (absurdly) hold.
    let fallback_value = map.get(fallback.unwrap_or(""));
    if fallback_value.is_some() || mode != FallbackMode::Any {
        return fallback_value.map(str::to_owned);
    }

    let mut rest: Vec<&str> = map
        .locales()
        .into_iter()
        .filter(|candidate| !order.iter().any(|ordered| ordered == candidate))
        .collect();
    rest.sort_unstable();

    order
        .iter()
        .map(String::as_str)
        .chain(rest)
        .find_map(|candidate| map.get(candidate))
        .map(str::to_owned)
}
