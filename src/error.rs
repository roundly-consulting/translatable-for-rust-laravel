/// Everything that can go wrong while reading, writing or querying translations, with the PHP
/// twin's exception messages (`TranslatableException` and its subclasses).
///
/// A malformed or unsupported locale and a value a locale map can't hold come from input, so they
/// render as 422; the others are programmer errors (500).
#[derive(Debug, thiserror::Error, laravel::errors::Status)]
pub enum TranslatableError {
    /// A locale key is malformed (`InvalidLocaleException::forFormat`).
    #[error(
        "Locale [{locale}] is not a valid locale key. Expected a BCP-47-like code such as \"en\", \"en_US\" or \"pt-BR\". Route raw request maps through from_input() to drop bad keys."
    )]
    #[status(422)]
    InvalidLocale {
        /// The key as given.
        locale: String,
    },

    /// A well-formed locale key is not supported while `strict_locales` is on
    /// (`InvalidLocaleException::notSupported`).
    #[error("Locale [{locale}] is not in the supported locales list and translatable.strict_locales is enabled.")]
    #[status(422)]
    UnsupportedLocale {
        /// The key as given.
        locale: String,
    },

    /// A value is not a string, int or float (`InvalidTranslationValueException`).
    #[error(
        "Translation value for locale [{locale}] must be a string, int or float; got [{kind}]. A locale map stores scalar strings only."
    )]
    #[status(422)]
    InvalidTranslationValue {
        /// The locale the value was given for.
        locale: String,
        /// PHP's name of the value's type (`bool`, `array`).
        kind: &'static str,
    },

    /// Untrusted input that should be a locale map is something else (a string, a number).
    #[error("A locale map must be a JSON object or list; got [{kind}].")]
    #[status(422)]
    NotALocaleMap {
        /// PHP's name of the value's type.
        kind: &'static str,
    },

    /// A translation method named an attribute the model doesn't list as translatable
    /// (`NotATranslatableAttributeException`).
    #[error(
        "Attribute [{attribute}] is not declared translatable on [{model}]. Add it to the model's translatable() list."
    )]
    #[status(500)]
    NotATranslatableAttribute {
        /// The model's morph name.
        model: String,
        /// The attribute.
        attribute: String,
    },

    /// A search field or other identifier isn't a bare SQL identifier.
    #[error("Invalid {kind} [{identifier}]; only letters, digits and underscores are allowed.")]
    #[status(500)]
    InvalidIdentifier {
        /// What the identifier names (`search field`).
        kind: &'static str,
        /// The identifier as given.
        identifier: String,
    },

    /// The framework failed: the API isn't registered, or a query failed.
    #[error("{0}")]
    #[status(500)]
    Framework(laravel::Error),
}

impl From<laravel::Error> for TranslatableError {
    fn from(error: laravel::Error) -> Self {
        Self::Framework(error)
    }
}
