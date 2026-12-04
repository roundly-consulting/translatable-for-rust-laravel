# Changelog

All notable changes to `translatable-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## Unreleased

### Added

- `Translations`, the locale-map column type: PHP's stored JSON byte for byte, lenient reads of
  legacy rows, strict `parse` for untrusted maps, and sluggable's `LocaleMapValue` seam.
- The fallback chain (`none` / `fallback` / `any`) with the PHP twin's ordering, the
  `TRANSLATABLE_*` settings and boot checks for malformed locales.
- `HasTranslations` for host models: reads through the chain, writes saved as one update,
  per-model fallback overrides, missing locales, completeness and the status badge.
- Locale-guarded query conditions (`where_locale`, `where_has_locale`, `where_missing_locale`)
  and the literal, case-insensitive per-locale search.
- `from_input` / `from_map` for request input, the `FilledTranslations` rule,
  `serialize_resolved` for responses and the opt-in `TranslationsChanged` event.
- `TranslatableSlugLocales`: sluggable takes its locales from this crate.
- English and Slovak translations.
