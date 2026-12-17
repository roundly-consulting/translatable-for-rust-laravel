<!-- roundly-hero:start -->
<p align="center">
  <a href="https://roundly-consulting.com/open-source/docs/translatable-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=translatable-for-rust-laravel">
    <img src="https://raw.githubusercontent.com/roundly-consulting/translatable-for-rust-laravel/main/art/hero.png" alt="Translatable for Rust Laravel — Roundly open source" width="100%">
  </a>
</p>
<!-- roundly-hero:end -->

<!-- roundly-badges:start -->
<p align="center">
  <a href="https://crates.io/crates/translatable-for-rust-laravel"><img src="https://img.shields.io/crates/v/translatable-for-rust-laravel?style=flat-square&label=release" alt="Latest release"></a>
  <a href="https://docs.rs/translatable-for-rust-laravel"><img src="https://img.shields.io/docsrs/translatable-for-rust-laravel?style=flat-square&label=docs.rs" alt="docs.rs"></a>
  <a href="https://github.com/roundly-consulting/translatable-for-rust-laravel/actions/workflows/run-tests.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/translatable-for-rust-laravel/run-tests.yml?branch=main&style=flat-square&label=tests" alt="Tests"></a>
  <a href="https://github.com/roundly-consulting/translatable-for-rust-laravel/actions/workflows/lint.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/translatable-for-rust-laravel/lint.yml?branch=main&style=flat-square&label=lint" alt="Lint"></a>
  <a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/donate-support%20our%20open%20source-F24E29?style=flat-square&logo=stripe&logoColor=white" alt="Donate"></a>
  <a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/patreon-become%20a%20patron-F96854?style=flat-square&logo=patreon&logoColor=white" alt="Patreon"></a>
  <a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=translatable-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=flat-square&logo=bitcoin&logoColor=white" alt="Crypto"></a>
</p>
<!-- roundly-badges:end -->

# Translatable for Rust Laravel

Per-locale model attributes for Laravel Rust: a JSON locale map per column, read through a
fallback chain (requested locale, fallback locale, any locale), with locale-guarded writes,
per-locale queries and search, translation status, and per-locale slugs through
`sluggable-for-rust-laravel`. The Rust twin of `translatable-for-laravel`, with the same storage
format.

## Installation

Requires Rust 1.99 and Laravel Rust 0.4.

```bash
cargo add translatable-for-rust-laravel
cargo add sluggable-for-rust-laravel   # its provider runs first
```

Your app's own `laravel-rust` driver feature (`database-sqlite`, `database-postgres` or
`database-mysql`) completes the build: the crate's `sqlite` / `postgres` / `mysql` features are for
standalone builds, tests and docs.rs only. Register `SluggableServiceProvider`, then
`TranslatableServiceProvider`, and back each translatable column with `table.json(..)`.

## Usage

```rust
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
```

<!-- roundly-docs:start -->
## Documentation

The full documentation (configuration, every feature and its API, and testing) lives on our
website: **[roundly-consulting.com/open-source/docs/translatable-for-rust-laravel](https://roundly-consulting.com/open-source/docs/translatable-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=translatable-for-rust-laravel)**

Release notes are in [CHANGELOG.md](CHANGELOG.md). To contribute, see the
[contributing guide](https://github.com/roundly-consulting/.github/blob/main/CONTRIBUTING.md).
<!-- roundly-docs:end -->

<!-- roundly-support:start -->
## Support our work

This crate is free and open source, built and maintained by
[Roundly Consulting](https://roundly-consulting.com/open-source?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=translatable-for-rust-laravel).
If it saves you time, please consider supporting our open-source work — a one-time donation, a
monthly pledge on Patreon or a crypto donation helps fund maintenance, new features and new
packages.

<a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/Donate-Support%20Roundly%20open%20source-F24E29?style=for-the-badge&logo=stripe&logoColor=white" alt="Donate to Roundly open source"></a>
<a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/Patreon-Become%20a%20patron-F96854?style=for-the-badge&logo=patreon&logoColor=white" alt="Become a patron on Patreon"></a>
<a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=translatable-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/Crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=for-the-badge&logo=bitcoin&logoColor=white" alt="Donate crypto: BTC, ETH, BNB or SOL"></a>
<!-- roundly-support:end -->

## License

The MIT License (MIT). See [LICENSE.md](LICENSE.md).
