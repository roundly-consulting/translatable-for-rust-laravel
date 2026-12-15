//! The API helper, the manager, the configuration, the provider's boot checks, serialization,
//! the validation rule and the locale scope.

mod common;

use std::collections::HashMap;
use std::sync::Arc;

use common::{Topic, configure, create, map};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::validation::Valid;
use package_toolkit_for_rust_laravel::locale;
use serde::Serialize;
use serde_json::json;
use translatable_for_rust_laravel::{
    FallbackLocale, FallbackMode, FilledTranslations, HasTranslations, Resolve, TranslatableApi, TranslatableConfig,
    TranslatableError, TranslatableManager, Translations, translatable,
};

/// A host form with a locale-map field.
#[laravel::input]
#[validate(anyone)]
pub struct StoreTopic {
    #[validate(required, FilledTranslations, each(max_length(10)))]
    name: HashMap<String, Option<String>>,
}

async fn store(Valid(input): Valid<StoreTopic>) -> laravel::Result<String> {
    let map = translatable().await?.from_map(input.name);
    Ok(serde_json::to_string(&map)?)
}

fn with_routes() -> Application {
    configure()
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/topics", store);
            });
        })
        .create()
}

#[laravel::test(app = create)]
async fn the_helper_resolves_the_configured_api(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let api = translatable().await?;
    assert_eq!(api.supported(), ["en", "sk"]);
    assert!(api.is_supported("sk") && !api.is_supported("SK"));
    assert_eq!(api.fallback_mode(), FallbackMode::Any);
    assert_eq!(api.fallback_locale().as_deref(), Some("en"));
    assert!(!api.strict_locales());
    assert_eq!(api.current_locale(), "en");

    let names = map([("en", "Investing"), ("sk", "Investovanie")]);
    assert_eq!(api.translate(&names).as_deref(), Some("Investing"));
    assert_eq!(
        api.using_locale("sk", || api.translate(&names)).as_deref(),
        Some("Investovanie")
    );
    assert_eq!(api.translate(&map([("de", "D")])).as_deref(), Some("D"));
    assert_eq!(
        api.resolve(&map([("de", "D")]), &Resolve::new().mode(FallbackMode::Fallback)),
        None
    );
    assert_eq!(
        api.resolve_value(&json!({"sk": "S"}), &Resolve::new().locale("de").fallback_locale("sk"))
            .as_deref(),
        Some("S")
    );
    assert_eq!(
        api.from_map([("en", Some("A")), ("sk", None), ("de", Some("B"))]),
        map([("en", "A")])
    );
    assert_eq!(api.from_input(&json!("Hello")), map([("en", "Hello")]));
    assert_eq!(api.ensure_locale("de", false)?, "de");
    assert!(matches!(
        api.ensure_locale("de", true),
        Err(TranslatableError::UnsupportedLocale { .. })
    ));
    assert!(matches!(
        api.ensure_locale("e", false),
        Err(TranslatableError::InvalidLocale { .. })
    ));
    assert!(format!("{:?}", TranslatableManager::from_config(TranslatableConfig::defaults())).contains("en"));
    Ok(())
}

#[test]
fn the_configuration_reads_the_php_env_names() {
    let config = TranslatableConfig::defaults();
    assert_eq!(config.locales, ["en", "sk"]);
    assert_eq!(config.fallback, FallbackMode::Any);
    assert_eq!(config.fallback_locale, None);
    assert!(!config.strict_locales);

    assert_eq!("none".parse::<FallbackLocale>(), Ok(FallbackLocale::None));
    assert_eq!(" NONE ".parse::<FallbackLocale>(), Ok(FallbackLocale::None));
    assert_eq!(
        "pt-BR".parse::<FallbackLocale>(),
        Ok(FallbackLocale::Locale("pt-BR".to_owned()))
    );
    assert!("en US".parse::<FallbackLocale>().is_err());
    assert_eq!(FallbackLocale::None.to_string(), "none");
    assert_eq!(FallbackLocale::Locale("sk".to_owned()).to_string(), "sk");

    let config = TranslatableConfig {
        fallback_locale: Some(FallbackLocale::None),
        ..TranslatableConfig::defaults()
    };
    assert_eq!(config.effective_fallback_locale(), None);
    let config = TranslatableConfig {
        fallback_locale: Some(FallbackLocale::Locale("sk".to_owned())),
        ..TranslatableConfig::defaults()
    };
    assert_eq!(config.effective_fallback_locale().as_deref(), Some("sk"));

    assert_eq!("fallback".parse::<FallbackMode>(), Ok(FallbackMode::Fallback));
    assert!("sometimes".parse::<FallbackMode>().is_err());
    assert_eq!(FallbackMode::None.to_string(), "none");
}

fn strict_any() -> Application {
    configure()
        .with_envs([
            ("TRANSLATABLE_FALLBACK", "fallback"),
            ("TRANSLATABLE_STRICT_LOCALES", "true"),
            ("TRANSLATABLE_FALLBACK_LOCALE", "sk"),
            ("TRANSLATABLE_LOCALES", "en,sk,pt-BR"),
        ])
        .create()
}

#[laravel::test(app = strict_any)]
async fn the_environment_configures_the_api(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let api = translatable().await?;
    assert_eq!(api.supported(), ["en", "sk", "pt-BR"]);
    assert_eq!(api.fallback_mode(), FallbackMode::Fallback);
    assert_eq!(api.fallback_locale().as_deref(), Some("sk"));
    assert!(api.strict_locales());
    assert!(api.check(&map([("de", "x")])).is_err());
    Ok(())
}

/// Boots an app with `name=value` and returns the boot error's message.
async fn refused(name: &'static str, value: &'static str) -> String {
    // A blank value is unset, so the app fallback locale applies.
    let app = configure()
        .with_envs([("TRANSLATABLE_FALLBACK_LOCALE", ""), (name, value)])
        .create();
    match app.boot().await {
        Ok(()) => panic!("{name}={value} booted"),
        Err(error) => error.to_string(),
    }
}

#[tokio::test]
async fn a_malformed_supported_locale_stops_the_boot() {
    let message = refused("TRANSLATABLE_LOCALES", "en,en US").await;
    assert!(message.contains("TRANSLATABLE_LOCALES[1]"), "{message}");
}

#[tokio::test]
async fn a_malformed_app_fallback_locale_stops_the_boot() {
    let message = refused("APP_FALLBACK_LOCALE", "e").await;
    assert!(message.contains("APP_FALLBACK_LOCALE"), "{message}");
}

#[laravel::test(app = unset_fallback)]
async fn an_unset_fallback_locale_follows_the_app(app: Application) -> laravel::Result<()> {
    let _ = &app;
    assert_eq!(translatable().await?.fallback_locale().as_deref(), Some("sk"));
    Ok(())
}

fn unset_fallback() -> Application {
    configure()
        .with_envs([("TRANSLATABLE_FALLBACK_LOCALE", ""), ("APP_FALLBACK_LOCALE", "sk")])
        .create()
}

#[test]
#[should_panic(expected = "TRANSLATABLE_FALLBACK_LOCALE")]
fn a_malformed_fallback_locale_stops_the_app() {
    let _ = configure()
        .with_envs([("TRANSLATABLE_FALLBACK_LOCALE", "en US")])
        .create();
}

#[test]
#[should_panic(expected = "TRANSLATABLE_FALLBACK")]
fn an_unknown_fallback_mode_stops_the_app() {
    let _ = configure().with_envs([("TRANSLATABLE_FALLBACK", "sometimes")]).create();
}

#[derive(Serialize)]
struct TopicResource {
    #[serde(serialize_with = "translatable_for_rust_laravel::serialize_resolved")]
    name: Translations,
    #[serde(serialize_with = "translatable_for_rust_laravel::serialize_resolved_option")]
    description: Option<Translations>,
}

#[laravel::test(app = create)]
async fn a_resource_serializes_the_current_locale(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let topic = create!(Topic {
        name: map([("en", "Investing"), ("sk", "Investovanie")]),
        ..
    })
    .await?;
    let resource = TopicResource {
        name: topic.name.clone(),
        description: topic.description.clone(),
    };
    assert_eq!(
        serde_json::to_value(&resource)?,
        json!({"name": "Investing", "description": null})
    );
    locale::set("sk");
    assert_eq!(serde_json::to_value(&resource)?["name"], "Investovanie");
    let resource = TopicResource {
        name: map([("de", "D")]),
        description: Some(map([("en", "E")])),
    };
    assert_eq!(
        serde_json::to_value(&resource)?,
        json!({"name": "D", "description": "E"})
    );
    // The model itself serializes the stored maps.
    assert_eq!(
        serde_json::to_value(&topic)?["name"],
        json!({"en": "Investing", "sk": "Investovanie"})
    );
    Ok(())
}

#[laravel::test(app = with_routes)]
async fn the_filled_rule_needs_one_locale(app: Application) -> laravel::Result<()> {
    app.post("/api/topics")
        .json(json!({"name": {"en": "Investing", "sk": null, "xx": "dropped"}}))
        .await
        .assert_ok()
        .assert_see(r#"{"en":"Investing"}"#);
    app.post("/api/topics")
        .json(json!({"name": {"en": "", "sk": null}}))
        .await
        .assert_invalid(&["name"]);
    app.post("/api/topics")
        .json(json!({"name": {"en": "far too long for it"}}))
        .await
        .assert_invalid(&["name.en"]);
    let response = app.post("/api/topics").json(json!({"name": {"en": ""}})).await;
    response.assert_invalid(&["name"]);
    assert!(response.text().contains("At least one locale must be provided."));
    Ok(())
}

#[laravel::test(app = create)]
async fn the_scoped_locale_never_reaches_a_spawned_task(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let api = translatable().await?;
    let handle = api.using_locale("sk", || {
        assert_eq!(locale::current(), "sk");
        laravel::task::spawn(async { locale::current() })
    });
    assert_eq!(handle.await?, "en");
    assert_eq!(locale::current(), "en");
    // A malformed locale is ignored.
    assert_eq!(api.using_locale("../x", locale::current), "en");
    Ok(())
}

#[laravel::test(app = create)]
async fn a_host_api_replaces_the_whole_surface(app: Application) -> laravel::Result<()> {
    struct OnlyGerman;
    impl TranslatableApi for OnlyGerman {
        fn supported(&self) -> Vec<String> {
            vec!["de".to_owned()]
        }
        fn fallback_mode(&self) -> FallbackMode {
            FallbackMode::None
        }
        fn fallback_locale(&self) -> Option<String> {
            None
        }
        fn strict_locales(&self) -> bool {
            true
        }
    }
    app.swap_as(Arc::new(OnlyGerman) as Arc<dyn TranslatableApi>);
    let mut topic = create!(common::QuietTopic {
        name: map([("en", "Investing")]),
        ..
    })
    .await?;
    assert!(
        topic
            .set_translation(common::QuietTopic::name, "sk", Some("x"))
            .await
            .is_err()
    );
    topic.set_translation(common::QuietTopic::name, "de", Some("D")).await?;
    assert_eq!(
        topic.missing_locales(common::QuietTopic::name).await?,
        Vec::<String>::new()
    );
    Ok(())
}

/// A host API whose current locale is its own (`sk`), not the toolkit's.
struct SlovakFirst;

impl TranslatableApi for SlovakFirst {
    fn supported(&self) -> Vec<String> {
        vec!["en".to_owned(), "sk".to_owned()]
    }
    fn fallback_mode(&self) -> FallbackMode {
        FallbackMode::None
    }
    fn fallback_locale(&self) -> Option<String> {
        None
    }
    fn strict_locales(&self) -> bool {
        false
    }
    fn current_locale(&self) -> String {
        "sk".to_owned()
    }
}

#[laravel::test(app = create)]
async fn models_read_the_current_locale_of_a_host_api(app: Application) -> laravel::Result<()> {
    app.swap_as(Arc::new(SlovakFirst) as Arc<dyn TranslatableApi>);
    let topic = create!(Topic {
        name: map([("en", "Investing"), ("sk", "Investovanie")]),
        ..
    })
    .await?;
    let api = translatable().await?;
    assert_eq!(api.translate(&topic.name).as_deref(), Some("Investovanie"));
    assert_eq!(topic.translation(Topic::name).await?.as_deref(), Some("Investovanie"));
    assert_eq!(
        topic.translated_or_null(Topic::name).await?.as_deref(),
        Some("Investovanie")
    );
    let only_english = create!(Topic {
        name: map([("en", "Saving")]),
        ..
    })
    .await?;
    assert!(!only_english.has_translation(Topic::name, None).await?);
    // An explicit `using_locale` still wins over the host's locale.
    let english = api.using_locale("en", || topic.translation(Topic::name));
    assert_eq!(english.await?.as_deref(), Some("Investing"));
    Ok(())
}
