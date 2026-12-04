use std::fmt;
use std::str::FromStr;

use laravel::config::Section;
use package_toolkit_for_rust_laravel::locale;

use crate::{FallbackMode, guard};

/// The package's settings, read from the environment: the PHP twin's `config/translatable.php`,
/// with its env names.
///
/// An invalid value stops the application at boot, where the PHP twin throws on the first read.
#[derive(Clone, Debug, Section)]
pub struct TranslatableConfig {
    /// `fallback_locale` (`TRANSLATABLE_FALLBACK_LOCALE`): the locale a missing translation falls
    /// back to. Unset follows `APP_FALLBACK_LOCALE`; `none` means no fallback locale (Laravel Rust
    /// reads a blank value as unset, where the PHP twin reads a blank one as "none").
    #[env("TRANSLATABLE_FALLBACK_LOCALE")]
    pub fallback_locale: Option<FallbackLocale>,

    /// `fallback` (`TRANSLATABLE_FALLBACK`: `none`, `fallback` or `any`): how far the fallback
    /// chain reaches.
    #[env("TRANSLATABLE_FALLBACK", default = "any")]
    pub fallback: FallbackMode,

    /// `strict_locales` (`TRANSLATABLE_STRICT_LOCALES`): writes must use a supported locale.
    /// Malformed keys are refused either way.
    #[env("TRANSLATABLE_STRICT_LOCALES", default = false)]
    pub strict_locales: bool,

    /// `locales` (`TRANSLATABLE_LOCALES`, comma-separated): the supported locales of the default
    /// [`ConfigSupportedLocales`](crate::ConfigSupportedLocales). Every entry must be a
    /// well-formed locale key.
    #[env("TRANSLATABLE_LOCALES", separator = ",", default = vec!["en".to_owned(), "sk".to_owned()])]
    pub locales: Vec<String>,
}

impl TranslatableConfig {
    /// The settings with every default, outside an application.
    pub fn defaults() -> Self {
        Self::from_env(&laravel::config::Env::default())
    }

    /// The fallback locale in effect: the configured one, else `APP_FALLBACK_LOCALE` (`None` for
    /// no fallback locale).
    pub fn effective_fallback_locale(&self) -> Option<String> {
        match &self.fallback_locale {
            Some(FallbackLocale::None) => None,
            Some(FallbackLocale::Locale(locale)) => Some(locale.clone()),
            None => Some(locale::fallback()).filter(|locale| !locale.trim().is_empty()),
        }
    }

    /// The first configured locale that isn't a well-formed locale key, with its index.
    pub(crate) fn invalid_locale(&self) -> Option<(usize, &str)> {
        self.locales
            .iter()
            .enumerate()
            .find(|(_, locale)| !guard::is_valid(locale))
            .map(|(index, locale)| (index, locale.as_str()))
    }
}

/// The `TRANSLATABLE_FALLBACK_LOCALE` setting: no fallback locale, or a locale key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FallbackLocale {
    /// No fallback locale (`none`): the chain goes from the requested locale straight to "any".
    None,
    /// A fallback locale.
    Locale(String),
}

impl FromStr for FallbackLocale {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let value = value.trim();
        if value.eq_ignore_ascii_case("none") {
            return Ok(Self::None);
        }
        if guard::is_valid(value) {
            return Ok(Self::Locale(value.to_owned()));
        }
        Err(format!(
            "`{value}` must be a locale key such as `en` (or `none` for no fallback locale)"
        ))
    }
}

impl fmt::Display for FallbackLocale {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => formatter.write_str("none"),
            Self::Locale(locale) => formatter.write_str(locale),
        }
    }
}

/// The settings a read needs, from the running application or the defaults outside one.
pub(crate) struct Settings {
    pub(crate) mode: FallbackMode,
    pub(crate) fallback_locale: Option<String>,
    pub(crate) locales: Vec<String>,
}

impl Settings {
    pub(crate) fn current() -> Self {
        let config = current_config();
        Self {
            mode: config.fallback,
            fallback_locale: config.effective_fallback_locale(),
            locales: config.locales.clone(),
        }
    }
}

/// The configured section, or the defaults outside an application.
pub(crate) fn current_config() -> TranslatableConfig {
    laravel::context::Context::current()
        .and_then(|_| laravel::config().get::<TranslatableConfig>().cloned())
        .unwrap_or_else(TranslatableConfig::defaults)
}
