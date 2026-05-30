use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;

/// Query model mirroring ObjectQueryModel from C#.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Query {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub filter: Option<std::collections::HashMap<String, QueryUnit>>,
    #[serde(default)]
    pub continuation: Option<Continuation>,
    #[serde(default)]
    pub page_size: Option<usize>,
    #[serde(default, rename = "incoming")]
    pub has_subject: Option<Vec<LinkQuery>>, // incoming to these
    #[serde(default, rename = "outgoing")]
    pub has_object: Option<Vec<LinkQuery>>, // outgoing from these (children)
    // aggregates omitted for v1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryUnit {
    pub op: String,
    pub value: JsonValue,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkQuery {
    #[serde(default)]
    pub level: usize,
    pub path: String, // / separated or # , we normalize to /
    pub target: Query,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Continuation {
    pub s: String,
    pub p: String,
    #[serde(default)]
    pub o: Option<JsonValue>,
    #[serde(default)]
    pub is_id: bool,
    #[serde(default)]
    pub index: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryResponse {
    pub results: Vec<JsonValue>,
    pub continuation: Option<Continuation>,
    // aggregates...
}
