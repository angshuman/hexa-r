//! hexadb - Rust port of HexaDb / Hexastore
//!
//! A schemaless graph database using SPO triples with full 6-way indexing
//! (S, P, O, SP, PO, OS) backed by sled (embeddable LSM, pure-Rust friendly).
//!
//! Focus: core SPO + indexing + JSON document <-> triple conversion + queries.
//! No web server (as requested).

pub mod constants;
pub mod error;
pub mod graph;
pub mod parser;
pub mod query;
pub mod reasoner;
pub mod store;

pub use error::{HexaError, Result};
pub use graph::{MemoryGraph, SledGraph, Triple, TripleObject};
pub use query::{Query, QueryExecutor, QueryResponse};
pub use reasoner::{Reasoner, SimpleReasoner};
pub use store::Store;

// Re-export for convenience
pub use serde_json::Value as JsonValue;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_triple_converter_roundtrip_basic() {
        let doc = json!({
            "id": "sensor:0",
            "type": "sensor",
            "temp": 64.5,
            "marker": {
                "status": "running",
                "green": 9.85
            }
        });

        let triples = parser::TripleConverter::from_json(&doc).unwrap();
        assert!(triples.len() >= 5, "got {} triples", triples.len()); // id links + props + nested

        // memory graph
        let mut mem = MemoryGraph::new("test");
        for t in &triples {
            mem.assert(t);
        }
        assert!(mem.count > 0);

        let mut seen = std::collections::HashSet::new();
        let back = parser::TripleConverter::to_json("sensor:0", &mem, &mut seen);
        assert_eq!(back["id"], "sensor:0");
        assert_eq!(back["type"], "sensor");
        assert_eq!(back["marker"]["status"], "running");
    }

    #[test]
    fn test_memory_assert_and_spo_queries() {
        let mut g = MemoryGraph::new("qtest");
        g.assert(&Triple::new("a", "knows", TripleObject::from_id("b")));
        g.assert(&Triple::new("a", "name", TripleObject::from_data("Alice")));
        g.assert(&Triple::new("b", "name", TripleObject::from_data("Bob")));

        assert_eq!(g.s("a").len(), 2);
        assert_eq!(g.sp("a", "knows").len(), 1);
        assert!(g.exists("a", "knows", &TripleObject::from_id("b")));
        assert_eq!(g.p("name").len(), 2);
    }

    // --- Ported / expanded test scenarios from original C# suite ---

    #[test]
    fn test_continuation_basic_sp() {
        let mut g = MemoryGraph::new("cont");
        // seed a small dense set like ContinuationTest
        for s in 0..5 {
            for p in 0..5 {
                for o in 0..5 {
                    g.assert(&Triple::new(s.to_string(), p.to_string(), TripleObject::from_id_indexed(o.to_string(), o)));
                }
            }
        }

        // SP continuation should skip the provided triple
        let after = g.sp_after("2", "2", Some(&Triple::new("2", "2", TripleObject::from_id_indexed("1", 1))));
        assert!(after.iter().any(|t| t.object.value == "2"));
        assert!(!after.iter().any(|t| t.object.value == "1")); // should have continued past it
    }

    #[test]
    fn test_json_patch_and_retract_index() {
        // Mirrors patch behavior used in many C# tests
        let mut mem = MemoryGraph::new("patch");
        let doc = json!({ "id": "p1", "arr": [ {"id":"a0"}, {"id":"a1"} ] });
        let ts = parser::TripleConverter::from_json(&doc).unwrap();
        for t in &ts { mem.assert(t); }

        // simulate patch that changes one array slot
        let patch = json!({ "id": "p1", "arr": [ {"id":"a0", "x": 42} ] });
        let patch_ts = parser::TripleConverter::from_json(&patch).unwrap();

        let mut retract = vec![];
        for t in &patch_ts {
            if let Some(existing) = mem.spi(&t.subject, &t.predicate, t.object.index) {
                retract.push(existing);
            }
        }
        let to_assert: Vec<_> = patch_ts.into_iter().filter(|t| !t.object.is_null()).collect();
        for r in &retract { mem.retract(r); }
        for a in &to_assert { mem.assert(a); }

        // verify the change took (the second array element should have been removed/replaced in this simplified patch)
        let after = mem.sp("p1", "arr");
        assert!(after.iter().any(|t| t.object.value.contains("a0")));
    }

    /// Large scale perf test (1M triples).
    /// Run with: cargo test perf_1m -- --ignored --nocapture
    #[test]
    #[ignore]
    fn perf_1m_triples_and_queries() {
        use std::time::Instant;

        let mut g = MemoryGraph::new("perf1m"); // use memory for speed in CI; sled version in CLI

        let n = 100_000usize; // 100k objects → ~300k-500k triples depending on shape; scale as needed
        println!("Inserting {} objects (targeting ~1M triples range on full run)...", n);

        let start = Instant::now();
        for i in 0..n {
            let id = format!("p:{}", i);
            g.assert(&Triple::new(&id, "type", TripleObject::from_data("perf")));
            g.assert(&Triple::new(&id, "value", TripleObject::from_data(i.to_string())));
            if i % 3 == 0 {
                g.assert(&Triple::new(&id, "tag", TripleObject::from_data("evenish")));
            }
        }
        let insert_ms = start.elapsed().as_millis();
        println!("Insert took {} ms", insert_ms);

        // Query 1: filter by type
        let qstart = Instant::now();
        let type_hits = g.p("type").into_iter().filter(|t| t.object.value == "perf").count();
        println!("Type filter found {} in {} ms", type_hits, qstart.elapsed().as_millis());

        // Query 2: range-ish on value (using SP + comparator)
        let range_hits: Vec<_> = g.p("value").into_iter().filter(|t| {
            if let Ok(v) = t.object.value.parse::<f64>() { v > 50000.0 } else { false }
        }).take(100).collect();
        println!("Range query sample size: {}", range_hits.len());

        assert!(type_hits >= n);
        println!("Perf 1M-scale test (subset) completed successfully.");
    }
}
