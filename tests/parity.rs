//! The translator against Laravel's own: every expected value in `tests/fixtures/parity/expected.json`
//! comes from running Laravel's `Translator` and `MessageSelector` (`generate.php` next to it) on
//! the same language files. The tests are named after the bug-hunt finding each group pins.

use package_toolkit_for_rust_laravel::{locale, translation};
use serde_json::Value;

static PACKAGE: laravel::embed::Embedded = laravel::embed!("tests/fixtures/parity/package");
static APP: laravel::embed::Embedded = laravel::embed!("tests/fixtures/parity/app");

fn expected() -> Value {
    serde_json::from_str(include_str!("fixtures/parity/expected.json")).unwrap()
}

fn setup() {
    translation::register("demo", &PACKAGE);
    translation::register_app(&APP);
}

fn text<I: serde_json::value::Index>(case: &Value, field: I) -> String {
    case[field].as_str().unwrap().to_owned()
}

fn replacements(case: &Value) -> Vec<(String, String)> {
    let pairs = case["replace"].as_array().map_or(&[][..], Vec::as_slice);
    pairs.iter().map(|pair| (text(pair, 0), text(pair, 1))).collect()
}

/// Runs every case of `finding` and lists the ones whose result differs from Laravel's.
fn assert_cases(finding: &str) {
    setup();
    let expected = expected();
    let mut failures = Vec::new();
    let mut ran = 0;

    for case in expected["cases"].as_array().unwrap() {
        if case["finding"] != finding {
            continue;
        }
        ran += 1;
        let owned = replacements(case);
        let replace: Vec<(&str, &str)> = owned
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let count = case["count"].as_i64().unwrap_or_default();

        let actual = match case["kind"].as_str().unwrap() {
            "trans" => Value::from(translation::trans_in(
                &text(case, "locale"),
                &text(case, "key"),
                &replace,
            )),
            "choice" => Value::from(translation::choice_in(
                &text(case, "locale"),
                &text(case, "key"),
                count,
                &replace,
            )),
            "has" => Value::from(locale::using(&text(case, "locale"), || {
                translation::has(&text(case, "key"))
            })),
            "has_for_locale" => Value::from(translation::has_for_locale(&text(case, "key"), &text(case, "locale"))),
            "select" => Value::from(translation::select_plural(
                &text(case, "line"),
                count,
                &text(case, "locale"),
            )),
            "replace" => Value::from(translation::make_replacements(&text(case, "line"), &replace)),
            other => panic!("unknown case kind {other}"),
        };

        if actual != case["expected"] {
            failures.push(format!("{case}\n    got {actual}"));
        }
    }

    assert!(ran > 0, "no cases for {finding}");
    assert!(
        failures.is_empty(),
        "{} of {ran} {finding} cases differ from Laravel:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn b2_replacements_are_single_pass() {
    assert_cases("b2");
}

#[test]
fn b3_a_missing_key_still_gets_replacements_and_choice() {
    assert_cases("b3");
}

#[test]
fn b4_choice_uses_laravels_plural_rules() {
    assert_cases("b4");
}

#[test]
fn b4_plural_index_matches_laravel_for_every_locale() {
    let expected = expected();
    let numbers: Vec<i64> = expected["plural_numbers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|number| number.as_i64().unwrap())
        .collect();
    let line = "0|1|2|3|4|5";
    let mut failures = Vec::new();

    for (locale, indexes) in expected["plural_index"].as_object().unwrap() {
        for (number, index) in numbers.iter().zip(indexes.as_array().unwrap()) {
            let actual = translation::select_plural(line, *number, locale);
            if actual != index.as_u64().unwrap().to_string() {
                failures.push(format!("{locale} {number}: expected {index}, got {actual}"));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn b6_message_selector_matches_laravel() {
    assert_cases("b6");
}

#[test]
fn b7_json_lines_never_fall_back_and_come_first() {
    assert_cases("b7");
}

#[test]
fn a5_literal_dotted_keys_list_indexes_and_vendor_merges_resolve() {
    assert_cases("a5");
}
