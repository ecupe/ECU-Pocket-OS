//! JSON format / minify / validate. Object key order is preserved.

use serde::Serialize;
use serde_json::Value;

use crate::Position;

/// A JSON syntax error with its location.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[error("invalid JSON at {position}: {message}")]
pub struct JsonError {
    pub position: Position,
    pub message: String,
}

fn parse(input: &str) -> Result<Value, JsonError> {
    serde_json::from_str(input).map_err(|e| JsonError {
        position: Position {
            line: e.line(),
            column: e.column(),
        },
        // serde_json appends " at line X column Y"; we report that separately.
        message: e
            .to_string()
            .split(" at line ")
            .next()
            .unwrap_or_default()
            .to_owned(),
    })
}

/// Pretty-print with `indent` spaces (0–8).
pub fn format(input: &str, indent: usize) -> Result<String, JsonError> {
    let value = parse(input)?;
    let pad = vec![b' '; indent.min(8)];
    let mut out = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(&pad);
    let mut ser = serde_json::Serializer::with_formatter(&mut out, fmt);
    value
        .serialize(&mut ser)
        .expect("serializing a Value cannot fail");
    Ok(String::from_utf8(out).expect("serde_json writes UTF-8"))
}

/// Remove all insignificant whitespace.
pub fn minify(input: &str) -> Result<String, JsonError> {
    Ok(parse(input)?.to_string())
}

/// Summary of a valid document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JsonSummary {
    /// `object`, `array`, `string`, `number`, `boolean` or `null`.
    pub root: &'static str,
    /// Deepest nesting level (scalars are depth 0).
    pub depth: usize,
    /// Total values, including nested ones.
    pub values: usize,
}

pub fn validate(input: &str) -> Result<JsonSummary, JsonError> {
    let v = parse(input)?;
    fn walk(v: &Value, depth: usize, max: &mut usize, count: &mut usize) {
        *count += 1;
        *max = (*max).max(depth);
        match v {
            Value::Array(a) => a.iter().for_each(|x| walk(x, depth + 1, max, count)),
            Value::Object(o) => o.values().for_each(|x| walk(x, depth + 1, max, count)),
            _ => {}
        }
    }
    let (mut depth, mut values) = (0, 0);
    walk(&v, 0, &mut depth, &mut values);
    let root = match v {
        Value::Object(_) => "object",
        Value::Array(_) => "array",
        Value::String(_) => "string",
        Value::Number(_) => "number",
        Value::Bool(_) => "boolean",
        Value::Null => "null",
    };
    Ok(JsonSummary {
        root,
        depth,
        values,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_preserves_key_order_and_indent() {
        let out = format(r#"{"zeta":1,"alpha":[true,null]}"#, 2).unwrap();
        assert_eq!(
            out,
            "{\n  \"zeta\": 1,\n  \"alpha\": [\n    true,\n    null\n  ]\n}"
        );
        assert!(format("[1]", 4).unwrap().contains("\n    1\n"));
    }

    #[test]
    fn minify_round_trip() {
        let pretty = format(r#"{ "a" : [1, 2], "b": {"c": "d e"} }"#, 2).unwrap();
        assert_eq!(minify(&pretty).unwrap(), r#"{"a":[1,2],"b":{"c":"d e"}}"#);
    }

    #[test]
    fn errors_have_positions() {
        let e = validate("{\n  \"a\": 1,\n  \"b\": ]\n}").unwrap_err();
        assert_eq!(e.position.line, 3);
        assert!(e.message.contains("expected value"), "{}", e.message);
        assert!(e.to_string().starts_with("invalid JSON at line 3"));
    }

    #[test]
    fn summary() {
        let s = validate(r#"{"a":[1,{"b":2}],"c":null}"#).unwrap();
        assert_eq!(
            s,
            JsonSummary {
                root: "object",
                depth: 3,
                values: 6
            }
        );
        assert_eq!(validate("42").unwrap().root, "number");
    }
}
