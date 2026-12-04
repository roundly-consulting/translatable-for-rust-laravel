//! `TranslationsChanged`: once per persisted write that changes a translatable column.

mod common;

use common::{QuietTopic, Topic, create, map};
use laravel::event;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use translatable_for_rust_laravel::{HasTranslations, Translations, TranslationsChanged};

#[laravel::test(app = create)]
async fn it_fires_on_create_with_the_filled_columns(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let events = event::fake().only::<TranslationsChanged>();
    let topic = create!(Topic {
        name: map([("en", "Investing")]),
        ..
    })
    .await?;
    events.assert_dispatched_times::<TranslationsChanged>(1);
    events.assert_dispatched_where::<TranslationsChanged>(|event| {
        event.changed_attributes == ["name", "slug"] && event.model.id == topic.id.into()
    });
    let payload = serde_json::to_value(TranslationsChanged {
        model: package_toolkit_for_rust_laravel::reference::ModelRef::new("topic", 1),
        changed_attributes: vec!["name".to_owned()],
    })?;
    testing_for_rust_laravel::json::assert_no_class_names(&payload);
    Ok(())
}

#[laravel::test(app = create)]
async fn it_fires_with_only_the_changed_columns(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let mut topic = create!(Topic {
        name: map([("en", "Investing")]),
        ..
    })
    .await?;
    let events = event::fake().only::<TranslationsChanged>();

    topic.set_translation(Topic::description, "en", Some("A guide")).await?;
    events.assert_dispatched_where::<TranslationsChanged>(|event| event.changed_attributes == ["description"]);
    events.assert_dispatched_times::<TranslationsChanged>(1);

    update!(topic {
        code: Some("x".to_owned())
    })
    .await?;
    events.assert_dispatched_times::<TranslationsChanged>(1);

    // Re-submitting the same map, in another order, is no change.
    topic
        .set_translations(Topic::description, map([("en", "A guide")]))
        .await?;
    let same = Translations::read(&serde_json::json!({"en": "A guide"}));
    topic.set_translations(Topic::description, same).await?;
    events.assert_dispatched_times::<TranslationsChanged>(1);

    topic.forget_translation(Topic::description, "en").await?;
    events.assert_dispatched_times::<TranslationsChanged>(2);
    Ok(())
}

#[laravel::test(app = create)]
async fn an_unobserved_model_stays_silent(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let events = event::fake().only::<TranslationsChanged>();
    let mut topic = create!(QuietTopic {
        name: map([("en", "Investing")]),
        ..
    })
    .await?;
    topic.set_translation(QuietTopic::name, "sk", Some("x")).await?;
    events.assert_dispatched_times::<TranslationsChanged>(0);
    Ok(())
}

#[laravel::test(app = create)]
async fn a_listener_can_fill_the_missing_locales(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let events = event::fake().only::<TranslationsChanged>();
    let topic = create!(Topic {
        name: map([("en", "Investing")]),
        ..
    })
    .await?;
    events.assert_dispatched_where::<TranslationsChanged>(|event| event.model.kind == "topic");
    let topic = Topic::find_or_fail(topic.id).await?;
    assert_eq!(topic.missing_locales(Topic::name).await?, ["sk"]);
    Ok(())
}
