//! Translatable for Laravel Rust: locale-map attributes stored as one JSON object per column
//! (`{"en": "Investing", "sk": "Investovanie"}`), the same rows the PHP twin
//! `translatable-for-laravel` reads and writes.
//!
//! - [`Translations`] is the column type: an ordered locale map that reads legacy values the way
//!   PHP does and writes the JSON PHP writes.
//! - A fallback chain ([`FallbackMode`]): the requested locale, then the fallback locale, then the
//!   first available value, so content never renders blank.
//! - Locale-key validation, strict supported locales, translation status (missing locales,
//!   completeness, a status badge), per-locale query conditions and search, the
//!   [`FilledTranslations`] validation rule and the [`TranslationsChanged`] event.
//! - Per-locale slugs through `sluggable-for-rust-laravel`: a [`Translations`] column is a slug
//!   or source column, and sluggable uses this crate's locales.
//!
//! The API comes in layers that run the same code: the [`translatable()`] helper
//! ([`TranslatableApi`] from the container), [`TranslatableManager`] for dependency injection, and
//! the [`HasTranslations`] host trait on your models.
//!
//! ```ignore
//! Application::configure().with_providers(|providers| {
//!     providers.add(sluggable_for_rust_laravel::SluggableServiceProvider);
//!     providers.add(translatable_for_rust_laravel::TranslatableServiceProvider);
//! });
//! ```

use laravel::container::Inject;

mod column;
mod config;
mod contract;
pub mod data;
mod enums;
mod error;
mod events;
#[doc(hidden)]
pub mod guard;
mod locales;
mod manager;
mod php;
mod provider;
mod resolver;
mod rules;
mod status;
mod traits;
mod translations;

pub use column::{IntoTranslatableColumn, TranslatableColumn};
pub use config::{FallbackLocale, TranslatableConfig};
pub use contract::{Resolve, TranslatableApi};
pub use enums::FallbackMode;
/// Re-exported for the enums' `label()` and `options()`, so hosts need no enums line.
pub use enums_for_rust_laravel::Helpers;
pub use error::TranslatableError;
pub use events::{TranslationsChanged, observe};
pub use locales::{ConfigSupportedLocales, SupportedLocales, TranslatableSlugLocales};
pub use manager::TranslatableManager;
/// Re-exported: the current locale (`locale::set("sk")`), so hosts need no toolkit line.
pub use package_toolkit_for_rust_laravel::locale;
/// Re-exported: [`TranslationsChanged`] names its model by a `ModelRef`, so hosts need no toolkit line.
pub use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey};
pub use provider::TranslatableServiceProvider;
pub use rules::FilledTranslations;
pub use status::TranslationStatus;
pub use traits::HasTranslations;
pub use translations::{Translations, serialize_resolved, serialize_resolved_option};

/// The translation namespace: `translatable::validation.filled`.
pub const NAMESPACE: &str = "translatable";

/// The package's API, as registered in the container: the manager, or a host's own
/// [`TranslatableApi`].
///
/// # Errors
///
/// The toolkit's [`NoApplication`](package_toolkit_for_rust_laravel::app::NoApplication)
/// outside a running application (never a panic), or a framework error when the provider
/// isn't registered.
pub async fn translatable() -> laravel::Result<Inject<dyn TranslatableApi>> {
    package_toolkit_for_rust_laravel::app::resolve::<dyn TranslatableApi>().await
}
