//! The locale scopes and the per-locale search: guarded locales and fields, qualified columns,
//! literal search terms.

mod common;

use common::{Tag, Topic, create, map};
use laravel::db::col;
use laravel::model::create;
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::locale;
use translatable_for_rust_laravel::data::TranslationSearch;
use translatable_for_rust_laravel::{HasTranslations, TranslatableError, translatable};

async fn names(condition: laravel::db::Condition) -> laravel::Result<Vec<String>> {
    let mut topics = Topic::query().filter(condition).get().await?;
    topics.sort_by_key(|topic| topic.id);
    Ok(topics
        .iter()
        .map(|topic| {
            topic
                .name
                .get("en")
                .or_else(|| topic.name.get("sk"))
                .unwrap_or("")
                .to_owned()
        })
        .collect())
}

async fn seed() -> laravel::Result<()> {
    create!(Topic {
        name: map([("en", "Investing"), ("sk", "Investovanie")]),
        ..
    })
    .await?;
    create!(Topic {
        name: map([("en", "Saving")]),
        ..
    })
    .await?;
    create!(Topic {
        name: map([("sk", "Dane"), ("pt-BR", "Impostos")]),
        ..
    })
    .await?;
    Ok(())
}

#[laravel::test(app = create)]
async fn the_locale_scopes_match_per_locale(app: Application) -> laravel::Result<()> {
    let _ = &app;
    seed().await?;
    assert_eq!(
        names(Topic::where_locale(Topic::name, "Saving", Some("en"))?).await?,
        ["Saving"]
    );
    assert_eq!(
        names(Topic::where_locale(Topic::name, "Investing", None)?).await?,
        ["Investing"]
    );
    assert_eq!(
        names(Topic::where_has_locale(Topic::name, Some("sk"))?).await?,
        ["Investing", "Dane"]
    );
    assert_eq!(
        names(Topic::where_missing_locale(Topic::name, Some("sk"))?).await?,
        ["Saving"]
    );
    assert_eq!(
        names(Topic::where_locale(Topic::name, "Impostos", Some("pt-BR"))?).await?,
        ["Dane"]
    );

    locale::set("sk");
    assert_eq!(
        names(Topic::where_has_locale(Topic::name, None)?).await?,
        ["Investing", "Dane"]
    );
    assert_eq!(
        names(Topic::where_missing_locale(Topic::name, None)?).await?,
        ["Saving"]
    );
    Ok(())
}

#[laravel::test(app = create)]
async fn the_scopes_qualify_the_column_on_a_join(app: Application) -> laravel::Result<()> {
    let _ = &app;
    seed().await?;
    let saving = Topic::query()
        .filter(Topic::where_locale(Topic::name, "Saving", Some("en"))?)
        .first()
        .await?
        .map(|topic| topic.id);
    create!(Tag {
        name: map([("en", "Investing")]),
        topic_id: saving,
    })
    .await?;
    let topics = Topic::query()
        .join("tags", col("tags.topic_id").eq(col("topics.id")))
        .filter(Topic::where_locale(Topic::name, "Saving", Some("en"))?)
        .filter(Tag::where_locale(Tag::name, "Investing", Some("en"))?)
        .get()
        .await?;
    assert_eq!(topics.len(), 1);
    Ok(())
}

#[test]
fn hostile_locales_never_reach_the_sql() {
    for locale in ["en') or 1=1 --", "en\n", "en.\"x\"", "*", "en US"] {
        let error = Topic::where_locale(Topic::name, "x", Some(locale)).unwrap_err();
        assert!(matches!(error, TranslatableError::InvalidLocale { .. }), "{locale:?}");
        assert!(Topic::where_has_locale(Topic::name, Some(locale)).is_err());
        assert!(Topic::where_missing_locale(Topic::name, Some(locale)).is_err());
    }
    let unlisted = Topic::translatable_column("name").unwrap();
    assert!(Tag::where_locale(Tag::name, "x", Some("en")).is_ok());
    assert!(Topic::where_locale(unlisted, "x", Some("en")).is_ok());
}

#[laravel::test(app = create)]
async fn the_search_is_literal_and_case_insensitive(app: Application) -> laravel::Result<()> {
    let _ = &app;
    for name in ["100% pure", "100 pure", "a_b", "axb", r"back\slash", "Investing"] {
        create!(Topic {
            name: map([("en", name)]),
            ..
        })
        .await?;
    }
    let api = translatable().await?;
    let search = |term: &str| api.search_in::<Topic>(&TranslationSearch::new(["name", "description"], term));

    assert_eq!(names(search("%")?).await?, ["100% pure"]);
    assert_eq!(names(search("_")?).await?, ["a_b"]);
    assert_eq!(names(search(r"\")?).await?, [r"back\slash"]);
    assert_eq!(names(search("INVEST")?).await?, ["Investing"]);
    assert_eq!(names(search("nothing")?).await?, [] as [std::string::String; 0]);

    assert_eq!(
        names(api.search_in::<Topic>(&TranslationSearch::new(Vec::<String>::new(), "a"))?).await?,
        [] as [std::string::String; 0]
    );
    let error = api
        .search_in::<Topic>(&TranslationSearch::new(["name\n"], "a"))
        .unwrap_err();
    assert!(matches!(error, TranslatableError::InvalidIdentifier { .. }));
    assert!(
        api.search("topics", &TranslationSearch::new(["name; drop"], "a"))
            .is_err()
    );
    Ok(())
}

#[laravel::test(app = create)]
async fn a_search_with_no_supported_locale_matches_nothing(app: Application) -> laravel::Result<()> {
    struct NoLocales;
    impl translatable_for_rust_laravel::SupportedLocales for NoLocales {
        fn supported(&self) -> Vec<String> {
            Vec::new()
        }
    }
    create!(Topic {
        name: map([("en", "Investing")]),
        ..
    })
    .await?;
    let api = translatable_for_rust_laravel::TranslatableManager::new(
        translatable_for_rust_laravel::TranslatableConfig::defaults(),
        std::sync::Arc::new(NoLocales),
    );
    let _ = &app;
    let api: &dyn translatable_for_rust_laravel::TranslatableApi = &api;
    assert_eq!(
        names(api.search_in::<Topic>(&TranslationSearch::new(["name"], "Invest"))?).await?,
        [] as [std::string::String; 0]
    );
    assert!(
        api.search_in::<Topic>(&TranslationSearch::new(["bad field"], "x"))
            .is_err()
    );
    Ok(())
}
