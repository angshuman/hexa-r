//! Key encoding for the 6-way hexastore indices using 3 physical indexes (S, P, O).
//! Replicates the C# KeySegments + KeyConfig logic as closely as possible for
//! equivalent sort order and prefix scan behavior.

use super::triple::TripleObject;

pub const BYTE_ZERO: &[u8] = &[0];
pub const BYTE_ONE: &[u8] = &[1];
pub const BYTE_FALSE: &[u8] = &[b'0'];
pub const BYTE_TRUE: &[u8] = &[b'1'];
pub const BYTE_S: &[u8] = &[b'.', b'S'];
pub const BYTE_P: &[u8] = &[b'.', b'P'];
pub const BYTE_O: &[u8] = &[b'.', b'O'];

#[inline]
pub fn concat(parts: &[&[u8]]) -> Vec<u8> {
    let len: usize = parts.iter().map(|p| p.len()).sum();
    let mut out = Vec::with_capacity(len);
    for p in parts {
        out.extend_from_slice(p);
    }
    out
}

#[inline]
pub fn get_bytes(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

pub fn byte_compare(a: &[u8], b: &[u8]) -> std::cmp::Ordering {
    a.cmp(b)
}

/// Builds the three keys (S-key, P-key, O-key) for a triple in a named graph.
pub struct KeySegments {
    pub name: Vec<u8>,
    pub s: Vec<u8>,
    pub p: Vec<u8>,
    pub o: Vec<u8>,
    pub is_id: Vec<u8>,
    pub index: Vec<u8>,
    pub token_type: Vec<u8>,

    s_key: Option<Vec<u8>>,
    p_key: Option<Vec<u8>>,
    o_key: Option<Vec<u8>>,
}

impl KeySegments {
    pub fn new(name: &str, s: &str, p: &str, o: &TripleObject) -> Self {
        let name_b = get_bytes(name);
        let s_b = get_bytes(s);
        let p_b = get_bytes(p);
        let o_b = get_bytes(&o.value);
        let is_id_b = if o.is_id { BYTE_TRUE.to_vec() } else { BYTE_FALSE.to_vec() };
        let idx_b = o.index.to_le_bytes().to_vec();
        let ty_b = (o.token_type as i32).to_le_bytes().to_vec();

        Self {
            name: name_b,
            s: s_b,
            p: p_b,
            o: o_b,
            is_id: is_id_b,
            index: idx_b,
            token_type: ty_b,
            s_key: None,
            p_key: None,
            o_key: None,
        }
    }

    pub fn from_triple(name: &str, t: &super::triple::Triple) -> Self {
        Self::new(name, &t.subject, &t.predicate, &t.object)
    }

    pub fn get_keys(&mut self) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        if self.s_key.is_none() {
            let z = BYTE_ZERO;
            let s_key = concat(&[
                &self.name,
                BYTE_S,
                z,
                &self.s,
                z,
                &self.p,
                z,
                &self.index,
            ]);
            let p_key = concat(&[
                &self.name,
                BYTE_P,
                z,
                &self.p,
                z,
                &self.is_id,
                z,
                &self.o,
                z,
                &self.s,
                z,
                &self.index,
            ]);
            let o_key = concat(&[
                &self.name,
                BYTE_O,
                z,
                &self.is_id,
                z,
                &self.o,
                z,
                &self.s,
                z,
                &self.p,
                z,
                &self.index,
            ]);
            self.s_key = Some(s_key);
            self.p_key = Some(p_key);
            self.o_key = Some(o_key);
        }
        (
            self.s_key.clone().unwrap(),
            self.p_key.clone().unwrap(),
            self.o_key.clone().unwrap(),
        )
    }

    pub fn get_p_prefix_for_exists(&self) -> Vec<u8> {
        let z = BYTE_ZERO;
        concat(&[
            &self.name,
            BYTE_P,
            z,
            &self.p,
            z,
            &self.is_id,
            z,
            &self.o,
            z,
            &self.s,
        ])
    }

    // Helpers for range starts (prefixes)
    pub fn name_s_prefix(name: &str) -> Vec<u8> {
        concat(&[&get_bytes(name), BYTE_S])
    }

    pub fn name_s_subject_prefix(name: &str, subject: &str) -> Vec<u8> {
        let z = BYTE_ZERO;
        concat(&[&get_bytes(name), BYTE_S, z, &get_bytes(subject)])
    }

    pub fn name_s_sp_prefix(name: &str, s: &str, p: &str) -> Vec<u8> {
        let z = BYTE_ZERO;
        concat(&[
            &get_bytes(name),
            BYTE_S,
            z,
            &get_bytes(s),
            z,
            &get_bytes(p),
        ])
    }

    pub fn name_s_spi_prefix(name: &str, s: &str, p: &str, index: i32) -> Vec<u8> {
        let z = BYTE_ZERO;
        let ib = index.to_le_bytes();
        concat(&[
            &get_bytes(name),
            BYTE_S,
            z,
            &get_bytes(s),
            z,
            &get_bytes(p),
            z,
            &ib,
        ])
    }

    pub fn name_o_object_prefix(name: &str, o: &TripleObject) -> Vec<u8> {
        let z = BYTE_ZERO;
        let isb = if o.is_id { BYTE_TRUE } else { BYTE_FALSE };
        concat(&[
            &get_bytes(name),
            BYTE_O,
            z,
            isb,
            z,
            &get_bytes(&o.value),
        ])
    }

    pub fn name_o_subject_prefix(name: &str, o: &TripleObject, s: &str) -> Vec<u8> {
        let z = BYTE_ZERO;
        let isb = if o.is_id { BYTE_TRUE } else { BYTE_FALSE };
        concat(&[
            &get_bytes(name),
            BYTE_O,
            z,
            isb,
            z,
            &get_bytes(&o.value),
            z,
            &get_bytes(s),
        ])
    }

    pub fn name_p_predicate_prefix(name: &str, p: &str) -> Vec<u8> {
        let z = BYTE_ZERO;
        concat(&[&get_bytes(name), BYTE_P, z, &get_bytes(p)])
    }

    pub fn name_p_all_predicates(name: &str) -> Vec<u8> {
        concat(&[&get_bytes(name), BYTE_P])
    }

    pub fn name_p_po_prefix(name: &str, p: &str, o: &TripleObject) -> Vec<u8> {
        let z = BYTE_ZERO;
        let isb = if o.is_id { BYTE_TRUE } else { BYTE_FALSE };
        concat(&[
            &get_bytes(name),
            BYTE_P,
            z,
            &get_bytes(p),
            z,
            isb,
            z,
            &get_bytes(&o.value),
        ])
    }
}

/// Split helper (for debugging/continuation, mirrors C# Split on 0 bytes)
pub fn split_on_zero(input: &[u8]) -> Vec<Vec<u8>> {
    if input.is_empty() {
        return vec![];
    }
    let mut list = vec![];
    let mut last = 0;
    for (i, &b) in input.iter().enumerate() {
        if b == 0 {
            if i > last {
                list.push(input[last..i].to_vec());
            }
            last = i + 1;
        }
    }
    if last < input.len() {
        list.push(input[last..].to_vec());
    }
    list
}
