//! A model's translatable column, whichever of `Translations` / `Option<Translations>` it is.

use std::borrow::Cow;
use std::sync::Arc;

use laravel::db::{Expr, col};
use laravel::model::{Column, Model, UpdateBuilder};

use crate::Translations;

type Read<M> = Arc<dyn for<'a> Fn(&'a M) -> Option<&'a Translations> + Send + Sync>;
type Write<M> = Arc<dyn for<'a> Fn(UpdateBuilder<'a, M>, Translations) -> UpdateBuilder<'a, M> + Send + Sync>;

/// A translatable column of `M`: a `Translations` or `Option<Translations>` column.
pub struct TranslatableColumn<M: Model> {
    name: &'static str,
    read: Read<M>,
    write: Write<M>,
}

impl<M: Model> Clone for TranslatableColumn<M> {
    fn clone(&self) -> Self {
        Self {
            name: self.name,
            read: Arc::clone(&self.read),
            write: Arc::clone(&self.write),
        }
    }
}

impl<M: Model> std::fmt::Debug for TranslatableColumn<M> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_tuple("TranslatableColumn").field(&self.name).finish()
    }
}

impl<M: Model> TranslatableColumn<M> {
    /// The column's name.
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// The model's map (empty for a NULL column).
    pub fn get<'a>(&self, model: &'a M) -> Cow<'a, Translations> {
        (self.read)(model).map_or_else(|| Cow::Owned(Translations::new()), Cow::Borrowed)
    }

    /// Whether the model's column is NULL.
    pub fn is_null(&self, model: &M) -> bool {
        (self.read)(model).is_none()
    }

    /// Adds `map` as the column's new value to `update`.
    pub fn update<'a>(&self, update: UpdateBuilder<'a, M>, map: Translations) -> UpdateBuilder<'a, M> {
        (self.write)(update, map)
    }

    /// The JSON path of `locale` inside the column, qualified with the model's table. `locale`
    /// must already be checked: it is part of the SQL.
    pub(crate) fn path(&self, locale: &str) -> Expr {
        col(format!("{}.{}->{locale}", M::META.table, self.name))
    }
}

/// A typed column a translation method takes: `Model::column` for a `Translations` or an
/// `Option<Translations>` field, or a [`TranslatableColumn`].
pub trait IntoTranslatableColumn<M: Model> {
    /// The column.
    fn into_translatable_column(self) -> TranslatableColumn<M>;
}

impl<M: Model> IntoTranslatableColumn<M> for TranslatableColumn<M> {
    fn into_translatable_column(self) -> TranslatableColumn<M> {
        self
    }
}

impl<M: Model> IntoTranslatableColumn<M> for Column<M, Translations> {
    fn into_translatable_column(self) -> TranslatableColumn<M> {
        TranslatableColumn {
            name: self.name(),
            read: Arc::new(move |model| Some(self.get(model))),
            write: Arc::new(move |update, map| update.set(self, map)),
        }
    }
}

impl<M: Model> IntoTranslatableColumn<M> for Column<M, Option<Translations>> {
    fn into_translatable_column(self) -> TranslatableColumn<M> {
        TranslatableColumn {
            name: self.name(),
            read: Arc::new(move |model| self.get(model).as_ref()),
            write: Arc::new(move |update, map| update.set(self, map)),
        }
    }
}

impl<M: Model> From<Column<M, Translations>> for TranslatableColumn<M> {
    fn from(column: Column<M, Translations>) -> Self {
        column.into_translatable_column()
    }
}

impl<M: Model> From<Column<M, Option<Translations>>> for TranslatableColumn<M> {
    fn from(column: Column<M, Option<Translations>>) -> Self {
        column.into_translatable_column()
    }
}
