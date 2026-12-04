use std::sync::Arc;

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::embed::Embedded;
use laravel::foundation::ServiceProvider;
use package_toolkit_for_rust_laravel::config::ConfigError;
use package_toolkit_for_rust_laravel::translation;
use sluggable_for_rust_laravel::SlugLocales;

use crate::{
    ConfigSupportedLocales, NAMESPACE, SupportedLocales, TranslatableApi, TranslatableConfig, TranslatableManager,
    TranslatableSlugLocales, guard,
};

static LANG: Embedded = laravel::embed!("resources/lang");

/// Registers the package: its config, translations, the [`TranslatableApi`], the default
/// [`SupportedLocales`] and sluggable's [`SlugLocales`] (so slugs use these locales).
///
/// Register it after sluggable's provider. A host's own `SupportedLocales`, `SlugLocales` or
/// `TranslatableApi` binding in the application's services wins: those register after every
/// provider.
#[derive(Debug, Clone, Copy, Default)]
pub struct TranslatableServiceProvider;

impl ServiceProvider for TranslatableServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        package_toolkit_for_rust_laravel::configure(config, env);
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        translation::register(NAMESPACE, &LANG);
        let config = app.config().section::<TranslatableConfig>().clone();
        app.instance_as(Arc::new(ConfigSupportedLocales::new(&config)) as Arc<dyn SupportedLocales>);
        app.singleton_as(move |container| {
            let config = config.clone();
            async move {
                let locales = container.resolve::<dyn SupportedLocales>().await?;
                Ok(Arc::new(TranslatableManager::new(config, locales)) as Arc<dyn TranslatableApi>)
            }
        });
        app.singleton_as(|container| async move {
            let api = container.resolve::<dyn TranslatableApi>().await?;
            Ok(Arc::new(TranslatableSlugLocales::new(api)) as Arc<dyn SlugLocales>)
        });
    }

    fn boot(&self, app: &Container) -> impl Future<Output = laravel::Result<()>> + Send {
        std::future::ready(validate(app.config().section::<TranslatableConfig>()))
    }
}

/// Stops the boot on a locale the package can't use.
fn validate(config: &TranslatableConfig) -> laravel::Result<()> {
    if let Some((index, locale)) = config.invalid_locale() {
        return Err(ConfigError::invalid(
            format!("TRANSLATABLE_LOCALES[{index}]"),
            locale,
            "a locale key such as `en` or `pt-BR`",
        )
        .into());
    }
    if config.fallback_locale.is_none() {
        let fallback = package_toolkit_for_rust_laravel::locale::fallback();
        if !fallback.trim().is_empty() && !guard::is_valid(&fallback) {
            return Err(ConfigError::invalid(
                "APP_FALLBACK_LOCALE",
                fallback,
                "a locale key such as `en` (or set TRANSLATABLE_FALLBACK_LOCALE)",
            )
            .into());
        }
    }
    Ok(())
}
