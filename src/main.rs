//! hexadb CLI binary
//! Provides command-line access to the core library (insert, get, query, patch, perf, etc.)

use clap::{Parser, Subcommand};
use hexadb::{query::QueryUnit, JsonValue, Query, Store};
use serde_json::{from_str, json};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "hexadb", version, about = "HexaDb Rust - SPO graph store CLI")]
struct Cli {
    /// Base data directory for stores (default: ./data)
    #[arg(short, long, default_value = "./data")]
    data: PathBuf,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Insert JSON document(s) (array or single object with "id")
    Insert {
        store: String,
        /// JSON string or @file.json
        json: String,
    },
    /// Get object by id (reconstructed JSON)
    Get {
        store: String,
        id: String,
    },
    /// Simple property filter query (eq only for CLI simplicity)
    Query {
        store: String,
        prop: String,
        op: String,
        value: String,
        #[arg(long, default_value_t = 25)]
        limit: usize,
    },
    /// Patch using JSON merge-patch style
    Patch {
        store: String,
        json: String,
    },
    /// Run a small built-in perf test (insert N objects, query)
    Perf {
        store: String,
        #[arg(long, default_value_t = 100_000)]
        count: usize,
    },
    /// List known top-level ids (naive full scan)
    List {
        store: String,
    },
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Insert { store, json } => {
            let j = load_json(&json)?;
            let s = Store::open(&cli.data, &store)?;
            s.insert(&j)?;
            println!("Inserted into store '{}'", store);
        }
        Commands::Get { store, id } => {
            let s = Store::open(&cli.data, &store)?;
            if let Some(obj) = s.get(&id)? {
                println!("{}", serde_json::to_string_pretty(&obj)?);
            } else {
                eprintln!("Not found: {}", id);
            }
        }
        Commands::Query { store, prop, op, value, limit } => {
            let s = Store::open(&cli.data, &store)?;
            let graph = s.data_graph();
            // For CLI we use the low-level graph + simple reconstruction
            let q = Query {
                filter: Some([(prop.clone(), QueryUnit { op: op.clone(), value: json!(value) })].into_iter().collect()),
                page_size: Some(limit),
                ..Default::default()
            };
            // We need access to the internal graph; for demo we do a simple PO
            // (full QueryExecutor needs a small refactor to take Store)
            let o = hexadb::TripleObject::from_data(&value);
            let triples = graph.po(&prop, &o);
            let mut seen = std::collections::HashSet::new();
            let mut out = vec![];
            for t in triples.into_iter().take(limit) {
                if seen.insert(t.subject.clone()) {
                    if let Some(obj) = s.get(&t.subject)? {
                        out.push(obj);
                    }
                }
            }
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        Commands::Patch { store, json } => {
            let j = load_json(&json)?;
            let s = Store::open(&cli.data, &store)?;
            s.patch_json(&j)?;
            println!("Patched store '{}'", store);
        }
        Commands::Perf { store, count } => {
            run_perf(&cli.data, &store, count)?;
        }
        Commands::List { store } => {
            let s = Store::open(&cli.data, &store)?;
            for id in s.all_ids() {
                println!("{}", id);
            }
        }
    }

    Ok(())
}

fn load_json(arg: &str) -> Result<JsonValue, Box<dyn std::error::Error>> {
    if arg.starts_with('@') {
        let path = &arg[1..];
        let content = std::fs::read_to_string(path)?;
        Ok(from_str(&content)?)
    } else {
        Ok(from_str(arg)?)
    }
}

fn run_perf(data_dir: &std::path::Path, store_id: &str, n: usize) -> Result<(), Box<dyn std::error::Error>> {
    use std::time::Instant;

    let s = Store::open(data_dir, store_id)?;

    println!("Perf: inserting {} simple telemetry objects...", n);
    let start = Instant::now();

    for i in 0..n {
        let doc = json!({
            "id": format!("perf:{}", i),
            "ts": i as f64,
            "value": (i % 100) as f64 * 0.1,
            "sensor": format!("s{}", i % 20)
        });
        s.insert(&doc)?;
    }
    let insert_dur = start.elapsed();
    println!("Inserted {} docs in {:.2?} ({:.0} docs/s)", n, insert_dur, n as f64 / insert_dur.as_secs_f64());

    // Query perf
    println!("Running filter queries...");
    let qstart = Instant::now();
    let _ = s.find_by_property("sensor", &json!("s0"))?;
    let qdur = qstart.elapsed();
    println!("Simple property query took {:.2?}", qdur);

    println!("Perf run complete.");
    Ok(())
}
