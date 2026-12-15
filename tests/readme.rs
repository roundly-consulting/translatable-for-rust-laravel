//! The README's usage example, run as written.

#![allow(missing_docs)] // A host-style model, as the README writes it.

mod common;

use laravel::testing::prelude::*;

// README: start
use laravel::model::{create, model};
use serde_json::json;
use translatable_for_rust_laravel::{HasTranslations, TranslatableColumn, Translations, locale, translatable};

#[model(table = "topics")]
pub struct Topic {
    pub id: i64,
    pub name: Translations,
    pub description: Option<Translations>,
}

impl HasTranslations for Topic {
    fn translatable() -> Vec<TranslatableColumn<Self>> {
        vec![Topic::name.into(), Topic::description.into()]
    }
}

async fn example() -> laravel::Result<Option<Topic>> {
    // Untrusted request input: only supported locales and non-blank strings survive.
    let input = json!({"en": "Investing", "sk": "Investovanie", "xx": "dropped"});
    let name = translatable().await?.from_input(&input);
    let mut topic = create!(Topic { name, .. }).await?;

    locale::set("sk");
    topic.translation(Topic::name).await?; // Some("Investovanie")
    topic.translation_in(Topic::name, "de", true).await?; // Some("Investing"), the fallback

    topic.set_translation(Topic::description, "en", Some("A guide")).await?; // saved
    topic.missing_locales(Topic::description).await?; // ["sk"]
    topic.translation_completeness().await?; // 0.75

    let found = Topic::query()
        .filter(Topic::where_locale(Topic::name, "Investovanie", Some("sk"))?)
        .first()
        .await?;
    Ok(found)
}
// README: end

#[laravel::test(app = common::create)]
async fn the_readme_example_works(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let found = example().await?.expect("the topic");
    assert_eq!(found.name, common::map([("en", "Investing"), ("sk", "Investovanie")]));
    assert_eq!(found.description, Some(common::map([("en", "A guide")])));
    assert_eq!(found.translation(Topic::name).await?.as_deref(), Some("Investovanie"));
    assert_eq!(
        found.translation_in(Topic::name, "de", true).await?.as_deref(),
        Some("Investing")
    );
    assert_eq!(found.missing_locales(Topic::description).await?, ["sk"]);
    assert!((found.translation_completeness().await? - 0.75).abs() < f64::EPSILON);
    Ok(())
}

/// The README's usage block is the code above, line for line, so it can't drift into code that
/// doesn't compile.
#[test]
fn the_readme_example_is_the_tested_code() {
    let readme = include_str!("../README.md");
    let usage = readme.split("## Usage").nth(1).expect("a usage section");
    let block = usage
        .split("```rust\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("a rust block");
    let test = include_str!("readme.rs");
    let tested = test
        .split("// README: start\n")
        .nth(1)
        .and_then(|rest| rest.split("// README: end").next())
        .expect("the README markers");
    assert_eq!(block, tested);
}
