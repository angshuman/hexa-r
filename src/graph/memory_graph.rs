use super::triple::{Triple, TripleObject};
use std::collections::{HashMap, HashSet};

/// In-memory implementation of the 3-index hexastore (spo, pos, osp)
/// mirroring the C# MemoryGraph semantics and structure.
#[derive(Debug, Default)]
pub struct MemoryGraph {
    pub name: String,
    spo: HashMap<String, HashMap<String, HashSet<TripleObject>>>,
    pos: HashMap<String, HashMap<TripleObject, HashSet<String>>>,
    osp: HashMap<TripleObject, HashMap<String, HashSet<String>>>,
    pub count: usize,
}

impl MemoryGraph {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Default::default()
        }
    }

    pub fn assert(&mut self, t: &Triple) -> bool {
        self.assert_spo(&t.subject, &t.predicate, &t.object)
    }

    pub fn assert_spo(&mut self, s: &str, p: &str, o: &TripleObject) -> bool {
        if s.is_empty() || p.is_empty() || o.value.is_empty() {
            return false;
        }
        if self.insert_spo(s, p, o) {
            if self.insert_pos(p, o, s) {
                if self.insert_osp(o, s, p) {
                    self.count += 1;
                    return true;
                }
            }
        }
        false
    }

    pub fn retract(&mut self, t: &Triple) -> bool {
        self.retract_spo(&t.subject, &t.predicate, &t.object)
    }

    pub fn retract_spo(&mut self, s: &str, p: &str, o: &TripleObject) -> bool {
        if self.remove_spo(s, p, o) {
            if self.remove_pos(p, o, s) {
                if self.remove_osp(o, s, p) {
                    self.count = self.count.saturating_sub(1);
                    return true;
                }
            }
        }
        false
    }

    fn insert_spo(&mut self, s: &str, p: &str, o: &TripleObject) -> bool {
        self.spo
            .entry(s.to_string())
            .or_default()
            .entry(p.to_string())
            .or_default()
            .insert(o.clone())
    }

    fn insert_pos(&mut self, p: &str, o: &TripleObject, s: &str) -> bool {
        self.pos
            .entry(p.to_string())
            .or_default()
            .entry(o.clone())
            .or_default()
            .insert(s.to_string())
    }

    fn insert_osp(&mut self, o: &TripleObject, s: &str, p: &str) -> bool {
        self.osp
            .entry(o.clone())
            .or_default()
            .entry(s.to_string())
            .or_default()
            .insert(p.to_string())
    }

    fn remove_spo(&mut self, s: &str, p: &str, o: &TripleObject) -> bool {
        if let Some(po) = self.spo.get_mut(s) {
            if let Some(os) = po.get_mut(p) {
                let removed = os.remove(o);
                if os.is_empty() {
                    po.remove(p);
                }
                if po.is_empty() {
                    self.spo.remove(s);
                }
                return removed;
            }
        }
        false
    }

    fn remove_pos(&mut self, p: &str, o: &TripleObject, s: &str) -> bool {
        if let Some(os) = self.pos.get_mut(p) {
            if let Some(ss) = os.get_mut(o) {
                let removed = ss.remove(s);
                if ss.is_empty() {
                    os.remove(o);
                }
                if os.is_empty() {
                    self.pos.remove(p);
                }
                return removed;
            }
        }
        false
    }

    fn remove_osp(&mut self, o: &TripleObject, s: &str, p: &str) -> bool {
        if let Some(sp) = self.osp.get_mut(o) {
            if let Some(ps) = sp.get_mut(s) {
                let removed = ps.remove(p);
                if ps.is_empty() {
                    sp.remove(s);
                }
                if sp.is_empty() {
                    self.osp.remove(o);
                }
                return removed;
            }
        }
        false
    }

    // === Query methods (the 6 patterns) ===

    pub fn s(&self, s: &str) -> Vec<Triple> {
        let mut out = vec![];
        if let Some(po) = self.spo.get(s) {
            for (p, os) in po {
                for o in os {
                    out.push(Triple::new(s, p, o.clone()));
                }
            }
        }
        out
    }

    pub fn p(&self, p: &str) -> Vec<Triple> {
        let mut out = vec![];
        if let Some(os) = self.pos.get(p) {
            for (o, ss) in os {
                for s in ss {
                    out.push(Triple::new(s, p, o.clone()));
                }
            }
        }
        out
    }

    pub fn o(&self, o: &TripleObject) -> Vec<Triple> {
        let mut out = vec![];
        if let Some(sp) = self.osp.get(o) {
            for (s, ps) in sp {
                for p in ps {
                    out.push(Triple::new(s, p, o.clone()));
                }
            }
        }
        out
    }

    pub fn sp(&self, s: &str, p: &str) -> Vec<Triple> {
        let mut out = vec![];
        if let Some(po) = self.spo.get(s) {
            if let Some(os) = po.get(p) {
                for o in os {
                    out.push(Triple::new(s, p, o.clone()));
                }
            }
        }
        out
    }

    pub fn po(&self, p: &str, o: &TripleObject) -> Vec<Triple> {
        let mut out = vec![];
        if let Some(os) = self.pos.get(p) {
            if let Some(ss) = os.get(o) {
                for s in ss {
                    out.push(Triple::new(s, p, o.clone()));
                }
            }
        }
        out
    }

    pub fn os(&self, o: &TripleObject, s: &str) -> Vec<Triple> {
        let mut out = vec![];
        if let Some(sp) = self.osp.get(o) {
            if let Some(ps) = sp.get(s) {
                for p in ps {
                    out.push(Triple::new(s, p, o.clone()));
                }
            }
        }
        out
    }

    pub fn exists(&self, s: &str, p: &str, o: &TripleObject) -> bool {
        self.spo
            .get(s)
            .and_then(|po| po.get(p))
            .map(|os| os.contains(o))
            .unwrap_or(false)
    }

    /// SPI: get the object at specific array index for (s,p)
    pub fn spi(&self, s: &str, p: &str, index: i32) -> Option<Triple> {
        if let Some(po) = self.spo.get(s) {
            if let Some(os) = po.get(p) {
                for o in os {
                    if o.index == index {
                        return Some(Triple::new(s, p, o.clone()));
                    }
                }
            }
        }
        None
    }

    // Continuation helpers (same API as SledGraph for test compatibility)
    pub fn s_after(&self, s: &str, cont: Option<&Triple>) -> Vec<Triple> {
        let mut res = self.s(s);
        if let Some(c) = cont {
            res.retain(|t| {
                // Simple lexicographic continuation for memory graph (good enough for tests)
                t.subject > c.subject ||
                (t.subject == c.subject && t.predicate > c.predicate) ||
                (t.subject == c.subject && t.predicate == c.predicate && t.object.value > c.object.value)
            });
        }
        res
    }

    pub fn sp_after(&self, s: &str, p: &str, cont: Option<&Triple>) -> Vec<Triple> {
        let mut res = self.sp(s, p);
        if let Some(c) = cont {
            res.retain(|t| t.object.value > c.object.value || t.object.index > c.object.index);
        }
        res
    }

    pub fn get_subject_groupings(&self, s: &str) -> Vec<(String, Vec<TripleObject>)> {
        let mut out = vec![];
        if let Some(po) = self.spo.get(s) {
            for (p, os) in po {
                let mut objs: Vec<_> = os.iter().cloned().collect();
                objs.sort_by_key(|x| x.index);
                out.push((p.clone(), objs));
            }
        }
        out
    }

    pub fn all_triples(&self) -> Vec<Triple> {
        let mut out = vec![];
        for (s, po) in &self.spo {
            for (p, os) in po {
                for o in os {
                    out.push(Triple::new(s, p, o.clone()));
                }
            }
        }
        out
    }
}
