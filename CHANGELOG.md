# Changelog

All notable changes to `translatable-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## 0.2.0 - 2026-12-17

### Changed

- Builds on Laravel Rust 0.4 (`laravel-rust = "0.4"`) and the 0.2 roundly crates.
- `FilledTranslations` reads the 0.4 opaque `InputValue` through its accessors; what it accepts is unchanged.

## 0.1.0 - 2026-12-16

### Changed

- Builds on Laravel Rust 0.3 (`laravel-rust = "0.3"`). sluggable-for-rust-laravel's `Sluggable` now requires the
  toolkit's `SoftDeletable`: a model with a translatable slug adds `impl SoftDeletable for Topic {}`.

### Fixed

- `Translations` is hash-indexed, so `parse`, `read`, `read_json` and deserializing are linear in the number of
  locales instead of quadratic. `Translations::new()` is no longer `const` (breaking).
- `using_locale` reaches the model's async readers: `translation`, `translated_or_null` and
  `has_translation(.., None)` take the locale when called, not when polled.
- The `TranslationChanges` and `Translations` doc comments match the code (`apply_translations` saves; `json`
  columns, `jsonb` optional on PostgreSQL).
- A host `TranslatableApi` that overrides `current_locale()` was ignored by `translation`,
  `translated_or_null` and `has_translation(.., None)`, which read the toolkit locale. They use the API's
  current locale now (a surrounding `using_locale` still wins); the sync query conditions document that `None`
  is the toolkit locale.
- Under `strict_locales`, sluggable stored a slug in an unsupported current locale (`{"de": ..}`) where the PHP
  twin throws. The write now fails with sluggable's `UnsupportedLocale`.
- `TranslationChanges` read and wrote only a list of pairs; its JSON is now the documented
  `{"fields": {"name": {"en": "x"}}}` object, in order (the list form still reads).
- The README example didn't compile (missing imports, statements outside a function). It is now the tested
  code, line for line.

### Added

- `Translations`, the locale-map column type: PHP's stored JSON (U+2028/U+2029 aside), lenient reads of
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
