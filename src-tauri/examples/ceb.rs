#[path = "../../benchmarks/ceb/evidence.rs"]
mod evidence;

use evidence::{Claim, Fact, Graph};
use serde::Deserialize;
use serde_json::json;
use std::io::{BufRead, Write};
use std::time::Instant;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    id: String,
    claim: Claim,
    facts: Vec<Fact>,
    withdraw: Vec<String>,
}

fn main() {
    let start = Instant::now();
    let mut output = std::io::BufWriter::new(std::io::stdout().lock());
    let mut n = 0;
    let mut decisions = 0;
    for line in std::io::stdin().lock().lines() {
        let data = line.unwrap();
        assert!(data.len() <= 1_048_576);
        let s: Scenario = serde_json::from_str(&data).unwrap();
        assert!(s.withdraw.len() <= 32);
        let mut graph = Graph::build(&s.claim, s.facts).unwrap();
        let mut all = vec![graph.evaluate().unwrap()];
        for key in s.withdraw {
            graph.revoke(&key);
            all.push(graph.evaluate().unwrap());
        }
        n += 1;
        decisions += all.len();
        writeln!(output, "{}", json!({"id":s.id,"decisions":all})).unwrap();
    }
    output.flush().unwrap();
    eprintln!(
        "cases={n} decisions={decisions} elapsed_us={}",
        start.elapsed().as_micros()
    );
}
