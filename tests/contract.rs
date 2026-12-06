//! The PHP twin's contract fixtures, replayed: reads, writes, the fallback chain, request input,
//! locale keys and the status badge.

mod common;

use std::sync::Arc;

use common::{DIR, QuietTopic, Topic, create};
use laravel::model::create;
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::locale;
use serde_json::{Map, Value};
use testing_for_rust_laravel::goldens;
use translatable_for_rust_laravel::{
    FallbackMode, HasTranslations, Resolve, SupportedLocales, TranslatableApi, TranslatableConfig, TranslatableError,
    TranslatableManager, Translations, guard,
};

struct Fixed(Vec<String>);

impl SupportedLocales for Fixed {
    fn supported(&self) -> Vec<String> {
        self.0.clone()
    }
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_owned())
        .collect()
}

fn api(supported: &Value) -> TranslatableManager {
    TranslatableManager::new(TranslatableConfig::defaults(), Arc::new(Fixed(strings(supported))))
}

fn pairs(map: &Translations) -> Value {
    Value::Array(
        map.iter()
            .map(|(locale, value)| Value::Array(vec![locale.into(), value.into()]))
            .collect(),
    )
}

fn object(pairs: &Value) -> Value {
    let mut object = Map::new();
    for pair in pairs.as_array().unwrap() {
        object.insert(pair[0].as_str().unwrap().to_owned(), pair[1].clone());
    }
    Value::Object(object)
}

#[test]
fn stored_maps_read_like_php() {
    let cases = goldens::json(DIR, "contract/read.json");
    for case in cases.as_array().unwrap() {
        let raw = case["raw"].as_str().unwrap();
        let mut expected = case["map"].clone();
        // The one known deviation: serde_json parses a JSON integer `-0` as the float -0.0, so it
        // reads as PHP's float string "-0", where PHP's json_decode makes it the int 0.
        if raw.contains("\"fr\":-0}") {
            expected[3][1] = "-0".into();
        }
        assert_eq!(pairs(&Translations::read_json(raw)), expected, "read {raw}");
        if let Ok(value) = serde_json::from_str::<Value>(raw) {
            let decoded: Translations = serde_json::from_value(value).unwrap();
            assert_eq!(pairs(&decoded), expected, "decode {raw}");
        }
    }
    assert_eq!(cases.as_array().unwrap().len(), 24);
}

#[test]
fn writes_store_php_bytes() {
    let cases = goldens::json(DIR, "contract/storage.json");
    let (mut stored, mut errors) = (0, 0);
    for case in cases.as_array().unwrap() {
        let input = object(&case["input"]);
        let result = Translations::parse(&input);
        match case["error"].as_str() {
            Some("invalid_locale") => {
                assert!(matches!(result, Err(TranslatableError::InvalidLocale { .. })), "{case}");
                errors += 1;
            }
            Some("invalid_value") => {
                assert!(
                    matches!(result, Err(TranslatableError::InvalidTranslationValue { .. })),
                    "{case}"
                );
                errors += 1;
            }
            Some(other) => panic!("unknown error {other}"),
            None => {
                let expected = case["stored"].as_str().unwrap();
                let actual = serde_json::to_string(&result.unwrap()).unwrap();
                // PHP's json_encode escapes U+2028/U+2029 (JavaScript line terminators); serde
                // writes them raw. Both are the same JSON, so those compare by content.
                if expected.contains("\\u2028") || expected.contains("\\u2029") {
                    assert_eq!(
                        serde_json::from_str::<Value>(&actual).unwrap(),
                        serde_json::from_str::<Value>(expected).unwrap()
                    );
                } else {
                    assert_eq!(actual, expected, "{case}");
                }
                stored += 1;
            }
        }
    }
    assert_eq!((stored, errors), (9, 10));
}

#[test]
fn the_fallback_chain_matches_php() {
    let cases = goldens::json(DIR, "contract/resolve.json");
    for case in cases.as_array().unwrap() {
        let api = api(&case["supported"]);
        let map = Translations::read_json(case["map"].as_str().unwrap());
        let mode: FallbackMode = case["mode"].as_str().unwrap().parse().unwrap();
        let options = Resolve::new().locale(case["locale"].as_str().unwrap()).mode(mode);
        let options = match case["fallback"].as_str().unwrap() {
            "" => options.without_fallback_locale(),
            fallback => options.fallback_locale(fallback),
        };
        let value = api.resolve(&map, &options);
        assert_eq!(value.as_deref(), case["value"].as_str(), "{case}");
    }
    assert_eq!(cases.as_array().unwrap().len(), 3 * 8 * 4 * 3 * 3);
}

#[test]
fn request_input_normalises_like_php() {
    let cases = goldens::json(DIR, "contract/input.json");
    for case in cases.as_array().unwrap() {
        let api = api(&case["supported"]);
        let map = locale::using(case["current"].as_str().unwrap(), || api.from_input(&case["input"]));
        assert_eq!(pairs(&map), case["map"], "{case}");
    }
    assert_eq!(cases.as_array().unwrap().len(), 36);
}

#[test]
fn locale_keys_and_identifiers_are_judged_like_php() {
    let cases = goldens::json(DIR, "contract/locales.json");
    for pair in cases["locales"].as_array().unwrap() {
        let key = pair[0].as_str().unwrap();
        assert_eq!(guard::is_valid(key), pair[1].as_bool().unwrap(), "locale {key:?}");
    }
    for pair in cases["identifiers"].as_array().unwrap() {
        let key = pair[0].as_str().unwrap();
        assert_eq!(
            guard::is_valid_identifier(key),
            pair[1].as_bool().unwrap(),
            "identifier {key:?}"
        );
    }
}

/// The view's markup, without the whitespace Blade indents it with.
fn markup(html: &str) -> String {
    let mut out = String::new();
    let mut between_tags = false;
    for character in html.trim().chars() {
        if character == '>' {
            between_tags = true;
            out.push(character);
        } else if between_tags && character.is_whitespace() {
        } else {
            between_tags = false;
            out.push(character);
        }
    }
    out
}

fn column(row: &Value, name: &str) -> Option<Translations> {
    row.get(name).map(|pairs| Translations::read(&object(pairs)))
}

fn missing(value: &Value) -> Vec<(String, Vec<String>)> {
    value
        .as_object()
        .unwrap()
        .iter()
        .map(|(column, locales)| (column.clone(), strings(locales)))
        .collect()
}

/// The row stored as written (`QuietTopic` has no slug hook), then read back as `M`.
async fn stored(row: &Value) -> laravel::Result<i64> {
    let created = create!(QuietTopic {
        name: column(row, "name").unwrap_or_default(),
        description: column(row, "description"),
        slug: column(row, "slug"),
        ..
    })
    .await?;
    Ok(created.id)
}

async fn whole_model<M: HasTranslations>(model: &M, case: &Value) -> laravel::Result<()> {
    let translations: Vec<_> = model
        .missing_translations()
        .await?
        .into_iter()
        .map(|(name, locales)| (name.to_owned(), locales))
        .collect();
    assert_eq!(translations, missing(&case["missing_translations"]), "{case}");
    assert_eq!(
        model.is_fully_translated().await?,
        case["fully_translated"].as_bool().unwrap(),
        "{case}"
    );
    let completeness = model.translation_completeness().await?;
    assert!(
        (completeness - case["completeness"].as_f64().unwrap()).abs() < 1e-12,
        "{case}"
    );

    let status = model.translation_status().await?;
    for locale in ["en", "sk"] {
        let html = locale::using(locale, || status.to_html());
        assert_eq!(html, markup(case["html"][locale].as_str().unwrap()), "{locale} {case}");
    }
    Ok(())
}

#[laravel::test(app = create)]
async fn status_matches_php(app: Application) -> laravel::Result<()> {
    let cases = goldens::json(DIR, "contract/status.json");
    for case in cases.as_array().unwrap() {
        let row = &case["row"];
        app.swap_as(Arc::new(api(&case["supported"])) as Arc<dyn TranslatableApi>);

        let id = stored(row).await?;
        let topic = Topic::find_or_fail(id).await?;
        let mut per_column = Vec::new();
        for name in ["name", "description", "slug"] {
            let locales = topic.missing_locales(Topic::translatable_column(name).unwrap()).await?;
            per_column.push((name.to_owned(), locales));
        }
        assert_eq!(per_column, missing(&case["missing"]), "{case}");

        if case["exclude_slug"].as_bool().unwrap() {
            whole_model(&QuietTopic::find_or_fail(id).await?, case).await?;
        } else {
            whole_model(&topic, case).await?;
        }
    }
    assert_eq!(cases.as_array().unwrap().len(), 30);
    Ok(())
}

#[laravel::test(app = create)]
async fn status_excludes_and_completeness_follow_the_model(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let topic = create!(QuietTopic {
        name: common::map([("en", "Investing")]),
        ..
    })
    .await?;
    assert_eq!(topic.missing_translations().await?.len(), 2);
    assert!((topic.translation_completeness().await? - 0.25).abs() < 1e-12);
    Ok(())
}

#[test]
fn a_value_that_is_neither_an_object_nor_a_list_is_not_a_locale_map() {
    // A list is a PHP array too: an empty one is an empty map, so the message names both shapes
    // (a list's keys `0`, `1`, … are no locales, so entries in it are refused).
    assert!(Translations::parse(&serde_json::json!([])).is_ok());
    let error = Translations::parse(&serde_json::json!("Investing")).unwrap_err();
    assert!(
        matches!(error, TranslatableError::NotALocaleMap { kind: "string" }),
        "{error}"
    );
    assert_eq!(
        error.to_string(),
        "A locale map must be a JSON object or list; got [string]."
    );
}
