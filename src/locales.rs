//! Where the supported locales come from, and the locales sluggable slugs in.

use std::sync::Arc;

use sluggable_for_rust_laravel::SlugLocales;

use crate::{TranslatableApi, TranslatableConfig, guard};

/// The locales the application supports, as a plain list: the one source of truth for
/// translations and (through [`TranslatableSlugLocales`]) slugs.
///
/// The default is [`ConfigSupportedLocales`]. Bind your own in the application's services
/// (`app.instance_as(Arc::new(MyLocales) as Arc<dyn SupportedLocales>)`), which register after
/// every provider and so win.
pub trait SupportedLocales: Send + Sync {
    /// Every supported locale, in order.
    fn supported(&self) -> Vec<String>;
}

/// The default [`SupportedLocales`]: `TRANSLATABLE_LOCALES` (default `en,sk`).
#[derive(Debug, Clone)]
pub struct ConfigSupportedLocales {
    locales: Vec<String>,
}

impl ConfigSupportedLocales {
    /// The locales of `config`.
    pub fn new(config: &TranslatableConfig) -> Self {
        Self {
            locales: config.locales.clone(),
        }
    }
}

impl SupportedLocales for ConfigSupportedLocales {
    fn supported(&self) -> Vec<String> {
        self.locales.clone()
    }
}

/// Hands sluggable this crate's locales, so slugs and translations share one source of truth:
/// the supported locales, the fallback locale and the current locale, all from the
/// [`TranslatableApi`] (a host's own included). Only well-formed locales cross over, no
/// fallback locale is sluggable's "no fallback", and under `strict_locales` a slug is written only
/// in a supported locale.
pub struct TranslatableSlugLocales {
    api: Arc<dyn TranslatableApi>,
}

impl TranslatableSlugLocales {
    /// The locales of `api`.
    pub fn new(api: Arc<dyn TranslatableApi>) -> Self {
        Self { api }
    }
}

impl SlugLocales for TranslatableSlugLocales {
    fn supported(&self) -> Vec<String> {
        self.api
            .supported()
            .into_iter()
            .filter(|locale| guard::is_valid(locale))
            .collect()
    }

    fn fallback(&self) -> Option<String> {
        self.api.fallback_locale().filter(|locale| guard::is_valid(locale))
    }

    fn current(&self) -> String {
        self.api.current_locale()
    }

    /// Under `strict_locales`, only a supported locale, as a translatable write (the PHP twin's
    /// `setLocaleMap` throws): a slug in another current locale fails instead of landing.
    fn accepts(&self, locale: &str) -> bool {
        !self.api.strict_locales() || self.api.is_supported(locale)
    }
}
