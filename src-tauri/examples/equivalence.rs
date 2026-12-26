//! Removable research tool. The JSON Boolean expressions themselves are the source.
//! No evaluator for host language text, filesystem operations or external solvers.
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read},
    time::{Duration, Instant},
};
const MAX_INPUT: usize = 65536;
const MAX_VARS: usize = 12;
const MAX_NODES: usize = 512;
const MAX_STEPS: usize = 1_000_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    before: Value,
    after: Value,
    #[serde(default = "default_steps")]
    steps: usize,
}

fn default_steps() -> usize {
    MAX_STEPS
}

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Lit(bool),
    Var(String),
    Not(Box<Self>),
    And(Box<Self>, Box<Self>),
    Or(Box<Self>, Box<Self>),
}

type Result<T> = std::result::Result<T, &'static str>;

fn parse(v: &Value, depth: usize, nodes: &mut usize, names: &mut BTreeSet<String>) -> Result<Expr> {
    *nodes += 1;
    if depth > 32 || *nodes > MAX_NODES {
        return Err("budget_exceeded");
    }
    if let Some(b) = v.as_bool() {
        return Ok(Expr::Lit(b));
    }
    let args = v.as_array().ok_or("unsupported_semantics")?;
    match args.as_slice() {
        [op, Value::String(name)] if op == "var" => {
            if name.is_empty()
                || name.len() > 48
                || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            {
                return Err("unsupported_semantics");
            }
            names.insert(name.clone());
            if names.len() > MAX_VARS {
                return Err("budget_exceeded");
            }
            Ok(Expr::Var(name.clone()))
        }
        [op, arg] if op == "not" => Ok(Expr::Not(Box::new(parse(arg, depth + 1, nodes, names)?))),
        [op, left, right] if op == "and" || op == "or" => {
            let a = Box::new(parse(left, depth + 1, nodes, names)?);
            let b = Box::new(parse(right, depth + 1, nodes, names)?);
            Ok(if op == "and" {
                Expr::And(a, b)
            } else {
                Expr::Or(a, b)
            })
        }
        _ => Err("unsupported_semantics"),
    }
}

struct Meter {
    start: Instant,
    remaining: usize,
    checked: usize,
}

impl Meter {
    fn eval(&mut self, e: &Expr, env: &BTreeMap<&str, bool>) -> Result<bool> {
        if self.start.elapsed() >= Duration::from_millis(250) {
            return Err("timeout");
        }
        self.remaining = self.remaining.checked_sub(1).ok_or("budget_exceeded")?;
        Ok(match e {
            Expr::Lit(b) => *b,
            Expr::Var(k) => env[k.as_str()],
            Expr::Not(arg) => !self.eval(arg, env)?,
            Expr::And(a, b) => self.eval(a, env)? && self.eval(b, env)?,
            Expr::Or(a, b) => self.eval(a, env)? || self.eval(b, env)?,
        })
    }

    fn compare(&mut self, r: &Request) -> Result<Value> {
        if r.before.is_null() || r.after.is_null() {
            return Err("insufficient_evidence");
        }
        let mut names = BTreeSet::new();
        let mut nodes = 0;
        let before = parse(&r.before, 0, &mut nodes, &mut names)?;
        let after = parse(&r.after, 0, &mut nodes, &mut names)?;
        for mask in 0..(1usize << names.len()) {
            let env = names
                .iter()
                .enumerate()
                .map(|(i, n)| (n.as_str(), mask & (1 << i) != 0))
                .collect();
            let a = self.eval(&before, &env)?;
            let b = self.eval(&after, &env)?;
            self.checked += 1;
            if self.start.elapsed() >= Duration::from_millis(250) {
                return Err("timeout");
            }
            if a != b {
                return Ok(
                    json!({"verdict":"not_equivalent","counterexample":env,"before":a,"after":b}),
                );
            }
        }
        Ok(json!({"verdict":"equivalent","variables":names,"proof":"exhaustive"}))
    }
}

fn digest(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn verify(raw: &[u8]) -> Value {
    let request = serde_json::from_slice::<Request>(raw);
    let steps = request.as_ref().map_or(0, |r| r.steps.min(MAX_STEPS));
    let mut meter = Meter {
        start: Instant::now(),
        remaining: steps,
        checked: 0,
    };
    let result = request
        .as_ref()
        .map_err(|_| "invalid_input")
        .and_then(|r| meter.compare(r));
    let sources = request.ok().map(|r| {
        [
            digest(r.before.to_string().as_bytes()),
            digest(r.after.to_string().as_bytes()),
        ]
    });
    json!({
        "analyzer":"compoto-bool-experiment/1","rules":"enumerate-v1",
        "inputBlake3":digest(raw),"sourceBlake3":sources,
        "semantics":"pure total two-valued JSON Boolean AST, independent immutable variables, short-circuit and/or, no arithmetic or effects",
        "limits":{"steps":steps,"deadlineMs":250,"inputBytes":MAX_INPUT,"variables":MAX_VARS,"nodes":MAX_NODES,"depth":32},
        "assignments":meter.checked,"stepsUsed":steps-meter.remaining,
        "result":result.unwrap_or_else(|why|json!({"verdict":"unknown","reason":why}))
    })
}

fn main() -> io::Result<()> {
    let mut bytes = Vec::new();
    io::stdin()
        .take((MAX_INPUT + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_INPUT {
        println!(
            "{}",
            json!({"result":{"verdict":"unknown","reason":"input_too_large"},"limit":MAX_INPUT})
        );
    } else {
        println!("{}", verify(&bytes));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timeout_never_proves_equivalence() {
        let mut m = Meter {
            start: Instant::now() - Duration::from_secs(1),
            remaining: 100,
            checked: 0,
        };
        assert_eq!(
            m.compare(&Request {
                before: json!(true),
                after: json!(true),
                steps: 100
            }),
            Err("timeout")
        );
    }

    #[test]
    fn short_circuit_still_validates_unvisited_subtrees() {
        let r = verify(br#"{"before":["or",true,["call","f"]],"after":true}"#);
        assert_eq!(r["result"]["reason"], "unsupported_semantics");
    }
}
