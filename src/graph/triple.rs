use serde::{Deserialize, Serialize};
use serde_json::{Number, Value as JsonValue};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JsonTokenType {
    Null = 0,
    String = 1,
    Integer = 2,
    Float = 3,
    Boolean = 4,
    // others not heavily used
    Other = 99,
}

impl From<serde_json::Value> for JsonTokenType {
    fn from(v: serde_json::Value) -> Self {
        match v {
            JsonValue::Null => JsonTokenType::Null,
            JsonValue::String(_) => JsonTokenType::String,
            JsonValue::Number(n) if n.is_i64() || n.is_u64() => JsonTokenType::Integer,
            JsonValue::Number(_) => JsonTokenType::Float,
            JsonValue::Bool(_) => JsonTokenType::Boolean,
            _ => JsonTokenType::Other,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripleObject {
    pub value: String,
    pub is_id: bool,
    pub token_type: JsonTokenType,
    pub index: i32,
}

impl TripleObject {
    pub fn from_id(s: impl Into<String>) -> Self {
        Self {
            value: s.into(),
            is_id: true,
            token_type: JsonTokenType::String,
            index: -1,
        }
    }

    pub fn from_id_indexed(s: impl Into<String>, index: i32) -> Self {
        Self {
            value: s.into(),
            is_id: true,
            token_type: JsonTokenType::String,
            index,
        }
    }

    pub fn from_data(v: impl Into<String>) -> Self {
        Self {
            value: v.into(),
            is_id: false,
            token_type: JsonTokenType::String,
            index: -1,
        }
    }

    pub fn from_json_value(jv: &JsonValue, index: Option<i32>) -> Self {
        let (value, token_type) = match jv {
            JsonValue::Null => ("null".to_string(), JsonTokenType::Null),
            JsonValue::String(s) => (s.clone(), JsonTokenType::String),
            JsonValue::Number(n) => {
                let t = if n.is_i64() || n.is_u64() { JsonTokenType::Integer } else { JsonTokenType::Float };
                (n.to_string(), t)
            }
            JsonValue::Bool(b) => (b.to_string(), JsonTokenType::Boolean),
            JsonValue::Array(_) | JsonValue::Object(_) => {
                // should not happen here, handled in converter
                (jv.to_string(), JsonTokenType::Other)
            }
        };
        Self {
            value,
            is_id: false,
            token_type,
            index: index.unwrap_or(-1),
        }
    }

    pub fn from_id_str(s: &str) -> Self {
        Self::from_id(s)
    }

    pub fn to_typed_json(&self) -> JsonValue {
        if self.is_id {
            // IDs are always strings in output?
            return JsonValue::String(self.value.clone());
        }
        match self.token_type {
            JsonTokenType::Null => JsonValue::Null,
            JsonTokenType::String | JsonTokenType::Other => JsonValue::String(self.value.clone()),
            JsonTokenType::Integer => {
                if let Ok(i) = self.value.parse::<i64>() {
                    JsonValue::Number(Number::from(i))
                } else {
                    JsonValue::String(self.value.clone())
                }
            }
            JsonTokenType::Float => {
                if let Ok(f) = self.value.parse::<f64>() {
                    if let Some(n) = Number::from_f64(f) {
                        return JsonValue::Number(n);
                    }
                }
                JsonValue::String(self.value.clone())
            }
            JsonTokenType::Boolean => {
                let b = self.value == "true" || self.value == "1";
                JsonValue::Bool(b)
            }
        }
    }

    pub fn as_str(&self) -> &str {
        &self.value
    }

    pub fn is_null(&self) -> bool {
        self.value == "null" || self.value.is_empty() // careful
    }
}

impl PartialEq for TripleObject {
    fn eq(&self, other: &Self) -> bool {
        self.is_id == other.is_id
            && self.value == other.value
            && self.token_type == other.token_type
            && self.index == other.index
    }
}

impl Eq for TripleObject {}

impl std::hash::Hash for TripleObject {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.is_id.hash(state);
        self.value.hash(state);
        (self.token_type as u8).hash(state);
        self.index.hash(state);
    }
}

impl std::fmt::Display for TripleObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_id {
            write!(f, "<{}> c:{}", self.value, self.index)
        } else {
            write!(f, "{} c:{}", self.value, self.index)
        }
    }
}

// For key encoding, similar to C#
impl TripleObject {
    pub fn to_bytes_for_value(&self) -> Vec<u8> {
        // is_id (1 byte '0'/'1') + type (4 le i32) + utf8 value
        let mut out = Vec::with_capacity(5 + self.value.len());
        out.push(if self.is_id { b'1' } else { b'0' });
        out.extend_from_slice(&(self.token_type as i32).to_le_bytes());
        out.extend_from_slice(self.value.as_bytes());
        out
    }

    pub fn from_bytes_for_value(b: &[u8]) -> Self {
        if b.len() < 5 {
            return Self::from_data("");
        }
        let is_id = b[0] == b'1';
        let mut ty_bytes = [0u8; 4];
        ty_bytes.copy_from_slice(&b[1..5]);
        let ty = i32::from_le_bytes(ty_bytes);
        let token_type = match ty {
            0 => JsonTokenType::Null,
            1 => JsonTokenType::String,
            2 => JsonTokenType::Integer,
            3 => JsonTokenType::Float,
            4 => JsonTokenType::Boolean,
            _ => JsonTokenType::Other,
        };
        let val = String::from_utf8_lossy(&b[5..]).to_string();
        Self {
            value: val,
            is_id,
            token_type,
            index: -1, // index lives in key
        }
    }

} 

impl JsonTokenType {
    pub fn to_bytes_for_p(&self) -> Vec<u8> {
        (*self as i32).to_le_bytes().to_vec()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Triple {
    pub subject: String,
    pub predicate: String,
    pub object: TripleObject,
}

impl Triple {
    pub fn new(s: impl Into<String>, p: impl Into<String>, o: TripleObject) -> Self {
        Self {
            subject: s.into(),
            predicate: p.into(),
            object: o,
        }
    }

    pub fn to_string_n3(&self) -> String {
        format!("<{}> <{}> {} .", self.subject, self.predicate, self.object)
    }
}

impl std::fmt::Display for Triple {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_string_n3())
    }
}
