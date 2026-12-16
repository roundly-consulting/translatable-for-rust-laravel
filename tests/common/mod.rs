//! Host fixtures: test models on `topics` and `tags`, and the test application.

#![allow(dead_code)]

use laravel::event::Dispatcher;
use laravel::foundation::ApplicationBuilder;
use laravel::model::{Changes, Draft, Hooks, model};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use sluggable_for_rust_laravel::{SlugDefinition, SlugOptions, Sluggable, SluggableServiceProvider};
use translatable_for_rust_laravel::{
    FallbackMode, HasTranslations, TranslatableColumn, TranslatableServiceProvider, Translations, observe,
};

laravel::db::migrations!(fn fixture_migrations = "tests/migrations");

pub const DIR: &str = env!("CARGO_MANIFEST_DIR");

/// A translatable model with a per-locale slug, observed for `TranslationsChanged`.
#[model(table = "topics", morph = "topic", hooks)]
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
        vec![Topic::name.into(), Topic::description.into(), Topic::slug.into()]
    }
}

impl sluggable_for_rust_laravel::SoftDeletable for Topic {}

impl Sluggable for Topic {
    fn slug_options() -> SlugOptions<Self> {
        SlugOptions::new([SlugDefinition::new(Topic::slug).from(Topic::name)])
    }
}

impl Hooks for Topic {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        sluggable_for_rust_laravel::creating(draft).await
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        sluggable_for_rust_laravel::updating(self, changes).await
    }
}

/// The same table, not observed, with its own fallback settings and the slug out of the status.
#[model(table = "topics", morph = "quiet_topic")]
pub struct QuietTopic {
    pub id: i64,
    pub name: Translations,
    pub description: Option<Translations>,
    pub slug: Option<Translations>,
    pub code: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl HasTranslations for QuietTopic {
    fn translatable() -> Vec<TranslatableColumn<Self>> {
        vec![
            QuietTopic::name.into(),
            QuietTopic::description.into(),
            QuietTopic::slug.into(),
        ]
    }

    fn translatable_fallback_mode() -> Option<FallbackMode> {
        Some(FallbackMode::Fallback)
    }

    fn translatable_fallback_locale() -> Option<&'static str> {
        Some("sk")
    }

    fn translation_status_excludes() -> Vec<&'static str> {
        vec!["slug"]
    }
}

/// A second table with a `name` column, for joins.
#[model(table = "tags", morph = "tag")]
pub struct Tag {
    pub id: i64,
    pub name: Translations,
    pub topic_id: Option<i64>,
}

impl HasTranslations for Tag {
    fn translatable() -> Vec<TranslatableColumn<Self>> {
        vec![Tag::name.into()]
    }
}

/// A map from pairs.
pub fn map<const N: usize>(pairs: [(&str, &str); N]) -> Translations {
    Translations::from_pairs(pairs).unwrap()
}

/// SQLite in memory, unless the run names a database (the PostgreSQL / MySQL CI legs).
pub fn database() -> Vec<(&'static str, &'static str)> {
    if std::env::var_os("DB_CONNECTION").is_some() {
        Vec::new()
    } else {
        vec![("DB_CONNECTION", "sqlite"), ("DATABASE_URL", "sqlite::memory:")]
    }
}

pub fn observe_all(events: &mut Dispatcher) {
    observe::<Topic>(events);
    sluggable_for_rust_laravel::observe::<Topic>(events);
}

pub fn configure() -> ApplicationBuilder {
    testing_for_rust_laravel::app::configure(DIR, SluggableServiceProvider)
        .with_providers(|providers| {
            providers.add(TranslatableServiceProvider);
        })
        .with_envs(database())
        .with_envs([
            ("TRANSLATABLE_LOCALES", "en,sk"),
            ("TRANSLATABLE_FALLBACK_LOCALE", "en"),
        ])
        .with_migrations(fixture_migrations())
        .with_events(|events, _| observe_all(events))
        .refresh_database()
}

pub fn create() -> Application {
    configure().create()
}
