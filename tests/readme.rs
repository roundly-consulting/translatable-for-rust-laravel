//! The README's usage example, run as written.

#![allow(missing_docs)] // A host-style model, as the README writes it.

mod common;

use common::create;
use laravel::model::{create, model};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use package_toolkit_for_rust_laravel::locale;
use translatable_for_rust_laravel::{HasTranslations, TranslatableColumn, Translations, translatable};

// README: start
#[model(table = "topics")]
pub struct Topic {
    pub id: i64,
    pub name: Translations,
    pub description: Option<Translations>,
    pub slug: Option<Translations>,
    pub code: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl HasTranslations for Topic {
    fn translatable() -> Vec<TranslatableColumn<Self>> {
        vec![Topic::name.into(), Topic::description.into()]
    }
}

async fn example() -> laravel::Result<()> {
    // Untrusted request input: only supported locales and non-blank strings survive.
    let input = serde_json::json!({"en": "Investing", "sk": "Investovanie", "xx": "dropped"});
    let name = translatable().await?.from_input(&input);
    let mut topic = create!(Topic { name, .. }).await?;

    locale::set("sk");
    assert_eq!(topic.translation(Topic::name).await?.as_deref(), Some("Investovanie"));
    assert_eq!(
        topic.translation_in(Topic::name, "de", true).await?.as_deref(),
        Some("Investing")
    ); // fallback

    topic.set_translation(Topic::description, "en", Some("A guide")).await?; // saved
    assert_eq!(topic.missing_locales(Topic::description).await?, ["sk"]);
    assert!((topic.translation_completeness().await? - 0.75).abs() < f64::EPSILON);

    let found = Topic::query()
        .filter(Topic::where_locale(Topic::name, "Investovanie", Some("sk"))?)
        .first()
        .await?;
    assert_eq!(found.map(|found| found.id), Some(topic.id));
    Ok(())
}
// README: end

#[laravel::test(app = create)]
async fn the_readme_example_works(app: Application) -> laravel::Result<()> {
    let _ = &app;
    example().await
}
