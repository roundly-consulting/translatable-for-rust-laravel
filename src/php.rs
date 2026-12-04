//! PHP's conversions the locale map relies on: `(string)` of an int or a float, and the
//! `get_debug_type()` name of a decoded JSON value.

use serde_json::{Number, Value};

/// PHP's `(string) $number` for a number `json_decode` produced: an integer as written, and a
/// float (or an integer outside PHP's 64-bit range, which PHP decodes as a float) with 14
/// significant digits, the way PHP's `precision` setting prints it (`1.0E+20`, `0.3`, `-0`).
pub(crate) fn number(number: &Number) -> String {
    if let Some(integer) = number.as_i64() {
        return integer.to_string();
    }
    number.as_f64().map_or_else(|| number.to_string(), float)
}

/// PHP's `(string) $float` (`zend_gcvt` with `precision = 14`).
pub(crate) fn float(value: f64) -> String {
    if value.is_nan() {
        return "NAN".to_owned();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-INF" } else { "INF" }.to_owned();
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    if value == 0.0 {
        return format!("{sign}0");
    }

    // 14 significant digits, correctly rounded: `d.ddddddddddddde±x`.
    let scientific = format!("{:.13e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    // The position of the decimal point after the first digit, as `zend_dtoa` reports it.
    let point = exponent + 1;

    let body = if !(-3..=14).contains(&point) {
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { "0" } else { rest };
        let exponent = point - 1;
        let exponent_sign = if exponent < 0 { '-' } else { '+' };
        format!("{first}.{rest}E{exponent_sign}{}", exponent.unsigned_abs())
    } else if point <= 0 {
        let zeros = "0".repeat(usize::try_from(-point).unwrap_or(0));
        format!("0.{zeros}{digits}")
    } else {
        let point = usize::try_from(point).unwrap_or(0);
        if digits.len() <= point {
            format!("{digits}{}", "0".repeat(point - digits.len()))
        } else {
            let (whole, fraction) = digits.split_at(point);
            format!("{whole}.{fraction}")
        }
    };
    format!("{sign}{body}")
}

/// PHP's `get_debug_type()` of a value `json_decode(…, true)` produced.
pub(crate) fn debug_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(number) if number.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "string",
        Value::Array(_) | Value::Object(_) => "array",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_print_like_php() {
        for (value, php) in [
            (1.5, "1.5"),
            (5.0, "5"),
            (-0.0, "-0"),
            (100.0, "100"),
            (0.1, "0.1"),
            (0.1 + 0.2, "0.3"),
            (1e20, "1.0E+20"),
            (1.5e-7, "1.5E-7"),
            (0.0001, "0.0001"),
            (0.00001, "1.0E-5"),
            (123_456_789_012_345.0, "1.2345678901234E+14"),
            (12_345_678_901_234.0, "12345678901234"),
            (99_999_999_999_999.9, "1.0E+14"),
            (-2.5e-10, "-2.5E-10"),
            (f64::INFINITY, "INF"),
            (f64::NEG_INFINITY, "-INF"),
            (f64::NAN, "NAN"),
        ] {
            assert_eq!(float(value), php, "{value}");
        }
    }

    #[test]
    fn debug_types_name_php_types() {
        let types: Vec<&str> = [
            Value::Null,
            Value::Bool(true),
            serde_json::json!(1),
            serde_json::json!(1.5),
            serde_json::json!("x"),
            serde_json::json!([1]),
            serde_json::json!({"a": 1}),
        ]
        .iter()
        .map(debug_type)
        .collect();
        assert_eq!(types, ["null", "bool", "int", "float", "string", "array", "array"]);
    }
}
