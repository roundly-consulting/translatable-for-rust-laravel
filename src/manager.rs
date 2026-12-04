use std::sync::Arc;

use crate::{ConfigSupportedLocales, FallbackMode, SupportedLocales, TranslatableApi, TranslatableConfig};

/// The package's API from the configuration and the bound
/// [`SupportedLocales`](crate::SupportedLocales): the PHP twin's `TranslationManager`.
///
/// There are no actions and no fake, as in the PHP twin: every method is pure locale-map
/// computation (no write, queue, mail or HTTP call). Pin behaviour in tests with the
/// `TRANSLATABLE_*` settings, a bound `SupportedLocales`, or your own [`TranslatableApi`].
#[derive(Clone)]
pub struct TranslatableManager {
    config: TranslatableConfig,
    locales: Arc<dyn SupportedLocales>,
}

impl TranslatableManager {
    /// The API over `config`, with `locales` as the supported-locale source.
    pub fn new(config: TranslatableConfig, locales: Arc<dyn SupportedLocales>) -> Self {
        Self { config, locales }
    }

    /// The API over `config` and its own `locales` list.
    pub fn from_config(config: TranslatableConfig) -> Self {
        let locales = Arc::new(ConfigSupportedLocales::new(&config));
        Self::new(config, locales)
    }
}

impl std::fmt::Debug for TranslatableManager {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TranslatableManager")
            .field("config", &self.config)
            .field("supported", &self.locales.supported())
            .finish()
    }
}

impl TranslatableApi for TranslatableManager {
    fn supported(&self) -> Vec<String> {
        self.locales.supported()
    }

    fn fallback_mode(&self) -> FallbackMode {
        self.config.fallback
    }

    fn fallback_locale(&self) -> Option<String> {
        self.config.effective_fallback_locale()
    }

    fn strict_locales(&self) -> bool {
        self.config.strict_locales
    }
}
