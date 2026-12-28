//! Pure, two-valued Boolean guards. The JSON expressions are the source.
//! No host-language evaluation, external program, filesystem or network access.
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

pub const MAX_INPUT: usize = 65_536;
const MAX_DEPTH: usize = 32;
const MAX_NODES: usize = 512;
const MAX_VARIABLES: usize = 12;
const MAX_STEPS: usize = 1_000_000;
const MAX_MS: u64 = 250;
const MODEL: &str="Independent immutable two-valued Booleans. Validate every branch. Short-circuit and/or. No arithmetic, implicit conversions, effects, calls or host-language semantics.";
const RULES: &str="bool-v1: lit,var,not,and,or; exhaustive; bit i = sorted variable i; bit j = assignment j, little-endian";

fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Request {
    before: Value,
    after: Value,
    #[serde(default, deserialize_with = "present")]
    forbidden: Option<Value>,
    #[serde(default = "max_steps")]
    steps: usize,
    #[serde(default = "max_ms")]
    deadline_ms: u64,
}
fn max_steps() -> usize {
    MAX_STEPS
}
fn max_ms() -> u64 {
    MAX_MS
}

#[derive(Debug)]
enum Expr<'a> {
    Lit(bool),
    Var(&'a str),
    Not(Box<Expr<'a>>),
    And(Box<Expr<'a>>, Box<Expr<'a>>),
    Or(Box<Expr<'a>>, Box<Expr<'a>>),
}

type Checked<T> = Result<T, &'static str>;
fn validated<'a>(
    term: &'a Value,
    depth: usize,
    count: &mut usize,
    names: &mut BTreeSet<&'a str>,
) -> Checked<Expr<'a>> {
    *count += 1;
    if *count > MAX_NODES || depth > MAX_DEPTH {
        return Err("budget_exceeded");
    }
    if let Some(v) = term.as_bool() {
        return Ok(Expr::Lit(v));
    }
    let items = term.as_array().ok_or("unsupported_semantics")?;
    match items.as_slice() {
        [op, Value::String(id)] if op == "var" => {
            if id.is_empty()
                || id.len() > 48
                || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                return Err("unsupported_semantics");
            }
            names.insert(id);
            if names.len() > MAX_VARIABLES {
                return Err("budget_exceeded");
            }
            Ok(Expr::Var(id))
        }
        [op, arg] if op == "not" => Ok(Expr::Not(Box::new(validated(
            arg,
            depth + 1,
            count,
            names,
        )?))),
        [op, x, y] if op == "and" || op == "or" => {
            let left = Box::new(validated(x, depth + 1, count, names)?);
            let right = Box::new(validated(y, depth + 1, count, names)?);
            Ok(if op == "and" {
                Expr::And(left, right)
            } else {
                Expr::Or(left, right)
            })
        }
        _ => Err("unsupported_semantics"),
    }
}

struct Meter {
    start: Instant,
    limit: Duration,
    remaining: usize,
    checked: usize,
}

impl Meter {
    fn check_clock(&self) -> Checked<()> {
        if self.start.elapsed() >= self.limit {
            Err("timeout")
        } else {
            Ok(())
        }
    }
    fn eval(&mut self, expr: &Expr<'_>, keys: &[&str], mask: usize) -> Checked<bool> {
        self.check_clock()?;
        self.remaining = self.remaining.checked_sub(1).ok_or("budget_exceeded")?;
        Ok(match expr {
            Expr::Lit(b) => *b,
            Expr::Var(k) => {
                mask & (1 << keys.binary_search(k).map_err(|_| "insufficient_evidence")?) != 0
            }
            Expr::Not(x) => !self.eval(x, keys, mask)?,
            Expr::And(x, y) => self.eval(x, keys, mask)? && self.eval(y, keys, mask)?,
            Expr::Or(x, y) => self.eval(x, keys, mask)? || self.eval(y, keys, mask)?,
        })
    }
    fn compare(&mut self, req: &Request) -> Checked<Value> {
        self.check_clock()?;
        let mut names = BTreeSet::new();
        let mut nodes = 0;
        let mut exprs = Vec::new();
        for term in [&req.before, &req.after].into_iter().chain(&req.forbidden) {
            if term.is_null() {
                return Err("insufficient_evidence");
            }
            exprs.push(validated(term, 0, &mut nodes, &mut names)?);
        }
        let keys: Vec<_> = names.into_iter().collect();
        let assignments = 1usize << keys.len();
        let mut tables = vec![vec![0u8; assignments.div_ceil(8)]; exprs.len()];
        let mut first = None;
        let mut differences = 0;
        let mut changed_elsewhere = 0;
        let mut denied_grants = [0, 0];
        let mut witnesses = [None, None];
        let witness = |index: usize| -> Value {
            let values: serde_json::Map<String, Value> = keys
                .iter()
                .enumerate()
                .map(|(i, key)| (key.to_string(), Value::Bool(index & (1 << i) != 0)))
                .collect();
            Value::Object(values)
        };
        for mask in 0..assignments {
            let mut v = [false; 3];
            for (idx, expr) in exprs.iter().enumerate() {
                v[idx] = self.eval(expr, &keys, mask)?;
                if v[idx] {
                    tables[idx][mask / 8] |= 1 << (mask % 8);
                }
            }
            self.checked += 1;
            if v[0] != v[1] {
                differences += 1;
                if first.is_none() {
                    first = Some(
                        json!({"assignment":mask,"environment":witness(mask),"before":v[0],"after":v[1]}),
                    );
                }
                if !v[2] {
                    changed_elsewhere += 1;
                }
            }
            if v[2] {
                for side in 0..2 {
                    if v[side] {
                        denied_grants[side] += 1;
                        witnesses[side].get_or_insert_with(|| witness(mask));
                    }
                }
            }
        }
        let mut report = json!({
            "status":if differences==0{"equivalent"}else{"not_equivalent"},
            "variables":keys,"nodes":nodes,"differences":differences,
            "truth":tables.iter().map(|row|hex(row)).collect::<Vec<_>>(),
            "counterexample":first,
            "sameSyntax":req.before==req.after,
        });
        if req.forbidden.is_some() {
            report["forbiddenGrants"] = json!(denied_grants);
            report["forbiddenWitnesses"] = json!(witnesses);
            report["otherChanges"] = json!(changed_elsewhere);
        }
        self.check_clock()?;
        Ok(report)
    }
}

fn hex(data: &[u8]) -> String {
    const DIGITS: &[u8] = b"0123456789abcdef";
    let mut out = String::with_capacity(data.len() * 2);
    for &v in data {
        out.push(char::from(DIGITS[(v >> 4) as usize]));
        out.push(char::from(DIGITS[(v & 15) as usize]));
    }
    out
}

fn digest(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn unknown(reason: &str) -> Value {
    json!({"status":"unknown","reason":reason})
}

pub fn analyze(raw: &[u8]) -> Value {
    let start = Instant::now();
    let parsed = if raw.len() > MAX_INPUT {
        Err("input_too_large")
    } else {
        serde_json::from_slice::<Request>(raw).map_err(|_| "invalid_input")
    };
    let (steps, ms) = parsed.as_ref().map_or((0, 0), |req| {
        (req.steps.min(MAX_STEPS), req.deadline_ms.min(MAX_MS))
    });
    let mut meter = Meter {
        start,
        limit: Duration::from_millis(ms),
        remaining: steps,
        checked: 0,
    };
    let sources = parsed.as_ref().ok().map(|req| {
        [&req.before, &req.after]
            .into_iter()
            .chain(&req.forbidden)
            .map(|t| digest(t.to_string().as_bytes()))
            .collect::<Vec<_>>()
    });
    let result = match &parsed {
        Ok(req) => meter.compare(req).unwrap_or_else(unknown),
        Err(why) => unknown(why),
    };
    let mut record = json!({
        "analyzer":"compoto-boolean/1","rules":RULES,"model":MODEL,
        "inputBlake3":(raw.len()<=MAX_INPUT).then(||digest(raw)),
        "sourceBlake3":sources,"rulesBlake3":digest(RULES.as_bytes()),
        "budget":{"variables":MAX_VARIABLES,"nodes":MAX_NODES,"inputBytes":MAX_INPUT,"depth":MAX_DEPTH,"steps":steps,"deadlineMs":ms},
        "assignments":meter.checked,"stepsUsed":steps-meter.remaining,"result":result,
    });
    if record["result"]["status"] != "unknown" && meter.check_clock().is_err() {
        record["result"] = unknown("timeout");
    }
    record
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(raw: &Value) -> Value {
        analyze(&serde_json::to_vec(raw).unwrap())
    }

    #[test]
    fn unknown_never_includes_a_partial_proof() {
        for (raw, reason) in [
            (
                json!({"before":false,"after":true,"deadlineMs":0}),
                "timeout",
            ),
            (
                json!({"before":["var","x"],"after":true,"steps":2}),
                "budget_exceeded",
            ),
            (
                json!({"before":true,"after":true,"forbidden":null}),
                "insufficient_evidence",
            ),
            (
                json!({"before":["or",true,["effect"]],"after":true}),
                "unsupported_semantics",
            ),
            (
                json!({"before":false,"after":false,"unknown":true}),
                "invalid_input",
            ),
        ] {
            let entry = check(&raw);
            assert_eq!(entry["result"], unknown(reason));
            assert!(entry["inputBlake3"].is_string());
        }
        for raw in [
            br#"{"before":true,"before":false,"after":true}"#.as_slice(),
            b"[]",
            b"",
            b"\xff",
        ] {
            assert_eq!(analyze(raw)["result"], unknown("invalid_input"));
        }
        let long = vec![b' '; MAX_INPUT + 1];
        assert_eq!(analyze(&long)["result"], unknown("input_too_large"));
        let m = Meter {
            start: Instant::now() - Duration::from_secs(1),
            limit: Duration::from_millis(250),
            remaining: 10,
            checked: 0,
        };
        assert_eq!(m.check_clock(), Err("timeout"));
    }

    #[test]
    fn a_model_change_leaves_collateral_effects_visible() {
        let r = check(
            &json!({"before":true,"after":false,"forbidden":["var","revoked"],"steps":5000000,"deadlineMs":1001}),
        );
        assert_eq!(r["budget"]["steps"], MAX_STEPS);
        assert_eq!(r["budget"]["deadlineMs"], MAX_MS);
        assert_eq!(r["result"]["truth"], json!(["03", "00", "02"]));
        assert_eq!(r["result"]["forbiddenGrants"], json!([1, 0]));
        assert_eq!(r["result"]["otherChanges"], 1);
        assert_eq!(
            r["result"]["counterexample"]["environment"],
            json!({"revoked":false})
        );
        assert_eq!(
            r["result"]["forbiddenWitnesses"][0],
            json!({"revoked":true})
        );
        let valid = check(&json!({"before":["and",false,["var","x"]],"after":false,"steps":6}));
        assert_eq!(valid["result"]["status"], "equivalent");
        assert_eq!(valid["stepsUsed"], 6);
    }
}
