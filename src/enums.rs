//! How far the fallback chain reaches, with the PHP twin's values.

use std::fmt;
use std::str::FromStr;

use enums_for_rust_laravel::Helpers;
use serde::{Deserialize, Serialize};

/// How far the fallback chain reaches when a translated value is read (`translatable.fallback`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Helpers)]
pub enum FallbackMode {
    /// The requested locale only.
    #[serde(rename = "none")]
    None,
    /// The requested locale, then the fallback locale.
    #[serde(rename = "fallback")]
    Fallback,
    /// The requested locale, then the fallback locale, then the first available value (the
    /// supported locales in order, then the others alphabetically), so content never renders
    /// blank.
    ///
    /// When the requested and the fallback locale are both empty, content left untranslated on
    /// purpose surfaces in another language. Use [`FallbackMode::Fallback`] for content gated per
    /// locale.
    #[serde(rename = "any")]
    Any,
}

impl FallbackMode {
    /// Every value, in declaration order.
    pub const VALUES: &'static [&'static str] = &["none", "fallback", "any"];

    /// The value the PHP twin stores and reads (`any`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Fallback => "fallback",
            Self::Any => "any",
        }
    }
}

impl FromStr for FallbackMode {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim() {
            "none" => Ok(Self::None),
            "fallback" => Ok(Self::Fallback),
            "any" => Ok(Self::Any),
            other => Err(format!("`{other}` is not one of: {}", Self::VALUES.join(", "))),
        }
    }
}

impl From<&str> for FallbackMode {
    /// Parses a compile-time default.
    ///
    /// # Panics
    ///
    /// When the value isn't one of the modes: a programmer error in a default.
    fn from(value: &str) -> Self {
        value.parse().unwrap_or_else(|error: String| panic!("{error}"))
    }
}

impl fmt::Display for FallbackMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}
