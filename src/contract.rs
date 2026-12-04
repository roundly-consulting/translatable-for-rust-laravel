use laravel::db::{self, Condition, col};
use laravel::model::Model;
use package_toolkit_for_rust_laravel::locale;
use serde_json::Value;

use crate::data::TranslationSearch;
use crate::{FallbackMode, TranslatableError, Translations, guard, resolver};

/// Everything the package offers an application: the PHP twin's `Translatable` facade.
///
/// [`TranslatableManager`](crate::TranslatableManager) implements it from the configuration. A
/// host replaces the whole API with `app.swap_as(Arc::new(Mine) as Arc<dyn TranslatableApi>)`;
/// the four required methods are the settings, and every other method builds on them, so a host
/// that overrides [`supported`](TranslatableApi::supported) is observed everywhere, models
/// included.
pub trait TranslatableApi: Send + Sync {
    /// The supported locales, in order (from the bound
    /// [`SupportedLocales`](crate::SupportedLocales)).
    fn supported(&self) -> Vec<String>;

    /// The configured fallback mode.
    fn fallback_mode(&self) -> FallbackMode;

    /// The configured fallback locale, or `None` for no fallback locale.
    fn fallback_locale(&self) -> Option<String>;

    /// Whether writes must use a supported locale.
    fn strict_locales(&self) -> bool;

    /// The current locale (the toolkit's request locale).
    fn current_locale(&self) -> String {
        locale::current()
    }

    /// Whether `locale` is supported: an exact, case-sensitive match.
    fn is_supported(&self, locale: &str) -> bool {
        self.supported().iter().any(|supported| supported == locale)
    }

    /// `locale` when it is a well-formed locale key and, with `strict`, a supported one.
    ///
    /// # Errors
    ///
    /// [`TranslatableError::InvalidLocale`] for a malformed key (always), and
    /// [`TranslatableError::UnsupportedLocale`] for an unsupported one with `strict`.
    fn ensure_locale(&self, locale: &str, strict: bool) -> Result<String, TranslatableError> {
        if strict {
            guard::ensure(locale, Some(&self.supported()))
        } else {
            guard::ensure(locale, None)
        }
    }

    /// Checks every locale of `map` the way a write does: well-formed always, and supported when
    /// `strict_locales` is on.
    ///
    /// # Errors
    ///
    /// As [`ensure_locale`](TranslatableApi::ensure_locale).
    fn check(&self, map: &Translations) -> Result<(), TranslatableError> {
        let strict = self.strict_locales();
        for locale in map.locales() {
            self.ensure_locale(locale, strict)?;
        }
        Ok(())
    }

    /// Resolves `map` to one value through the fallback chain. Unset options default to the
    /// current locale, the configured mode and the configured fallback locale. With
    /// [`FallbackMode::Any`], the last step walks the supported locales in order, then the other
    /// stored locales alphabetically.
    fn resolve(&self, map: &Translations, options: &Resolve) -> Option<String> {
        let mode = options.mode.unwrap_or_else(|| self.fallback_mode());
        let fallback = match &options.fallback_locale {
            FallbackChoice::Configured => self.fallback_locale(),
            FallbackChoice::Locale(locale) => Some(locale.clone()),
            FallbackChoice::Without => None,
        };
        let order = if mode == FallbackMode::Any {
            self.supported()
        } else {
            Vec::new()
        };
        let locale = options.locale.clone().unwrap_or_else(|| self.current_locale());
        resolver::resolve(map, &locale, fallback.as_deref(), mode, &order)
    }

    /// `map` in the current locale through the configured chain.
    fn translate(&self, map: &Translations) -> Option<String> {
        self.resolve(map, &Resolve::new())
    }

    /// Normalises request input into a locale map: a bare string becomes the current locale's
    /// value, an object keeps its non-blank string values of supported locales, and anything else
    /// is empty. The result only ever carries supported locales, so `strict_locales` accepts it.
    // The PHP twin's `fromInput()`: a method of the API, not a constructor.
    #[allow(clippy::wrong_self_convention)]
    fn from_input(&self, input: &Value) -> Translations {
        let supported = self.supported();
        let mut map = Translations::new();
        match input {
            Value::String(text) => {
                let current = self.current_locale();
                if !text.is_empty() && supported.contains(&current) {
                    map.put(&current, text.clone());
                }
            }
            Value::Object(object) => {
                for (locale, value) in object {
                    if let Value::String(text) = value
                        && supported.contains(locale)
                    {
                        map.put(locale, text.clone());
                    }
                }
            }
            Value::Array(list) => {
                for (index, value) in list.iter().enumerate() {
                    let locale = index.to_string();
                    if let Value::String(text) = value
                        && supported.contains(&locale)
                    {
                        map.put(&locale, text.clone());
                    }
                }
            }
            _ => {}
        }
        map
    }

    /// A per-locale, case-insensitive, literal search of `table`'s `fields`: any field in any
    /// supported locale contains the term (`ilike` on PostgreSQL). With no fields or no supported
    /// locale it matches no rows.
    ///
    /// # Errors
    ///
    /// [`TranslatableError::InvalidIdentifier`] for a field that isn't a bare column name, and
    /// [`TranslatableError::InvalidLocale`] for a malformed supported locale.
    fn search(&self, table: &str, search: &TranslationSearch) -> Result<Condition, TranslatableError> {
        for field in &search.fields {
            guard::ensure_identifier(field, "search field")?;
        }
        let locales = self.supported();
        let mut condition: Option<Condition> = None;
        for field in &search.fields {
            for locale in &locales {
                let locale = guard::ensure(locale, None)?;
                let matches = col(format!("{table}.{field}->{locale}")).contains(&search.term);
                condition = Some(match condition {
                    Some(condition) => condition | matches,
                    None => matches,
                });
            }
        }
        Ok(condition.unwrap_or_else(|| Condition::from(db::raw!("1 = 0"))))
    }
}

impl dyn TranslatableApi {
    /// [`search`](TranslatableApi::search) on `M`'s table.
    ///
    /// # Errors
    ///
    /// As [`search`](TranslatableApi::search).
    pub fn search_in<M: Model>(&self, search: &TranslationSearch) -> Result<Condition, TranslatableError> {
        self.search(M::META.table, search)
    }

    /// [`from_input`](TranslatableApi::from_input) for typed input, such as a validated
    /// `HashMap<String, Option<String>>` form field.
    pub fn from_map<K: AsRef<str>, V: AsRef<str>>(
        &self,
        input: impl IntoIterator<Item = (K, Option<V>)>,
    ) -> Translations {
        let object = input
            .into_iter()
            .filter_map(|(locale, value)| {
                value.map(|value| (locale.as_ref().to_owned(), Value::String(value.as_ref().to_owned())))
            })
            .collect();
        self.from_input(&Value::Object(object))
    }

    /// [`resolve`](TranslatableApi::resolve) for a raw map (a cache entry, an API payload), read
    /// leniently first.
    pub fn resolve_value(&self, map: &Value, options: &Resolve) -> Option<String> {
        self.resolve(&Translations::read(map), options)
    }

    /// Runs `callback` with `locale` as the current locale, then restores the previous one, so a
    /// model reads in another locale (a sitemap, a mail to another reader). The locale lives on
    /// this thread for the callback only: it never reaches another task of the request, a spawned
    /// task or a dispatched job. A malformed locale is ignored.
    pub fn using_locale<T>(&self, locale: &str, callback: impl FnOnce() -> T) -> T {
        locale::using(locale, callback)
    }
}

/// The options of [`TranslatableApi::resolve`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resolve {
    locale: Option<String>,
    mode: Option<FallbackMode>,
    fallback_locale: FallbackChoice,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum FallbackChoice {
    #[default]
    Configured,
    Locale(String),
    Without,
}

impl Resolve {
    /// The current locale, the configured mode and the configured fallback locale.
    pub const fn new() -> Self {
        Self {
            locale: None,
            mode: None,
            fallback_locale: FallbackChoice::Configured,
        }
    }

    /// Resolve for `locale` instead of the current one.
    #[must_use]
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = Some(locale.into());
        self
    }

    /// Use `mode` instead of the configured one.
    #[must_use]
    pub const fn mode(mut self, mode: FallbackMode) -> Self {
        self.mode = Some(mode);
        self
    }

    /// Fall back to `locale` instead of the configured fallback locale.
    #[must_use]
    pub fn fallback_locale(mut self, locale: impl Into<String>) -> Self {
        self.fallback_locale = FallbackChoice::Locale(locale.into());
        self
    }

    /// Skip the fallback-locale step.
    #[must_use]
    pub fn without_fallback_locale(mut self) -> Self {
        self.fallback_locale = FallbackChoice::Without;
        self
    }
}
