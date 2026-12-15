//! The host-model trait: reads through the fallback chain, in-memory writes persisted with
//! `update!`, locale guards, legacy rows and per-model settings.

mod common;

use common::{QuietTopic, Topic, configure, create, map};
use laravel::db::{self, Json, values};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::locale;
use serde_json::json;
use translatable_for_rust_laravel::data::TranslationChanges;
use translatable_for_rust_laravel::{HasTranslations, TranslatableError, Translations};

fn strict() -> Application {
    configure()
        .with_envs([("TRANSLATABLE_STRICT_LOCALES", "true")])
        .create()
}

fn sqlite() -> bool {
    std::env::var_os("DB_CONNECTION").is_none()
}

#[laravel::test(app = create)]
async fn a_map_round_trips_through_the_database(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let topic = create!(Topic {
        name: map([("sk", "Investovanie"), ("en", "Investing")]),
        ..
    })
    .await?;
    let loaded = Topic::find_or_fail(topic.id).await?;
    assert_eq!(loaded.name, map([("en", "Investing"), ("sk", "Investovanie")]));
    assert_eq!(loaded.description, None);
    if sqlite() {
        let stored: Vec<String> = db::table("topics").pluck("name").await?;
        assert_eq!(stored, vec![r#"{"sk":"Investovanie","en":"Investing"}"#.to_owned()]);
    }
    Ok(())
}

#[laravel::test(app = create)]
async fn reads_go_through_the_fallback_chain(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let topic = create!(Topic {
        name: map([("en", "Investing"), ("sk", "Investovanie")]),
        description: Some(map([("en", "A guide")])),
        ..
    })
    .await?;

    assert_eq!(topic.translation(Topic::name).await?.as_deref(), Some("Investing"));
    locale::set("sk");
    assert_eq!(topic.translation(Topic::name).await?.as_deref(), Some("Investovanie"));
    assert_eq!(topic.translation(Topic::description).await?.as_deref(), Some("A guide"));
    assert_eq!(topic.translated_or_null(Topic::description).await?, None);
    assert!(!topic.has_translation(Topic::description, None).await?);
    assert!(topic.has_translation(Topic::description, Some("en")).await?);

    assert_eq!(topic.translation_in(Topic::name, "de", false).await?, None);
    assert_eq!(
        topic.translation_in(Topic::name, "de", true).await?.as_deref(),
        Some("Investing")
    );
    assert_eq!(topic.all_translations().len(), 3);
    Ok(())
}

/// `using_locale` reaches the model's async readers: they take the locale when called, not when
/// polled after the scope has ended (PHP `usingLocale('sk', fn () => $topic->name)`).
#[laravel::test(app = create)]
async fn using_locale_reaches_the_model_readers(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let topic = create!(Topic {
        name: map([("en", "Investing"), ("sk", "Investovanie")]),
        description: Some(map([("en", "A guide")])),
        ..
    })
    .await?;
    let api = translatable_for_rust_laravel::translatable().await?;

    let name = api.using_locale("sk", || topic.translation(Topic::name)).await?;
    assert_eq!(name.as_deref(), Some("Investovanie"));
    let exact = api
        .using_locale("sk", || topic.translated_or_null(Topic::description))
        .await?;
    assert_eq!(exact, None);
    let has = api
        .using_locale("de", || topic.has_translation(Topic::description, None))
        .await?;
    assert!(!has);
    assert!(topic.has_translation(Topic::description, None).await?);
    Ok(())
}

#[laravel::test(app = create)]
async fn writes_save_the_changed_columns(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let mut topic = create!(Topic {
        name: map([("en", "Investing")]),
        ..
    })
    .await?;

    topic.set_translation(Topic::name, "sk", Some("Investovanie")).await?;
    topic.set_translation(Topic::description, "en", Some("A guide")).await?;
    topic.set_translation(Topic::name, "en", Some("")).await?;
    assert_eq!(topic.name, map([("sk", "Investovanie")]));

    let mut topic = Topic::find_or_fail(topic.id).await?;
    assert_eq!(topic.name, map([("sk", "Investovanie")]));
    assert_eq!(topic.description, Some(map([("en", "A guide")])));

    topic.forget_translation(Topic::name, "sk").await?;
    assert!(topic.name.is_empty());
    topic
        .set_translations(Topic::name, map([("en", "A"), ("sk", "B")]))
        .await?;
    topic.forget_all_translations(Topic::description).await?;
    assert_eq!(topic.description, Some(Translations::new()));
    topic
        .replace_translations(vec![("description".to_owned(), map([("en", "Guide")]))])
        .await?;
    topic
        .apply_translations(
            &TranslationChanges::new()
                .field("name", [("sk", Some("C".to_owned())), ("en", None)])
                .field("description", [("sk", Some("Sprievodca".to_owned()))]),
        )
        .await?;
    assert_eq!(topic.name, map([("sk", "C")]));
    assert_eq!(topic.description, Some(map([("en", "Guide"), ("sk", "Sprievodca")])));
    let stored = Topic::find_or_fail(topic.id).await?;
    assert_eq!(stored.name, topic.name);
    assert_eq!(stored.description, topic.description);

    // A larger update! takes a checked copy of the map.
    let mut name = topic.name.clone();
    name.set("en", Some("Investing"))?;
    translatable_for_rust_laravel::translatable().await?.check(&name)?;
    update!(topic {
        name: name,
        code: Some("inv".to_owned())
    })
    .await?;
    assert_eq!(
        Topic::find_or_fail(topic.id).await?.name,
        map([("sk", "C"), ("en", "Investing")])
    );
    Ok(())
}

#[laravel::test(app = create)]
async fn a_null_column_stays_null_when_cleared(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let mut topic = create!(Topic {
        name: map([("en", "Investing")]),
        ..
    })
    .await?;
    topic.forget_all_translations(Topic::description).await?;
    topic.forget_translation(Topic::description, "en").await?;
    assert_eq!(topic.description, None);
    assert_eq!(Topic::find_or_fail(topic.id).await?.description, None);
    Ok(())
}

#[laravel::test(app = create)]
async fn malformed_locales_and_unknown_columns_are_refused(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let mut topic = create!(Topic {
        name: map([("en", "Investing")]),
        ..
    })
    .await?;
    for locale in ["en US", "en\n", "<script>", "en'; drop table topics; --", ""] {
        let error = topic.set_translation(Topic::name, locale, Some("x")).await.unwrap_err();
        assert!(matches!(error, TranslatableError::InvalidLocale { .. }), "{locale:?}");
    }
    let error = topic
        .set_translations(Topic::name, {
            let mut map = Translations::new();
            map.set("en", Some("x")).unwrap();
            map
        })
        .await;
    assert!(error.is_ok());
    assert!(Translations::from_pairs([("en\n", "x")]).is_err());

    let error = topic
        .replace_translations(vec![("code".to_owned(), map([("en", "x")]))])
        .await
        .unwrap_err();
    assert!(matches!(error, TranslatableError::NotATranslatableAttribute { .. }));
    assert!(
        error
            .to_string()
            .starts_with("Attribute [code] is not declared translatable on [topic].")
    );
    let error = topic
        .apply_translations(&TranslationChanges::new().field("code", [("en", Some("x".to_owned()))]))
        .await
        .unwrap_err();
    assert!(matches!(error, TranslatableError::NotATranslatableAttribute { .. }));
    assert!(Topic::translatable_column("code").is_err());
    assert!(Topic::is_translatable_attribute("name"));
    assert_eq!(Topic::translatable_attributes(), vec!["name", "description", "slug"]);
    Ok(())
}

#[laravel::test(app = strict)]
async fn strict_locales_refuse_an_unsupported_locale(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let mut topic = create!(Topic {
        name: map([("en", "Investing")]),
        ..
    })
    .await?;
    let error = topic.set_translation(Topic::name, "de", Some("x")).await.unwrap_err();
    assert!(matches!(error, TranslatableError::UnsupportedLocale { .. }));
    assert_eq!(
        error.to_string(),
        "Locale [de] is not in the supported locales list and translatable.strict_locales is enabled."
    );
    let error = topic
        .set_translations(Topic::name, map([("en", "a"), ("de", "b")]))
        .await
        .unwrap_err();
    assert!(matches!(error, TranslatableError::UnsupportedLocale { .. }));
    topic.set_translation(Topic::name, "sk", Some("ok")).await?;
    Ok(())
}

#[laravel::test(app = create)]
async fn a_model_can_override_the_fallback_settings(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let topic = create!(QuietTopic {
        name: map([("de", "D"), ("sk", "S")]),
        description: Some(map([("de", "D")])),
        ..
    })
    .await?;
    assert_eq!(topic.translation(QuietTopic::name).await?.as_deref(), Some("S"));
    // `Fallback` mode stops after the fallback locale: no "any" step.
    assert_eq!(topic.translation(QuietTopic::description).await?, None);
    Ok(())
}

#[laravel::test(app = create)]
async fn legacy_rows_read_leniently(app: Application) -> laravel::Result<()> {
    let _ = &app;
    for value in [
        json!("legacy"),
        json!(5),
        json!({"en": true, "sk": "x", "de": ["nested"], "fr": 1.5}),
        json!(["a", "", "b"]),
    ] {
        db::table("topics").insert(values! { name: Json(value) }).await?;
    }
    let mut topics = Topic::query().get().await?;
    topics.sort_by_key(|topic| topic.id);
    let names: Vec<Vec<(String, String)>> = topics
        .iter()
        .map(|topic| {
            topic
                .name
                .iter()
                .map(|(locale, value)| (locale.to_owned(), value.to_owned()))
                .collect()
        })
        .collect();
    let pair = |locale: &str, value: &str| (locale.to_owned(), value.to_owned());
    assert_eq!(names[0], vec![]);
    assert_eq!(names[1], vec![]);
    let mut third = names[2].clone();
    third.sort();
    assert_eq!(third, vec![pair("fr", "1.5"), pair("sk", "x")]);
    assert_eq!(names[3], vec![pair("0", "a"), pair("2", "b")]);
    Ok(())
}

#[test]
fn translation_changes_read_and_write_field_locale_value_objects() {
    let body = r#"{"fields":{"name":{"sk":"Investovanie","en":null},"description":{"de":""}}}"#;
    let changes: TranslationChanges = serde_json::from_str(body).unwrap();
    assert_eq!(
        changes,
        TranslationChanges::new()
            .field("name", [("sk", Some("Investovanie".to_owned())), ("en", None)])
            .field("description", [("de", Some(String::new()))])
    );
    // Written back in the same shape and order.
    assert_eq!(serde_json::to_string(&changes).unwrap(), body);
    // The list form reads too.
    let listed: TranslationChanges = serde_json::from_value(
        json!({"fields": [["name", [["sk", "Investovanie"], ["en", null]]], ["description", [["de", ""]]]]}),
    )
    .unwrap();
    assert_eq!(listed, changes);
    // Anything else is refused.
    assert!(serde_json::from_value::<TranslationChanges>(json!({"fields": {"name": "x"}})).is_err());
    assert!(serde_json::from_value::<TranslationChanges>(json!({"fields": {"name": {"en": 5}}})).is_err());
    assert!(serde_json::from_value::<TranslationChanges>(json!({"fields": 5})).is_err());
}
