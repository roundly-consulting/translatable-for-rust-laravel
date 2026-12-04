//! The opt-in change event: the PHP twin's `DispatchesTranslationEvents` + `TranslationsChanged`.

use laravel::event::{Dispatcher, Event};
use laravel::model::{Created, Model, Updated};
use package_toolkit_for_rust_laravel::reference::{ModelRef, RefKey};
use serde::Serialize;

use crate::HasTranslations;

/// A model's translatable columns changed, once per persisted create or update, so a host (or an
/// auto-fill service) can react to the missing locales without touching the model. The model
/// travels as a [`ModelRef`] (morph name + key), never as a type name.
#[derive(Debug, Clone, PartialEq, Serialize, laravel::event::Event)]
pub struct TranslationsChanged {
    /// The model.
    pub model: ModelRef,
    /// The translatable columns that changed, in order: on create, the non-empty ones.
    pub changed_attributes: Vec<String>,
}

/// Dispatches [`TranslationsChanged`] after `M`'s writes. Call once, from a provider's `register`
/// (`translatable_for_rust_laravel::observe::<Topic>(app.events())`) or the application's
/// `with_events`. Any key a [`ModelRef`] holds works (integers, strings, UUIDs, ULIDs). "Changed" compares the stored JSON as maps, so re-saving an unchanged map in
/// another key order is no change.
pub fn observe<M>(events: &mut Dispatcher)
where
    M: HasTranslations,
    M::Key: Into<RefKey>,
{
    events.listen_at_dispatch(async |event: Event<Created<M>>| -> laravel::Result<()> {
        let changed: Vec<String> = M::translatable()
            .iter()
            .filter(|column| !column.get(&event.model).is_empty())
            .map(|column| column.name().to_owned())
            .collect();
        dispatch(&event.model, changed).await
    });
    events.listen_at_dispatch(async |event: Event<Updated<M>>| -> laravel::Result<()> {
        let names: Vec<&str> = event.changes.columns().collect();
        let changed: Vec<String> = M::translatable_attributes()
            .into_iter()
            .filter(|name| names.contains(name))
            .map(str::to_owned)
            .collect();
        dispatch(&event.model, changed).await
    });
}

async fn dispatch<M>(model: &M, changed: Vec<String>) -> laravel::Result<()>
where
    M: Model,
    M::Key: Into<RefKey>,
{
    if changed.is_empty() {
        return Ok(());
    }
    laravel::event::dispatch(TranslationsChanged {
        model: ModelRef::of(model),
        changed_attributes: changed,
    })
    .await
}
