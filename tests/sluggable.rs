//! Slugs on translatable columns: sluggable reads and writes `Translations` through its locale-map
//! seam, and takes its locales from this crate.

mod common;

use std::sync::Arc;

use common::{Topic, configure, create, map};
use laravel::model::create;
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::locale;
use sluggable_for_rust_laravel::{ModelSlugs, SlugLocales, Sluggable};
use translatable_for_rust_laravel::{HasTranslations, SupportedLocales};

struct Three;

impl SupportedLocales for Three {
    fn supported(&self) -> Vec<String> {
        vec!["en".to_owned(), "sk".to_owned(), "de".to_owned()]
    }
}

fn three_locales() -> Application {
    configure()
        .with_services(|app| {
            app.instance_as(Arc::new(Three) as Arc<dyn SupportedLocales>);
        })
        .create()
}

fn no_fallback() -> Application {
    configure()
        .with_envs([("TRANSLATABLE_FALLBACK_LOCALE", "none")])
        .create()
}

#[laravel::test(app = create)]
async fn each_locale_gets_its_own_slug(app: Application) -> laravel::Result<()> {
    let _ = &app;
    locale::set("sk");
    let topic = create!(Topic {
        name: map([("en", "Investing Basics"), ("sk", "Základy investovania")]),
        ..
    })
    .await?;
    assert_eq!(
        topic.slug,
        Some(map([("en", "investing-basics"), ("sk", "zaklady-investovania")]))
    );
    assert_eq!(
        topic.translation(Topic::slug).await?.as_deref(),
        Some("zaklady-investovania")
    );

    let twin = create!(Topic {
        name: map([("en", "Investing Basics"), ("sk", "Iné")]),
        ..
    })
    .await?;
    assert_eq!(twin.slug, Some(map([("en", "investing-basics-2"), ("sk", "ine")])));

    let found = ModelSlugs::<Topic>::new()
        .find_by_slug("investing-basics-2", None, Some("en"))
        .await?
        .map(|topic| topic.id);
    assert_eq!(found, Some(twin.id));
    assert_eq!(
        Topic::find_by_slug("zaklady-investovania").await?.map(|topic| topic.id),
        Some(topic.id)
    );
    Ok(())
}

#[laravel::test(app = create)]
async fn a_new_locale_gets_a_slug_on_update(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let mut topic = create!(Topic {
        name: map([("en", "Investing")]),
        ..
    })
    .await?;
    topic.set_translation(Topic::name, "sk", Some("Investovanie")).await?;
    assert_eq!(topic.slug, Some(map([("en", "investing"), ("sk", "investovanie")])));
    Ok(())
}

#[laravel::test(app = create)]
async fn sluggable_uses_this_crates_locales(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let locales = laravel::resolve::<dyn SlugLocales>().await?;
    assert_eq!(locales.supported(), ["en", "sk"]);
    assert_eq!(locales.fallback().as_deref(), Some("en"));
    locale::set("sk");
    assert_eq!(locales.current(), "sk");
    Ok(())
}

#[laravel::test(app = three_locales)]
async fn a_host_supported_locales_binding_reaches_slugs(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let locales = laravel::resolve::<dyn SlugLocales>().await?;
    assert_eq!(locales.supported(), ["en", "sk", "de"]);
    let topic = create!(Topic {
        name: map([("en", "Investing"), ("de", "Investieren")]),
        ..
    })
    .await?;
    assert_eq!(topic.slug, Some(map([("en", "investing"), ("de", "investieren")])));
    assert_eq!(topic.missing_locales(Topic::name).await?, ["sk"]);
    Ok(())
}

#[laravel::test(app = no_fallback)]
async fn no_fallback_locale_is_no_slug_fallback(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let locales = laravel::resolve::<dyn SlugLocales>().await?;
    assert_eq!(locales.fallback(), None);
    let topic = create!(Topic {
        name: map([("sk", "Dane")]),
        ..
    })
    .await?;
    assert_eq!(
        topic.translation_in(Topic::name, "en", true).await?.as_deref(),
        Some("Dane")
    );
    Ok(())
}
