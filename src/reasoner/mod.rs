//! Reasoner ported from C# Hexastore.Resoner
//! Performs simple forward-chaining inference using meta rules:
//! inverseOf, domain, range, subClassOf, subPropertyOf.
//! Results go into the "infer" graph.

use crate::constants::{DOMAIN, INVERSE_OF, RANGE, SUB_CLASS_OF, SUB_PROPERTY_OF, TYPE};
use crate::graph::{SledGraph, Triple, TripleObject};

pub trait Reasoner {
    fn spin(&self, data: &SledGraph, infer: &SledGraph, meta: &SledGraph);
}

pub struct SimpleReasoner;

impl SimpleReasoner {
    pub fn new() -> Self {
        Self
    }

    fn inverse_of(&self, data: &SledGraph, infer: &SledGraph, meta: &SledGraph) -> bool {
        let mut any = false;
        let rules = meta.p(INVERSE_OF);
        for rule in rules {
            // rule.Subject is the property, rule.Object is the inverse property
            let triples = data.p(&rule.subject);
            for t in triples {
                // Assert inverse: t.Object --inverseProp--> t.Subject into infer
                let inv_triple = Triple::new(
                    t.object.as_str(),
                    rule.object.as_str(),
                    TripleObject::from_id(&t.subject),
                );
                if infer.assert(&inv_triple).unwrap_or(false) {
                    any = true;
                }
            }
        }
        any
    }

    fn domain(&self, data: &SledGraph, infer: &SledGraph, meta: &SledGraph) -> bool {
        let mut any = false;
        let rules = meta.p(DOMAIN);
        for rule in rules {
            // rule: prop domain Class  =>  for every (s prop o) assert (s type Class)
            let triples = data.p(&rule.subject);
            for t in triples {
                let type_triple = Triple::new(
                    &t.subject,
                    TYPE,
                    TripleObject::from_data(rule.object.as_str()),
                );
                if infer.assert(&type_triple).unwrap_or(false) {
                    any = true;
                }
            }
        }
        any
    }

    fn range(&self, data: &SledGraph, infer: &SledGraph, meta: &SledGraph) -> bool {
        let mut any = false;
        let rules = meta.p(RANGE);
        for rule in rules {
            let triples = data.p(&rule.subject);
            for t in triples {
                let type_triple = Triple::new(
                    t.object.as_str(),
                    TYPE,
                    TripleObject::from_data(rule.object.as_str()),
                );
                if infer.assert(&type_triple).unwrap_or(false) {
                    any = true;
                }
            }
        }
        any
    }

    fn sub_class_of(&self, data: &SledGraph, infer: &SledGraph, meta: &SledGraph) -> bool {
        let mut any = false;
        let rules = meta.p(SUB_CLASS_OF);
        for rule in rules {
            // rule: Sub subClassOf Super => for every (x type Sub) assert (x type Super)
            let typed = data.po(TYPE, &TripleObject::from_data(&rule.subject));
            for t in typed {
                let super_type = Triple::new(
                    &t.subject,
                    TYPE,
                    TripleObject::from_data(rule.object.as_str()),
                );
                if infer.assert(&super_type).unwrap_or(false) {
                    any = true;
                }
            }
        }
        any
    }

    fn sub_property_of(&self, data: &SledGraph, infer: &SledGraph, meta: &SledGraph) -> bool {
        let mut any = false;
        let rules = meta.p(SUB_PROPERTY_OF);
        for rule in rules {
            // rule: subProp subPropertyOf superProp => for every (s subProp o) assert (s superProp o)
            let triples = data.p(&rule.subject);
            for t in triples {
                let super_prop_triple = Triple::new(
                    &t.subject,
                    rule.object.as_str(),
                    t.object.clone(),
                );
                if infer.assert(&super_prop_triple).unwrap_or(false) {
                    any = true;
                }
            }
        }
        any
    }
}

impl Reasoner for SimpleReasoner {
    fn spin(&self, data: &SledGraph, infer: &SledGraph, meta: &SledGraph) {
        loop {
            let mut any = false;
            any |= self.inverse_of(data, infer, meta);
            any |= self.domain(data, infer, meta);
            any |= self.range(data, infer, meta);
            any |= self.sub_class_of(data, infer, meta);
            any |= self.sub_property_of(data, infer, meta);
            if !any {
                break;
            }
        }
    }
}

impl Default for SimpleReasoner {
    fn default() -> Self {
        Self::new()
    }
}

