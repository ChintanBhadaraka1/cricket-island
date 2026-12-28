//! Reading JSON that can't be trusted: whatever is missing or odd becomes an empty value, never a panic.

use serde_json::Value;

/// Numbers from the network stay in a range where sums can't overflow.
const MOST: f64 = 1_000_000.0;

pub fn number(v: &Value) -> i32 {
    float(v).clamp(-MOST, MOST) as i32
}

/// Like `Number(v) || 0` in JavaScript: also reads numbers that arrive as text.
pub fn float(v: &Value) -> f64 {
    let n = match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => s.trim().parse().unwrap_or(0.0),
        Value::Bool(b) => *b as u8 as f64,
        _ => 0.0,
    };
    if n.is_finite() { n } else { 0.0 }
}

pub fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

pub fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// True for true, numbers other than 0 and text that isn't empty.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// Overs such as "14.3" or 14.3 to balls.
pub fn balls(v: &Value) -> i32 {
    super::engine::to_balls(&text(v))
}
