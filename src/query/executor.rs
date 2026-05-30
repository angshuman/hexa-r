use crate::constants::{ANY_PATH, PATH_DELIMITER};
use crate::error::{HexaError, Result};
use crate::graph::{SledGraph, Triple, TripleObject};
use crate::query::model::{Continuation, LinkQuery, Query, QueryResponse, QueryUnit};
use crate::store::Store;
use serde_json::Value as JsonValue;
use std::collections::HashSet;

pub struct QueryExecutor<'a> {
    store: &'a Store,
    graph: &'a SledGraph,
}

impl<'a> QueryExecutor<'a> {
    pub fn new(store: &'a Store, graph: &'a SledGraph) -> Self {
        Self { store, graph }
    }

    pub fn query(&self, q: &Query) -> Result<QueryResponse> {
        let page_size = q.page_size.unwrap_or(crate::constants::DEFAULT_PAGE_SIZE);

        if let Some(id) = &q.id {
            if let Some(obj) = self.store.get(id)? {
                return Ok(QueryResponse {
                    results: vec![obj],
                    continuation: None,
                });
            }
            return Ok(QueryResponse {
                results: vec![],
                continuation: None,
            });
        }

        let filter = q.filter.as_ref().ok_or_else(|| HexaError::Store("at least one filter required".into()))?;
        if filter.is_empty() {
            return Err(HexaError::Store("at least one filter required".into()));
        }

        // Start with first filter using PO or P index + comparator (with proper seek continuation)
        let (first_key, first_unit) = filter.iter().next().unwrap();
        let mut candidates = self.create_constraint(first_key, first_unit, q.continuation.as_ref())?;

        // Apply remaining filters (note: for full correctness on large pages, continuation is primarily on the first constraint)
        for (k, u) in filter.iter().skip(1) {
            candidates = self.apply_constraint(candidates, k, u)?;
        }

        // Apply outgoing links (HasObject)
        if let Some(outs) = &q.has_object {
            for link in outs {
                candidates = self.apply_outgoing(candidates, link)?;
            }
        }

        // Apply incoming links
        if let Some(ins) = &q.has_subject {
            for link in ins {
                candidates = self.apply_incoming(candidates, link)?;
            }
        }

        // Dedup + take page + build response objects
        let mut seen = HashSet::new();
        let mut results = vec![];
        let mut last_cont: Option<Continuation> = None;

        for t in candidates {
            if seen.contains(&t.subject) {
                continue;
            }
            seen.insert(t.subject.clone());

            if results.len() >= page_size {
                last_cont = Some(Continuation {
                    s: t.subject,
                    p: t.predicate,
                    o: Some(t.object.to_typed_json()),
                    is_id: t.object.is_id,
                    index: t.object.index,
                });
                break;
            }

            if let Some(obj) = self.store.get(&t.subject)? {
                results.push(obj);
            }
        }

        Ok(QueryResponse {
            results,
            continuation: last_cont,
        })
    }

    fn create_constraint(&self, key: &str, unit: &QueryUnit, cont: Option<&Continuation>) -> Result<Vec<Triple>> {
        let input = &unit.value;

        // Convert Continuation -> Triple for seek (if present)
        let cont_triple: Option<Triple> = cont.map(|c| {
            let o = TripleObject {
                value: c.o.as_ref().map(|v| v.to_string()).unwrap_or_default(),
                is_id: c.is_id,
                token_type: crate::graph::JsonTokenType::String, // best effort; real type not serialized in model
                index: c.index,
            };
            Triple::new(&c.s, &c.p, o)
        });

        match unit.op.as_str() {
            "eq" => {
                let o = TripleObject::from_json_value(input, None);
                let ts = if let Some(ref ct) = cont_triple {
                    self.graph.po_after(key, &o, Some(ct))
                } else {
                    self.graph.po(key, &o)
                };
                Ok(ts)
            }
            "gt" | "ge" | "lt" | "le" | "contains" => {
                let ts = if let Some(ref ct) = cont_triple {
                    self.graph.p_after(key, Some(ct))
                } else {
                    self.graph.p(key)
                };
                Ok(ts.into_iter().filter(|t| self.comparator(t, unit)).collect())
            }
            _ => Err(HexaError::UnknownComparator(unit.op.clone())),
        }
    }

    fn apply_constraint(&self, input: Vec<Triple>, key: &str, unit: &QueryUnit) -> Result<Vec<Triple>> {
        match unit.op.as_str() {
            "eq" => {
                let o = TripleObject::from_json_value(&unit.value, None);
                Ok(input.into_iter().filter(|t| self.graph.exists(&t.subject, key, &o).unwrap_or(false)).collect())
            }
            "gt" | "ge" | "lt" | "le" | "contains" => {
                Ok(input.into_iter().filter(|t| self.comparator(t, unit)).collect())
            }
            _ => Err(HexaError::UnknownComparator(unit.op.clone())),
        }
    }

    fn comparator(&self, t: &Triple, unit: &QueryUnit) -> bool {
        let jv = t.object.to_typed_json();
        let target = &unit.value;
        match unit.op.as_str() {
            "gt" => json_gt(&jv, target),
            "ge" => json_ge(&jv, target),
            "lt" => json_lt(&jv, target),
            "le" => json_le(&jv, target),
            "contains" => jv.as_str().map_or(false, |s| s.contains(target.as_str().unwrap_or(""))),
            _ => false,
        }
    }

    fn apply_outgoing(&self, source: Vec<Triple>, link: &LinkQuery) -> Result<Vec<Triple>> {
        if link.path.is_empty() {
            return Err(HexaError::PathEmpty);
        }
        let paths: Vec<&str> = link.path.split(PATH_DELIMITER).collect();

        let matched: Vec<Triple> = source
            .into_iter()
            .filter(|t| {
                let targets = if link.level == 0 {
                    self.get_by_link(&[t.subject.clone()], &paths, true)
                } else {
                    self.get_by_level(&[t.subject.clone()], link.level, true)
                };
                targets.iter().any(|tgt| self.subject_matches(tgt, &link.target))
            })
            .collect();
        Ok(matched)
    }

    fn apply_incoming(&self, source: Vec<Triple>, link: &LinkQuery) -> Result<Vec<Triple>> {
        if link.path.is_empty() {
            return Err(HexaError::PathEmpty);
        }
        let mut paths: Vec<&str> = link.path.split(PATH_DELIMITER).collect();
        paths.reverse();

        let matched: Vec<Triple> = source
            .into_iter()
            .filter(|t| {
                let targets = if link.level == 0 {
                    self.get_by_link(&[t.subject.clone()], &paths, false)
                } else {
                    self.get_by_level(&[t.subject.clone()], link.level, false)
                };
                targets.iter().any(|tgt| self.subject_matches(tgt, &link.target))
            })
            .collect();
        Ok(matched)
    }

    fn get_by_link(&self, sources: &[String], segments: &[&str], outgoing: bool) -> Vec<String> {
        if segments.is_empty() {
            return sources.to_vec();
        }
        let seg = segments[0];
        let rest = &segments[1..];
        let mut next = vec![];
        for src in sources {
            let kids: Vec<String> = if seg == ANY_PATH {
                if outgoing {
                    self.graph.s(src).into_iter().filter(|x| x.object.is_id).map(|x| x.object.value).collect()
                } else {
                    self.graph.o(&TripleObject::from_id(src)).into_iter().map(|x| x.subject).collect()
                }
            } else if outgoing {
                self.graph.sp(src, seg).into_iter().filter(|x| x.object.is_id).map(|x| x.object.value).collect()
            } else {
                self.graph.po(seg, &TripleObject::from_id(src)).into_iter().map(|x| x.subject).collect()
            };
            next.extend(kids);
        }
        let mut res = self.get_by_link(&next, rest, outgoing);
        res.extend_from_slice(sources);
        res
    }

    fn get_by_level(&self, sources: &[String], level: usize, outgoing: bool) -> Vec<String> {
        if level == 0 {
            return vec![];
        }
        let mut next = vec![];
        for src in sources {
            let kids: Vec<String> = if outgoing {
                self.graph.s(src).into_iter().filter(|x| x.object.is_id).map(|x| x.object.value).collect()
            } else {
                self.graph.o(&TripleObject::from_id(src)).into_iter().map(|x| x.subject).collect()
            };
            let deeper = self.get_by_level(&kids, level - 1, outgoing);
            next.extend(deeper);
        }
        let mut all = sources.to_vec();
        all.extend(next);
        all.sort();
        all.dedup();
        all
    }

    fn subject_matches(&self, subject: &str, target: &Query) -> bool {
        if let Some(tid) = &target.id {
            return subject == tid;
        }
        if let Some(f) = &target.filter {
            for (k, u) in f {
                match u.op.as_str() {
                    "eq" => {
                        let o = TripleObject::from_json_value(&u.value, None);
                        if !self.graph.exists(subject, k, &o).unwrap_or(false) {
                            return false;
                        }
                    }
                    "gt" | "ge" | "lt" | "le" | "contains" => {
                        let any = self.graph.sp(subject, k).into_iter().any(|t| self.comparator(&t, u));
                        if !any {
                            return false;
                        }
                    }
                    _ => return false,
                }
            }
        }
        true
    }
}

// JSON comparison helpers (port of JValue.CompareTo behavior for supported types)
fn json_gt(a: &JsonValue, b: &JsonValue) -> bool {
    match (a, b) {
        (JsonValue::Number(na), JsonValue::Number(nb)) => {
            if let (Some(ia), Some(ib)) = (na.as_i64(), nb.as_i64()) {
                ia > ib
            } else if let (Some(fa), Some(fb)) = (na.as_f64(), nb.as_f64()) {
                fa > fb
            } else {
                false
            }
        }
        (JsonValue::String(sa), JsonValue::String(sb)) => sa > sb,
        _ => false,
    }
}
fn json_ge(a: &JsonValue, b: &JsonValue) -> bool {
    json_gt(a, b) || json_eq(a, b)
}
fn json_lt(a: &JsonValue, b: &JsonValue) -> bool {
    json_gt(b, a)
}
fn json_le(a: &JsonValue, b: &JsonValue) -> bool {
    json_lt(a, b) || json_eq(a, b)
}
fn json_eq(a: &JsonValue, b: &JsonValue) -> bool {
    a == b
}
