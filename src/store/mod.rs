use crate::constants::GRAPH_DATA;
use crate::error::{HexaError, Result};
use crate::graph::{SledGraph, Triple, TripleObject};
use crate::parser::TripleConverter;
use serde_json::Value as JsonValue;
use sled::Db;
use std::path::Path;

/// High-level HexaDb store for one named collection (like "app01").
/// Backed by one sled DB directory containing the hexastore indices.
pub struct Store {
    pub id: String,
    #[allow(dead_code)]
    db: Db,
    data: SledGraph,
}

impl Store {
    /// Open or create a store. The data is stored under `base_dir / store_id`.
    pub fn open(base_dir: impl AsRef<Path>, store_id: &str) -> Result<Self> {
        let dir = base_dir.as_ref().join(store_id);
        std::fs::create_dir_all(&dir)?;
        let db = sled::open(&dir)?;
        let data = SledGraph::open(&db, GRAPH_DATA)?;
        Ok(Self {
            id: store_id.to_string(),
            db,
            data,
        })
    }

    /// Insert one or more top-level JSON objects (must have "id").
    /// This is the main "write" path. Nested objects get synthetic ids.
    pub fn insert(&self, input: &JsonValue) -> Result<()> {
        let triples = TripleConverter::from_json(input).map_err(HexaError::Store)?;
        let ts: Vec<Triple> = triples;
        self.data.assert_many(&ts)?;
        Ok(())
    }

    /// Get a single object by id, fully reconstructed as JSON (no expansion by default).
    pub fn get(&self, id: &str) -> Result<Option<JsonValue>> {
        let has_any = !self.data.s(id).is_empty();
        if !has_any {
            return Ok(None);
        }
        let mut seen = std::collections::HashSet::new();
        let json = TripleConverter::to_json(id, &self.data, &mut seen);
        Ok(Some(json))
    }

    /// Get with expansion level (like ?level=N in original).
    /// level=0 : just the object
    /// level=1 : direct children inlined etc.
    pub fn get_with_level(&self, id: &str, _level: usize) -> Result<Option<JsonValue>> {
        // TODO: proper level/expand limited expansion (mirrors original ?level= + ?expand=)
        self.get(id)
    }

    /// Low-level triple assert (for advanced use or replication).
    pub fn assert_triple(&self, t: Triple) -> Result<bool> {
        Ok(self.data.assert(&t)?)
    }

    /// Patch using JSON-merge-patch style (the /json patch endpoint).
    /// For each top level in patch, we retract the (s,p,index) that exist, then assert non-nulls.
    pub fn patch_json(&self, input: &JsonValue) -> Result<()> {
        let patches = if input.is_array() {
            input.as_array().unwrap().clone()
        } else {
            vec![input.clone()]
        };

        for patch in patches {
            let patch_triples = TripleConverter::from_json(&patch).map_err(HexaError::Store)?;
            let mut retract = vec![];
            for t in &patch_triples {
                if let Some(existing) = self.data.spi(&t.subject, &t.predicate, t.object.index) {
                    retract.push(existing);
                }
            }
            let assert: Vec<_> = patch_triples
                .into_iter()
                .filter(|t| !t.object.is_null())
                .collect();

            self.data.batch_retract_assert(&retract, &assert)?;
        }
        Ok(())
    }

    /// Triple level patch (add/remove sections).
    pub fn patch_triples(&self, remove: &[Triple], add: &[Triple]) -> Result<()> {
        self.data.batch_retract_assert(remove, add)?;
        Ok(())
    }

    /// Simple query by exact top-level property (helper, full query executor separate).
    pub fn find_by_property(&self, prop: &str, value: &JsonValue) -> Result<Vec<JsonValue>> {
        let o = TripleObject::from_json_value(value, None);
        let triples = self.data.po(prop, &o);
        let mut results = vec![];
        let mut seen = std::collections::HashSet::new();
        for t in triples {
            if !seen.contains(&t.subject) {
                seen.insert(t.subject.clone());
                if let Some(j) = self.get(&t.subject)? {
                    results.push(j);
                }
            }
        }
        Ok(results)
    }

    pub fn all_ids(&self) -> Vec<String> {
        // naive: scan all S and collect unique subjects (expensive on huge)
        let mut ids = std::collections::HashSet::new();
        for t in self.data.all_triples() {
            ids.insert(t.subject);
        }
        ids.into_iter().collect()
    }

    /// Expose the internal data graph for advanced / CLI use (read-only queries)
    pub fn data_graph(&self) -> &SledGraph {
        &self.data
    }
}
