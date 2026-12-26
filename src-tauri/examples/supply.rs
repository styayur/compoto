//! Explicit JSON-only experiment. Bounded standard input, no file or network access.
#[path = "../../benchmarks/ceb/supply.rs"]
mod supply;

use std::io::{self, Read};

fn main() -> io::Result<()> {
    let mut data = Vec::new();
    io::stdin().take(16_385).read_to_end(&mut data)?;
    let parsed = if data.len() > 16_384 {
        Err("document_budget")
    } else {
        serde_json::from_slice(&data)
            .map_err(|_| "invalid_document")
            .and_then(supply::inspect)
    };
    let value = parsed.unwrap_or_else(|error| serde_json::json!({"error":error,"canClose":false}));
    println!("{value}");
    Ok(())
}
