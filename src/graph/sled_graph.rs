use super::key_encoding::{self as ke, KeySegments};
use super::triple::{Triple, TripleObject};
use sled::{Db, Tree};
use std::path::Path;

/// Persistent hexastore graph using a single sled Tree.
/// Keys follow the exact C#-style encoding for S/P/O indexes so that
/// prefix scans give the 6 access patterns efficiently.
pub struct SledGraph {
    pub name: String,
    tree: Tree,
}

impl SledGraph {
    pub fn open(db: &Db, graph_name: &str) -> sled::Result<Self> {
        let tree = db.open_tree(graph_name)?;
        Ok(Self {
            name: graph_name.to_string(),
            tree,
        })
    }

    pub fn open_path(path: impl AsRef<Path>, graph_name: &str) -> sled::Result<Self> {
        let db = sled::open(path)?;
        Self::open(&db, graph_name)
    }

    fn assert_internal(&self, s: &str, p: &str, o: &TripleObject) -> sled::Result<bool> {
        if s.is_empty() || p.is_empty() || o.value.is_empty() {
            return Ok(false);
        }
        if self.exists(s, p, o)? {
            return Ok(false);
        }

        let mut ks = KeySegments::new(&self.name, s, p, o);
        let (skey, pkey, okey) = ks.get_keys();

        let serialized_o = o.to_bytes_for_value();

        // Use batch for atomicity (like C# WriteBatch)
        let mut batch = sled::Batch::default();
        batch.insert(skey, serialized_o.clone());
        batch.insert(pkey, o.token_type.to_bytes_for_p()); // small marker for type in P
        if o.is_id {
            batch.insert(okey, o.token_type.to_bytes_for_p());
        }
        self.tree.apply_batch(batch)?;
        Ok(true)
    }

    pub fn assert(&self, t: &Triple) -> sled::Result<bool> {
        self.assert_internal(&t.subject, &t.predicate, &t.object)
    }

    pub fn assert_many(&self, triples: &[Triple]) -> sled::Result<usize> {
        let mut count = 0;
        let mut batch = sled::Batch::default();
        for t in triples {
            if self.exists(&t.subject, &t.predicate, &t.object).unwrap_or(false) {
                continue;
            }
            let mut ks = KeySegments::new(&self.name, &t.subject, &t.predicate, &t.object);
            let (skey, pkey, okey) = ks.get_keys();
            let val = t.object.to_bytes_for_value();
            batch.insert(skey, val.clone());
            batch.insert(pkey, t.object.token_type.to_bytes_for_p());
            if t.object.is_id {
                batch.insert(okey, t.object.token_type.to_bytes_for_p());
            }
            count += 1;
        }
        if count > 0 {
            self.tree.apply_batch(batch)?;
        }
        Ok(count)
    }

    pub fn retract(&self, s: &str, p: &str, o: &TripleObject) -> sled::Result<bool> {
        if !self.exists(s, p, o)? {
            return Ok(false);
        }
        let mut ks = KeySegments::new(&self.name, s, p, o);
        let (skey, pkey, okey) = ks.get_keys();

        let mut batch = sled::Batch::default();
        batch.remove(skey);
        batch.remove(pkey);
        if o.is_id {
            batch.remove(okey);
        }
        self.tree.apply_batch(batch)?;
        Ok(true)
    }

    pub fn batch_retract_assert(&self, retract: &[Triple], assert: &[Triple]) -> sled::Result<()> {
        let mut batch = sled::Batch::default();

        for t in retract {
            let mut ks = KeySegments::new(&self.name, &t.subject, &t.predicate, &t.object);
            let (sk, pk, ok) = ks.get_keys();
            batch.remove(sk);
            batch.remove(pk);
            if t.object.is_id {
                batch.remove(ok);
            }
        }

        for t in assert {
            let mut ks = KeySegments::new(&self.name, &t.subject, &t.predicate, &t.object);
            let (sk, pk, ok) = ks.get_keys();
            let val = t.object.to_bytes_for_value();
            batch.insert(sk, val.clone());
            batch.insert(pk, t.object.token_type.to_bytes_for_p());
            if t.object.is_id {
                batch.insert(ok, t.object.token_type.to_bytes_for_p());
            }
        }

        self.tree.apply_batch(batch)?;
        Ok(())
    }

    pub fn exists(&self, s: &str, p: &str, o: &TripleObject) -> sled::Result<bool> {
        let ks = KeySegments::new(&self.name, s, p, o);
        // Use P index range for existence check (efficient)
        let prefix = ks.get_p_prefix_for_exists();
        let start = ke::concat(&[&prefix, ke::BYTE_ZERO]);
        let end = ke::concat(&[&prefix, ke::BYTE_ONE]);

        for res in self.tree.range(start..end) {
            let (_k, _v) = res?;
            return Ok(true); // any hit means exists (we only stored marker)
        }
        Ok(false)
    }

    // === The 6 query patterns using prefix scans ===

    fn iter_triples_from_range(&self, start: Vec<u8>, end: Vec<u8>) -> Vec<Triple> {
        let mut out = vec![];
        for item in self.tree.range(start..end) {
            if let Ok((k, v)) = item {
                if let Some(t) = decode_triple_from_key_value(&self.name, &k, &v) {
                    out.push(t);
                }
            }
        }
        out
    }

    pub fn s(&self, s: &str) -> Vec<Triple> {
        let start = ke::concat(&[&KeySegments::name_s_subject_prefix(&self.name, s), ke::BYTE_ZERO]);
        let end = ke::concat(&[&KeySegments::name_s_subject_prefix(&self.name, s), ke::BYTE_ONE]);
        self.iter_triples_from_range(start, end)
    }

    pub fn sp(&self, s: &str, p: &str) -> Vec<Triple> {
        let start = ke::concat(&[&KeySegments::name_s_sp_prefix(&self.name, s, p), ke::BYTE_ZERO]);
        let end = ke::concat(&[&KeySegments::name_s_sp_prefix(&self.name, s, p), ke::BYTE_ONE]);
        self.iter_triples_from_range(start, end)
    }

    pub fn spi(&self, s: &str, p: &str, index: i32) -> Option<Triple> {
        let key = KeySegments::name_s_spi_prefix(&self.name, s, p, index);
        if let Ok(Some(val)) = self.tree.get(key) {
            let to = TripleObject::from_bytes_for_value(&val);
            return Some(Triple::new(s, p, to));
        }
        None
    }

    pub fn p(&self, p: &str) -> Vec<Triple> {
        let start = ke::concat(&[&KeySegments::name_p_predicate_prefix(&self.name, p), ke::BYTE_ZERO]);
        let end = ke::concat(&[&KeySegments::name_p_predicate_prefix(&self.name, p), ke::BYTE_ONE]);
        self.iter_triples_from_range(start, end)
    }

    pub fn po(&self, p: &str, o: &TripleObject) -> Vec<Triple> {
        let start = ke::concat(&[&KeySegments::name_p_po_prefix(&self.name, p, o), ke::BYTE_ZERO]);
        let end = ke::concat(&[&KeySegments::name_p_po_prefix(&self.name, p, o), ke::BYTE_ONE]);
        self.iter_triples_from_range(start, end)
    }

    pub fn o(&self, o: &TripleObject) -> Vec<Triple> {
        let start = ke::concat(&[&KeySegments::name_o_object_prefix(&self.name, o), ke::BYTE_ZERO]);
        let end = ke::concat(&[&KeySegments::name_o_object_prefix(&self.name, o), ke::BYTE_ONE]);
        self.iter_triples_from_range(start, end)
    }

    pub fn os(&self, o: &TripleObject, s: &str) -> Vec<Triple> {
        let start = ke::concat(&[&KeySegments::name_o_subject_prefix(&self.name, o, s), ke::BYTE_ZERO]);
        let end = ke::concat(&[&KeySegments::name_o_subject_prefix(&self.name, o, s), ke::BYTE_ONE]);
        self.iter_triples_from_range(start, end)
    }

    pub fn get_subject_groupings(&self, s: &str) -> Vec<(String, Vec<TripleObject>)> {
        // Scan S prefix for s, group by p
        let mut groups: std::collections::HashMap<String, Vec<TripleObject>> = Default::default();
        let start = ke::concat(&[&KeySegments::name_s_subject_prefix(&self.name, s), ke::BYTE_ZERO]);
        let end = ke::concat(&[&KeySegments::name_s_subject_prefix(&self.name, s), ke::BYTE_ONE]);

        for item in self.tree.range(start..end) {
            if let Ok((k, v)) = item {
                if let Some(t) = decode_triple_from_key_value(&self.name, &k, &v) {
                    groups.entry(t.predicate).or_default().push(t.object);
                }
            }
        }
        groups.into_iter().collect()
    }

    pub fn all_triples(&self) -> Vec<Triple> {
        let start = ke::concat(&[&KeySegments::name_s_prefix(&self.name), ke::BYTE_ZERO]);
        let end = ke::concat(&[&KeySegments::name_s_prefix(&self.name), ke::BYTE_ONE]);
        self.iter_triples_from_range(start, end)
    }

    // === Full seek-based continuation support (mirrors C# RocksGraph exactly) ===

    fn compute_cont_start(&self, cont: &Triple) -> Option<Vec<u8>> {
        let mut ks = KeySegments::from_triple(&self.name, cont);
        let (skey, _pkey, _okey) = ks.get_keys();
        Some(ke::concat(&[&skey, ke::BYTE_ONE]))
    }

    pub fn s_after(&self, s: &str, cont: Option<&Triple>) -> Vec<Triple> {
        let base_start = ke::concat(&[&KeySegments::name_s_subject_prefix(&self.name, s), ke::BYTE_ZERO]);
        let base_end = ke::concat(&[&KeySegments::name_s_subject_prefix(&self.name, s), ke::BYTE_ONE]);

        let start = if let Some(c) = cont {
            if let Some(cont_start) = self.compute_cont_start(c) {
                if ke::byte_compare(&cont_start, &base_start) < std::cmp::Ordering::Equal {
                    // invalid, before range - treat as start
                    base_start
                } else if ke::byte_compare(&cont_start, &base_end) > std::cmp::Ordering::Equal {
                    return vec![];
                } else {
                    cont_start
                }
            } else {
                base_start
            }
        } else {
            base_start
        };

        self.iter_triples_from_range(start, base_end)
    }

    pub fn sp_after(&self, s: &str, p: &str, cont: Option<&Triple>) -> Vec<Triple> {
        let base_start = ke::concat(&[&KeySegments::name_s_sp_prefix(&self.name, s, p), ke::BYTE_ZERO]);
        let base_end = ke::concat(&[&KeySegments::name_s_sp_prefix(&self.name, s, p), ke::BYTE_ONE]);

        let start = if let Some(c) = cont {
            if let Some(cont_start) = self.compute_cont_start(c) {
                if ke::byte_compare(&cont_start, &base_start) < std::cmp::Ordering::Equal {
                    base_start
                } else if ke::byte_compare(&cont_start, &base_end) > std::cmp::Ordering::Equal {
                    return vec![];
                } else {
                    cont_start
                }
            } else {
                base_start
            }
        } else {
            base_start
        };
        self.iter_triples_from_range(start, base_end)
    }

    pub fn p_after(&self, p: &str, cont: Option<&Triple>) -> Vec<Triple> {
        let base_start = ke::concat(&[&KeySegments::name_p_predicate_prefix(&self.name, p), ke::BYTE_ZERO]);
        let base_end = ke::concat(&[&KeySegments::name_p_predicate_prefix(&self.name, p), ke::BYTE_ONE]);
        let start = if let Some(c) = cont {
            if let Some(cont_start) = self.compute_cont_start(c) {
                if ke::byte_compare(&cont_start, &base_start) < std::cmp::Ordering::Equal { base_start } else if ke::byte_compare(&cont_start, &base_end) > std::cmp::Ordering::Equal { return vec![]; } else { cont_start }
            } else { base_start }
        } else { base_start };
        self.iter_triples_from_range(start, base_end)
    }

    pub fn po_after(&self, p: &str, o: &TripleObject, cont: Option<&Triple>) -> Vec<Triple> {
        let base_start = ke::concat(&[&KeySegments::name_p_po_prefix(&self.name, p, o), ke::BYTE_ZERO]);
        let base_end = ke::concat(&[&KeySegments::name_p_po_prefix(&self.name, p, o), ke::BYTE_ONE]);
        let start = if let Some(c) = cont {
            if let Some(cont_start) = self.compute_cont_start(c) {
                if ke::byte_compare(&cont_start, &base_start) < std::cmp::Ordering::Equal { base_start } else if ke::byte_compare(&cont_start, &base_end) > std::cmp::Ordering::Equal { return vec![]; } else { cont_start }
            } else { base_start }
        } else { base_start };
        self.iter_triples_from_range(start, base_end)
    }

    pub fn o_after(&self, o: &TripleObject, cont: Option<&Triple>) -> Vec<Triple> {
        let base_start = ke::concat(&[&KeySegments::name_o_object_prefix(&self.name, o), ke::BYTE_ZERO]);
        let base_end = ke::concat(&[&KeySegments::name_o_object_prefix(&self.name, o), ke::BYTE_ONE]);
        let start = if let Some(c) = cont {
            if let Some(cont_start) = self.compute_cont_start(c) {
                if ke::byte_compare(&cont_start, &base_start) < std::cmp::Ordering::Equal { base_start } else if ke::byte_compare(&cont_start, &base_end) > std::cmp::Ordering::Equal { return vec![]; } else { cont_start }
            } else { base_start }
        } else { base_start };
        self.iter_triples_from_range(start, base_end)
    }

    pub fn os_after(&self, o: &TripleObject, s: &str, cont: Option<&Triple>) -> Vec<Triple> {
        let base_start = ke::concat(&[&KeySegments::name_o_subject_prefix(&self.name, o, s), ke::BYTE_ZERO]);
        let base_end = ke::concat(&[&KeySegments::name_o_subject_prefix(&self.name, o, s), ke::BYTE_ONE]);
        let start = if let Some(c) = cont {
            if let Some(cont_start) = self.compute_cont_start(c) {
                if ke::byte_compare(&cont_start, &base_start) < std::cmp::Ordering::Equal { base_start } else if ke::byte_compare(&cont_start, &base_end) > std::cmp::Ordering::Equal { return vec![]; } else { cont_start }
            } else { base_start }
        } else { base_start };
        self.iter_triples_from_range(start, base_end)
    }
}

fn decode_triple_from_key_value(_name: &str, key: &[u8], value: &[u8]) -> Option<Triple> {
    // Simplified decoder: inspect which index the key came from by the marker byte
    // This mirrors TripleExtensions.ToTriple in C#
    if key.len() < 4 {
        return None;
    }
    // Find first 0 after the graph marker area
    let first_z = key.iter().position(|&b| b == 0)?;
    let marker_pos = first_z - 1;
    let marker = key[marker_pos];

    let mut s = String::new();
    let mut p = String::new();
    let mut o = String::new();
    let mut is_id = false;
    let mut index = -1i32;
    let mut token_type = super::triple::JsonTokenType::String;

    match marker {
        b'S' => {
            // key layout after name.S\0 : s \0 p \0 index(4)
            let parts: Vec<&[u8]> = key[first_z + 1..].split(|&b| b == 0).collect();
            if parts.len() >= 3 {
                s = String::from_utf8_lossy(parts[0]).to_string();
                p = String::from_utf8_lossy(parts[1]).to_string();
                if parts[2].len() == 4 {
                    index = i32::from_le_bytes(parts[2].try_into().unwrap_or([0; 4]));
                }
            }
            let to = TripleObject::from_bytes_for_value(value);
            o = to.value.clone();
            is_id = to.is_id;
            token_type = to.token_type;
        }
        b'P' => {
            let parts: Vec<&[u8]> = key[first_z + 1..].split(|&b| b == 0).collect();
            if parts.len() >= 5 {
                p = String::from_utf8_lossy(parts[0]).to_string();
                is_id = parts[1].get(0) == Some(&b'1');
                o = String::from_utf8_lossy(parts[2]).to_string();
                s = String::from_utf8_lossy(parts[3]).to_string();
                if parts[4].len() == 4 {
                    index = i32::from_le_bytes(parts[4].try_into().unwrap_or([0; 4]));
                }
            }
            // value for P is just the type bytes (we stored 4 bytes)
            if value.len() >= 4 {
                let ty = i32::from_le_bytes(value[..4].try_into().unwrap_or([0; 4]));
                token_type = match ty {
                    2 => super::triple::JsonTokenType::Integer,
                    3 => super::triple::JsonTokenType::Float,
                    4 => super::triple::JsonTokenType::Boolean,
                    _ => super::triple::JsonTokenType::String,
                };
            }
        }
        b'O' => {
            let parts: Vec<&[u8]> = key[first_z + 1..].split(|&b| b == 0).collect();
            if parts.len() >= 5 {
                is_id = parts[0].get(0) == Some(&b'1');
                o = String::from_utf8_lossy(parts[1]).to_string();
                s = String::from_utf8_lossy(parts[2]).to_string();
                p = String::from_utf8_lossy(parts[3]).to_string();
                if parts[4].len() == 4 {
                    index = i32::from_le_bytes(parts[4].try_into().unwrap_or([0; 4]));
                }
            }
            if value.len() >= 4 {
                let ty = i32::from_le_bytes(value[..4].try_into().unwrap_or([0; 4]));
                token_type = match ty {
                    2 => super::triple::JsonTokenType::Integer,
                    3 => super::triple::JsonTokenType::Float,
                    4 => super::triple::JsonTokenType::Boolean,
                    _ => super::triple::JsonTokenType::String,
                };
            }
        }
        _ => return None,
    }

    Some(Triple {
        subject: s,
        predicate: p,
        object: TripleObject {
            value: o,
            is_id,
            token_type,
            index,
        },
    })
}

impl crate::parser::GraphLike for SledGraph {
    fn get_subject_groupings(&self, s: &str) -> Vec<(String, Vec<crate::graph::TripleObject>)> {
        SledGraph::get_subject_groupings(self, s)
    }

    fn s(&self, s: &str) -> Vec<crate::graph::Triple> {
        SledGraph::s(self, s)
    }
}
