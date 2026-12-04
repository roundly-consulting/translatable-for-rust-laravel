//! The crate follows the package rules.

const DIR: &str = env!("CARGO_MANIFEST_DIR");

#[test]
fn runtime_dependencies_follow_the_policy() {
    testing_for_rust_laravel::deps::assert_runtime_deps_allowed(DIR, &[]);
}

#[test]
fn the_manifest_keeps_the_package_rules() {
    testing_for_rust_laravel::manifest::assert_manifest_conforms(DIR);
}

#[test]
fn every_language_has_the_same_lines() {
    testing_for_rust_laravel::lang::assert_locales_match(DIR, &["en", "sk"]);
}

/// No actions, as in the PHP twin: every API method is pure locale-map computation.
#[test]
fn there_are_no_actions_to_reach() {
    testing_for_rust_laravel::api::assert_manager_reaches_every_action(DIR, 0);
}

#[test]
fn nothing_serialized_carries_a_type_name() {
    use translatable_for_rust_laravel::{TranslationStatus, TranslationsChanged};

    let event = TranslationsChanged {
        model: package_toolkit_for_rust_laravel::reference::ModelRef::new("topic", 7),
        changed_attributes: vec!["name".to_owned()],
    };
    let status = TranslationStatus::new([("name", vec!["sk".to_owned()])]);
    for value in [
        serde_json::to_value(event).unwrap(),
        serde_json::to_value(status).unwrap(),
    ] {
        testing_for_rust_laravel::json::assert_no_class_names(&value);
    }
}
