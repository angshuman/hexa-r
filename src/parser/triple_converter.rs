use crate::constants::{ID, LINK_DELIMITER};
use crate::graph::{Triple, TripleObject};
use serde_json::{Map, Value as JsonValue};
use std::collections::HashSet;

/// Convert JSON documents (with "id" at top) into SPO triples.
/// Nested objects without id get synthetic ids using parent#prop or parent#prop#index
/// Exactly mirrors the C# TripleConverter logic.
pub struct TripleConverter;

impl TripleConverter {
    pub fn from_json(obj: &JsonValue) -> Result<Vec<Triple>, String> {
        let mut triples = Vec::new();
        if let JsonValue::Object(o) = obj {
            Self::add_object(&mut triples, None, None, o, None)?;
        } else if let JsonValue::Array(arr) = obj {
            for item in arr {
                if let JsonValue::Object(o) = item {
                    Self::add_object(&mut triples, None, None, o, None)?;
                }
            }
        } else {
            return Err("root must be object or array of objects".into());
        }
        Ok(triples)
    }

    fn add_object(
        graph: &mut Vec<Triple>,
        source_id: Option<&str>,
        p: Option<&str>,
        obj: &Map<String, JsonValue>,
        index: Option<i32>,
    ) -> Result<String, String> {
        let current_id = obj
            .get(ID)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| "object missing required 'id' field".to_string())?;

        if let (Some(src), Some(pred)) = (source_id, p) {
            graph.push(Triple::new(
                src,
                pred,
                TripleObject::from_id_indexed(&current_id, index.unwrap_or(-1)),
            ));
        }

        for (key, val) in obj {
            if key == ID {
                continue;
            }
            Self::add_value(graph, &current_id, key, val, None)?;
        }
        Ok(current_id)
    }

    fn add_value(
        graph: &mut Vec<Triple>,
        s: &str,
        p: &str,
        token: &JsonValue,
        index: Option<i32>,
    ) -> Result<(), String> {
        match token {
            JsonValue::Object(o) => {
                let mut jobj = o.clone();
                if !jobj.contains_key(ID) {
                    let synth = if let Some(i) = index {
                        format!("{}{}{}{}{}", s, LINK_DELIMITER, p, LINK_DELIMITER, i)
                    } else {
                        format!("{}{}{}", s, LINK_DELIMITER, p)
                    };
                    jobj.insert(ID.to_string(), JsonValue::String(synth));
                }
                Self::add_object(graph, Some(s), Some(p), &jobj, index)?;
            }
            JsonValue::Array(arr) => {
                for (i, item) in arr.iter().enumerate() {
                    Self::add_value(graph, s, p, item, Some(i as i32))?;
                }
            }
            _ => {
                let to = TripleObject::from_json_value(token, index);
                graph.push(Triple::new(s, p, to));
            }
        }
        Ok(())
    }

    /// Reconstruct a JSON object (with nested objects expanded) from the graph for a root id.
    /// Uses seen set to avoid infinite recursion on cycles.
    pub fn to_json(id: &str, graph: &impl GraphLike, seen: &mut HashSet<String>) -> JsonValue {
        if seen.contains(id) {
            return JsonValue::Object(Map::from_iter([(ID.to_string(), JsonValue::String(id.to_string()))]));
        }
        seen.insert(id.to_string());

        let mut rsp = Map::new();
        rsp.insert(ID.to_string(), JsonValue::String(id.to_string()));

        let groupings = graph.get_subject_groupings(id);
        for (pred, objects) in groupings {
            let mut list: Vec<JsonValue> = vec![];
            for o in objects {
                if o.is_id {
                    let nested = Self::to_json(&o.value, graph, seen);
                    list.push(nested);
                } else {
                    list.push(o.to_typed_json());
                }
            }
            if list.len() == 1 {
                rsp.insert(pred, list.into_iter().next().unwrap());
            } else {
                rsp.insert(pred, JsonValue::Array(list));
            }
        }
        JsonValue::Object(rsp)
    }
}

/// Minimal trait so converter works with both Memory and Sled graphs
pub trait GraphLike {
    fn get_subject_groupings(&self, s: &str) -> Vec<(String, Vec<TripleObject>)>;
    fn s(&self, s: &str) -> Vec<Triple>;
}

impl GraphLike for crate::graph::MemoryGraph {
    fn get_subject_groupings(&self, s: &str) -> Vec<(String, Vec<TripleObject>)> {
        self.get_subject_groupings(s)
    }
    fn s(&self, s: &str) -> Vec<Triple> {
        crate::graph::MemoryGraph::s(self, s)
    }
}

// Note: SledGraph impl added in its file or via extension later
