//! The host-model trait: the PHP twin's `HasTranslations` + `Translatable` contract.

use std::future::Future;

use laravel::db::Condition;
use laravel::model::{Model, UpdateBuilder};
use package_toolkit_for_rust_laravel::locale;

use crate::column::{IntoTranslatableColumn, TranslatableColumn};
use crate::data::TranslationChanges;
use crate::{FallbackMode, Resolve, TranslatableApi, TranslatableError, TranslationStatus, Translations, guard};

/// A model with translatable columns. List them in [`translatable`](HasTranslations::translatable);
/// every other method has a default:
///
/// ```ignore
/// #[model]
/// pub struct Topic {
///     pub id: i64,
///     pub name: Translations,
///     pub body: Option<Translations>,
/// }
///
/// impl HasTranslations for Topic {
///     fn translatable() -> Vec<TranslatableColumn<Self>> {
///         vec![Topic::name.into(), Topic::body.into()]
///     }
/// }
///
/// let name = topic.translation(Topic::name).await?;          // current locale + fallback chain
/// topic.set_translation(Topic::name, "de", Some("Investieren")).await?;   // saved
/// ```
///
/// The methods that read settings go through the [`translatable()`](crate::translatable) helper, so
/// a host's own [`TranslatableApi`] is observed on every model. Writes save at once, as one
/// `update` of the changed columns (Laravel Rust has no in-memory dirty state to `save()` later);
/// to fold a translation into a larger `update!`, change a copy of the map with
/// [`Translations::set`] and check it with [`TranslatableApi::check`].
pub trait HasTranslations: Model {
    /// The translatable columns, in order (the PHP twin's `$translatable`).
    fn translatable() -> Vec<TranslatableColumn<Self>>;

    /// This model's fallback mode, instead of the configured one (`$translatableFallbackMode`).
    fn translatable_fallback_mode() -> Option<FallbackMode> {
        None
    }

    /// This model's fallback locale, instead of the configured one
    /// (`$translatableFallbackLocale`): a locale key, or `""` for no fallback locale.
    fn translatable_fallback_locale() -> Option<&'static str> {
        None
    }

    /// Columns left out of whole-model status, such as a slug (`translationStatusExcludes()`).
    fn translation_status_excludes() -> Vec<&'static str> {
        Vec::new()
    }

    /// The names of the translatable columns.
    fn translatable_attributes() -> Vec<&'static str> {
        Self::translatable().iter().map(TranslatableColumn::name).collect()
    }

    /// Whether `name` is a translatable column.
    fn is_translatable_attribute(name: &str) -> bool {
        Self::translatable_attributes().contains(&name)
    }

    /// The translatable column called `name`.
    ///
    /// # Errors
    ///
    /// [`TranslatableError::NotATranslatableAttribute`] when the model doesn't list it.
    fn translatable_column(name: &str) -> Result<TranslatableColumn<Self>, TranslatableError> {
        Self::translatable()
            .into_iter()
            .find(|column| column.name() == name)
            .ok_or_else(|| not_translatable::<Self>(name))
    }

    /// Every translatable column's map, in order (`getTranslations()`).
    fn all_translations(&self) -> Vec<(&'static str, Translations)> {
        Self::translatable()
            .iter()
            .map(|column| (column.name(), column.get(self).into_owned()))
            .collect()
    }

    /// Rows whose `column` holds exactly `value` in `locale` (default: the current locale), as
    /// the PHP twin's `whereLocale` scope. A request-supplied locale is safe to pass: it is
    /// checked before it reaches the JSON path.
    ///
    /// The conditions are synchronous, so the default is the toolkit's current locale
    /// (`locale::current()`), not [`TranslatableApi::current_locale`]. A host whose own API
    /// overrides the current locale passes `Some(&translatable().await?.current_locale())`.
    ///
    /// # Errors
    ///
    /// [`TranslatableError::NotATranslatableAttribute`] or [`TranslatableError::InvalidLocale`].
    fn where_locale(
        column: impl IntoTranslatableColumn<Self>,
        value: &str,
        locale: Option<&str>,
    ) -> Result<Condition, TranslatableError> {
        let (column, locale) = scope::<Self>(column, locale)?;
        Ok(column.path(&locale).eq(value.to_owned()))
    }

    /// Rows with a non-blank value for `locale` (default: the toolkit's current locale, as in
    /// [`where_locale`](HasTranslations::where_locale)).
    ///
    /// # Errors
    ///
    /// As [`where_locale`](HasTranslations::where_locale).
    fn where_has_locale(
        column: impl IntoTranslatableColumn<Self>,
        locale: Option<&str>,
    ) -> Result<Condition, TranslatableError> {
        let (column, locale) = scope::<Self>(column, locale)?;
        Ok(column.path(&locale).is_not_null() & column.path(&locale).ne(String::new()))
    }

    /// Rows missing `locale` (default: the toolkit's current locale, as in
    /// [`where_locale`](HasTranslations::where_locale)), such as an auto-fill queue.
    ///
    /// # Errors
    ///
    /// As [`where_locale`](HasTranslations::where_locale).
    fn where_missing_locale(
        column: impl IntoTranslatableColumn<Self>,
        locale: Option<&str>,
    ) -> Result<Condition, TranslatableError> {
        let (column, locale) = scope::<Self>(column, locale)?;
        Ok(column.path(&locale).is_null() | column.path(&locale).eq(String::new()))
    }

    /// `column` in the current locale through the fallback chain (the PHP twin's
    /// `$model->name`). The current locale is the one a surrounding `using_locale` runs with,
    /// else [`TranslatableApi::current_locale`].
    fn translation(
        &self,
        column: impl IntoTranslatableColumn<Self>,
    ) -> impl Future<Output = Result<Option<String>, TranslatableError>> + Send {
        let column = column.into_translatable_column();
        // Taken now, not when polled: `using_locale` scopes only the synchronous call.
        let scoped = locale::scoped();
        async move {
            let api = crate::translatable().await?;
            let locale = scoped.unwrap_or_else(|| api.current_locale());
            get::<Self>(&*api, self, &column, &locale, true)
        }
    }

    /// `column` in `locale`, through the fallback chain when `use_fallback` is set
    /// (`getTranslation()`).
    fn translation_in(
        &self,
        column: impl IntoTranslatableColumn<Self>,
        locale: &str,
        use_fallback: bool,
    ) -> impl Future<Output = Result<Option<String>, TranslatableError>> + Send {
        let column = column.into_translatable_column();
        let locale = locale.to_owned();
        async move {
            let api = crate::translatable().await?;
            get::<Self>(&*api, self, &column, &locale, use_fallback)
        }
    }

    /// `column` in the current locale exactly, without fallback (`translatedOrNull()`); the
    /// current locale as in [`translation`](HasTranslations::translation).
    fn translated_or_null(
        &self,
        column: impl IntoTranslatableColumn<Self>,
    ) -> impl Future<Output = Result<Option<String>, TranslatableError>> + Send {
        let column = column.into_translatable_column();
        let scoped = locale::scoped();
        async move {
            let api = crate::translatable().await?;
            let locale = scoped.unwrap_or_else(|| api.current_locale());
            get::<Self>(&*api, self, &column, &locale, false)
        }
    }

    /// Whether `column` has a value for `locale` (default: the current locale, as in
    /// [`translation`](HasTranslations::translation)).
    fn has_translation(
        &self,
        column: impl IntoTranslatableColumn<Self>,
        locale: Option<&str>,
    ) -> impl Future<Output = Result<bool, TranslatableError>> + Send {
        let column = column.into_translatable_column();
        let locale = locale.map(str::to_owned).or_else(locale::scoped);
        async move {
            listed::<Self>(&column)?;
            let locale = match locale {
                Some(locale) => locale,
                None => crate::translatable().await?.current_locale(),
            };
            Ok(column.get(self).contains(&locale))
        }
    }

    /// Sets one locale of `column` and saves it; `None` or `""` removes the locale
    /// (`setTranslation()` + `save()`). The write is an `update` of the column: it runs the
    /// model's hooks and events, touches `updated_at`, and is skipped when nothing changes.
    ///
    /// # Errors
    ///
    /// [`TranslatableError::InvalidLocale`], [`TranslatableError::UnsupportedLocale`] under
    /// `strict_locales`, or the database's error.
    fn set_translation(
        &mut self,
        column: impl IntoTranslatableColumn<Self>,
        locale: &str,
        value: Option<&str>,
    ) -> impl Future<Output = Result<(), TranslatableError>> + Send {
        let column = column.into_translatable_column();
        let locale = locale.to_owned();
        let value = value.map(str::to_owned);
        async move {
            let api = crate::translatable().await?;
            let mut staged = Staged::new();
            staged.set(&*api, self, &column, &locale, value.as_deref())?;
            staged.save(self).await
        }
    }

    /// Replaces the whole map of `column` and saves it (`setTranslations()` + `save()`).
    ///
    /// # Errors
    ///
    /// As [`set_translation`](HasTranslations::set_translation), for any of the map's locales.
    fn set_translations(
        &mut self,
        column: impl IntoTranslatableColumn<Self>,
        map: Translations,
    ) -> impl Future<Output = Result<(), TranslatableError>> + Send {
        let column = column.into_translatable_column();
        async move {
            let api = crate::translatable().await?;
            let mut staged = Staged::new();
            staged.replace(&*api, &column, map)?;
            staged.save(self).await
        }
    }

    /// Replaces the maps of several columns, named, in one save (`replaceTranslations()`).
    ///
    /// # Errors
    ///
    /// As [`set_translations`](HasTranslations::set_translations), or
    /// [`TranslatableError::NotATranslatableAttribute`] for an unknown column. Nothing is saved
    /// then.
    fn replace_translations(
        &mut self,
        fields: Vec<(String, Translations)>,
    ) -> impl Future<Output = Result<(), TranslatableError>> + Send {
        async move {
            let api = crate::translatable().await?;
            let mut staged = Staged::new();
            for (name, map) in fields {
                let column = Self::translatable_column(&name)?;
                staged.replace(&*api, &column, map)?;
            }
            staged.save(self).await
        }
    }

    /// Removes one locale of `column` and saves it (`forgetTranslation()`).
    ///
    /// # Errors
    ///
    /// As [`set_translation`](HasTranslations::set_translation).
    fn forget_translation(
        &mut self,
        column: impl IntoTranslatableColumn<Self>,
        locale: &str,
    ) -> impl Future<Output = Result<(), TranslatableError>> + Send {
        self.set_translation(column, locale, None)
    }

    /// Clears `column` and saves it (`forgetAllTranslations()`). A NULL column stays NULL.
    ///
    /// # Errors
    ///
    /// [`TranslatableError::NotATranslatableAttribute`], or the database's error.
    fn forget_all_translations(
        &mut self,
        column: impl IntoTranslatableColumn<Self>,
    ) -> impl Future<Output = Result<(), TranslatableError>> + Send {
        self.set_translations(column, Translations::new())
    }

    /// Merges `changes` and saves them in one update: each supplied locale is set (`None` or
    /// `""` removes it), the others are kept (`Translatable::apply()` + `save()`). The update
    /// writes whole columns, so two requests that loaded the same row are last-write-wins;
    /// serialise concurrent editors by re-reading the model with `lock_for_update` inside a
    /// transaction first.
    ///
    /// # Errors
    ///
    /// As [`set_translation`](HasTranslations::set_translation), or
    /// [`TranslatableError::NotATranslatableAttribute`] for an unknown field. Nothing is saved
    /// then.
    fn apply_translations(
        &mut self,
        changes: &TranslationChanges,
    ) -> impl Future<Output = Result<(), TranslatableError>> + Send {
        let changes = changes.clone();
        async move {
            let api = crate::translatable().await?;
            let mut staged = Staged::new();
            for (field, values) in &changes.fields {
                let column = Self::translatable_column(field)?;
                for (locale, value) in values {
                    staged.set(&*api, self, &column, locale, value.as_deref())?;
                }
            }
            staged.save(self).await
        }
    }

    /// The supported locales `column` has no value for, in supported order (`missingLocales()`).
    fn missing_locales(
        &self,
        column: impl IntoTranslatableColumn<Self>,
    ) -> impl Future<Output = Result<Vec<String>, TranslatableError>> + Send {
        let column = column.into_translatable_column();
        async move {
            let api = crate::translatable().await?;
            listed::<Self>(&column)?;
            Ok(missing(&api.supported(), &column.get(self)))
        }
    }

    /// The missing locales of every status column (all translatable columns minus the excluded
    /// ones), in order (`missingTranslations()`).
    fn missing_translations(
        &self,
    ) -> impl Future<Output = Result<Vec<(&'static str, Vec<String>)>, TranslatableError>> + Send {
        async move {
            let supported = crate::translatable().await?.supported();
            Ok(missing_of(self, &supported))
        }
    }

    /// Whether every status column has every supported locale (`isFullyTranslated()`).
    fn is_fully_translated(&self) -> impl Future<Output = Result<bool, TranslatableError>> + Send {
        async move {
            Ok(self
                .missing_translations()
                .await?
                .iter()
                .all(|(_, missing)| missing.is_empty()))
        }
    }

    /// Whether `column` has every supported locale (`isFullyTranslated('name')`).
    fn is_column_fully_translated(
        &self,
        column: impl IntoTranslatableColumn<Self>,
    ) -> impl Future<Output = Result<bool, TranslatableError>> + Send {
        let missing = self.missing_locales(column);
        async move { Ok(missing.await?.is_empty()) }
    }

    /// The filled share (0.0–1.0) of the supported-locale slots across the status columns, for a
    /// progress bar; 1.0 when there is nothing to fill (`translationCompleteness()`).
    fn translation_completeness(&self) -> impl Future<Output = Result<f64, TranslatableError>> + Send {
        async move {
            let supported = crate::translatable().await?.supported();
            Ok(completeness(self, &supported))
        }
    }

    /// The status badge of this model (the PHP twin's `<x-translatable-status>`).
    fn translation_status(&self) -> impl Future<Output = Result<TranslationStatus, TranslatableError>> + Send {
        async move { Ok(TranslationStatus::new(self.missing_translations().await?)) }
    }
}

fn not_translatable<M: Model>(name: &str) -> TranslatableError {
    TranslatableError::NotATranslatableAttribute {
        model: M::META.morph.to_owned(),
        attribute: name.to_owned(),
    }
}

/// `column` when the model lists it.
fn listed<M: HasTranslations>(column: &TranslatableColumn<M>) -> Result<(), TranslatableError> {
    if M::is_translatable_attribute(column.name()) {
        Ok(())
    } else {
        Err(not_translatable::<M>(column.name()))
    }
}

/// The column and the checked locale of a scope.
fn scope<M: HasTranslations>(
    column: impl IntoTranslatableColumn<M>,
    locale: Option<&str>,
) -> Result<(TranslatableColumn<M>, String), TranslatableError> {
    let column = column.into_translatable_column();
    listed::<M>(&column)?;
    let locale = match locale {
        Some(locale) => guard::ensure(locale, None)?,
        None => guard::ensure(&locale::current(), None)?,
    };
    Ok((column, locale))
}

/// The model's fallback mode, else the configured one.
fn mode<M: HasTranslations>(api: &dyn TranslatableApi) -> FallbackMode {
    M::translatable_fallback_mode().unwrap_or_else(|| api.fallback_mode())
}

/// The model's fallback locale (blank = none), else the configured one.
fn fallback<M: HasTranslations>(api: &dyn TranslatableApi) -> Result<Option<String>, TranslatableError> {
    match M::translatable_fallback_locale() {
        None => Ok(api.fallback_locale()),
        Some(locale) if locale.trim().is_empty() => Ok(None),
        Some(locale) => guard::ensure(locale, None).map(Some),
    }
}

fn get<M: HasTranslations>(
    api: &dyn TranslatableApi,
    model: &M,
    column: &TranslatableColumn<M>,
    locale: &str,
    use_fallback: bool,
) -> Result<Option<String>, TranslatableError> {
    listed::<M>(column)?;
    let mode = if use_fallback {
        mode::<M>(api)
    } else {
        FallbackMode::None
    };
    let options = Resolve::new().locale(locale).mode(mode);
    let options = match fallback::<M>(api)? {
        Some(fallback) => options.fallback_locale(fallback),
        None => options.without_fallback_locale(),
    };
    Ok(api.resolve(&column.get(model), &options))
}

/// Column maps checked and waiting for one update.
struct Staged<M: Model> {
    columns: Vec<(TranslatableColumn<M>, Translations)>,
}

impl<M: HasTranslations> Staged<M> {
    const fn new() -> Self {
        Self { columns: Vec::new() }
    }

    /// The staged map of `column`, else the model's.
    fn current(&self, model: &M, column: &TranslatableColumn<M>) -> Translations {
        self.columns
            .iter()
            .find(|(staged, _)| staged.name() == column.name())
            .map_or_else(|| column.get(model).into_owned(), |(_, map)| map.clone())
    }

    fn stage(&mut self, column: &TranslatableColumn<M>, map: Translations) {
        match self
            .columns
            .iter_mut()
            .find(|(staged, _)| staged.name() == column.name())
        {
            Some(entry) => entry.1 = map,
            None => self.columns.push((column.clone(), map)),
        }
    }

    fn set(
        &mut self,
        api: &dyn TranslatableApi,
        model: &M,
        column: &TranslatableColumn<M>,
        locale: &str,
        value: Option<&str>,
    ) -> Result<(), TranslatableError> {
        listed::<M>(column)?;
        api.ensure_locale(locale, api.strict_locales())?;
        let mut map = self.current(model, column);
        map.set(locale, value)?;
        self.stage(column, map);
        Ok(())
    }

    fn replace(
        &mut self,
        api: &dyn TranslatableApi,
        column: &TranslatableColumn<M>,
        map: Translations,
    ) -> Result<(), TranslatableError> {
        listed::<M>(column)?;
        api.check(&map)?;
        self.stage(column, map);
        Ok(())
    }

    /// Saves the staged maps in one update. A NULL column stays NULL rather than becoming `{}`:
    /// both are the same absence of translations, so that is no change.
    async fn save(self, model: &mut M) -> Result<(), TranslatableError> {
        let columns: Vec<_> = self
            .columns
            .into_iter()
            .filter(|(column, map)| !(map.is_empty() && column.is_null(model)))
            .collect();
        if columns.is_empty() {
            return Ok(());
        }
        let mut update = UpdateBuilder::new(model);
        for (column, map) in columns {
            update = column.update(update, map);
        }
        update.await?;
        Ok(())
    }
}

/// The supported locales `map` lacks, in supported order.
fn missing(supported: &[String], map: &Translations) -> Vec<String> {
    supported
        .iter()
        .filter(|locale| !map.contains(locale))
        .cloned()
        .collect()
}

fn status_columns<M: HasTranslations>() -> Vec<TranslatableColumn<M>> {
    let excludes = M::translation_status_excludes();
    M::translatable()
        .into_iter()
        .filter(|column| !excludes.contains(&column.name()))
        .collect()
}

fn missing_of<M: HasTranslations>(model: &M, supported: &[String]) -> Vec<(&'static str, Vec<String>)> {
    status_columns::<M>()
        .iter()
        .map(|column| (column.name(), missing(supported, &column.get(model))))
        .collect()
}

#[allow(clippy::cast_precision_loss)] // Counts of columns and locales are tiny.
fn completeness<M: HasTranslations>(model: &M, supported: &[String]) -> f64 {
    let columns = status_columns::<M>();
    let total = columns.len() * supported.len();
    if total == 0 {
        return 1.0;
    }
    let filled: usize = columns
        .iter()
        .map(|column| {
            let map = column.get(model);
            supported.iter().filter(|locale| map.contains(locale)).count()
        })
        .sum();
    filled as f64 / total as f64
}
