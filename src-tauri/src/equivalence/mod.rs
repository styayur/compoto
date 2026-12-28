//! Bounded interpretation of caller-supplied, pure Boolean projections only.
mod boolean;

use crate::{continuity, evidence, identity};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, &'static str>;
const BAD: &str = "invalid_arguments";

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Context {
    finding_id: String,
    scan_run_id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    values: BTreeMap<String, bool>,
    expected: bool,
}

// Keep each existing API's scope checks. Reject results spanning a database change.
fn history(db: &Connection, project: &str, context: Context) -> Result<Value> {
    let version = || {
        db.query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0))
            .map_err(|_| "query_failed")
    };
    let start = version()?;
    let Context {
        finding_id,
        scan_run_id,
    } = context;
    if finding_id.is_empty()
        || scan_run_id.is_empty()
        || finding_id.len() > 128
        || scan_run_id.len() > 128
    {
        return Err(BAD);
    }
    let base=db.query_row("SELECT scan_run_id FROM findings WHERE project_id=?1 AND id=?2 AND length(scan_run_id) BETWEEN 1 AND 128",
        params![project,finding_id],|r|r.get::<_,String>(0)).optional().map_err(|_|"query_failed")?.ok_or("not_found")?;
    if base == scan_run_id {
        return Err(BAD);
    }
    let saved = evidence::inspect(
        db,
        project,
        json!({"findingId":finding_id,"scanRunId":scan_run_id}),
    )?;
    let link = identity::inspect(
        db,
        project,
        identity::Request {
            finding_id,
            scan_run_id: scan_run_id.clone(),
        },
    )?;
    let delta = continuity::inspect(
        db,
        project,
        continuity::Request {
            base_scan_run_id: base,
            scan_run_id,
        },
        &mut continuity::Cache::default(),
    )?;
    if start != version()? {
        return Err("history_changed");
    }
    Ok(
        json!({"claim":saved["claim"],"identity":link,"rescan":saved["rescan"],
        "affected":delta,"expressionOriginVerified":false,"actualRepairVerified":false}),
    )
}

fn digest(value: &Value) -> String {
    blake3::hash(value.to_string().as_bytes())
        .to_hex()
        .to_string()
}

fn edit(before: &Value, after: &Value, path: &mut Vec<usize>, diff: &mut Vec<Value>) {
    if before == after {
        return;
    }
    if let (Some(a), Some(b)) = (before.as_array(), after.as_array()) {
        if a.first() == b.first() && a.len() == b.len() && a[0] != "var" {
            for i in 1..a.len() {
                path.push(i);
                edit(&a[i], &b[i], path, diff);
                path.pop();
            }
            return;
        }
    }
    diff.push(json!({"path":path,"old":digest(before),"new":digest(after)}));
}

fn table(v: &Value, assignments: usize) -> Result<Vec<u8>> {
    let hex = v.as_str().ok_or("missing_table")?;
    if hex.len() != 2 * assignments.div_ceil(8) || !hex.bytes().all(|x| x.is_ascii_hexdigit()) {
        return Err("invalid_table");
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| "invalid_table"))
        .collect()
}

fn bit(v: &[u8], i: usize) -> bool {
    v[i / 8] & (1 << (i % 8)) != 0
}

// Drop a literal only if every completion of the remaining assignment
// still witnesses the same change, including the forbidden predicate.
fn reduced(keys: &[String], n: usize, rows: &[Vec<u8>], first: usize) -> Value {
    let mut keep = n - 1;
    for j in 0..keys.len() {
        let candidate = keep & !(1 << j);
        if (0..n)
            .filter(|i| i & candidate == first & candidate)
            .all(|i| rows.iter().all(|row| bit(row, i) == bit(row, first)))
        {
            keep = candidate;
        }
    }
    let mut values = BTreeMap::new();
    for (j, k) in keys.iter().enumerate() {
        if keep & (1 << j) != 0 {
            values.insert(k, first & (1 << j) != 0);
        }
    }
    json!({"values":values,"completions":n>>keep.count_ones(),"before":bit(&rows[0],first),"after":bit(&rows[1],first)})
}

fn details(result: &Value, input: &Value, n: usize, checks: Vec<Check>) -> Result<Value> {
    let keys: Vec<String> =
        serde_json::from_value(result["variables"].clone()).map_err(|_| "missing_variables")?;
    if keys.len() > 12 || n != 1usize << keys.len() {
        return Err("incomplete_result");
    }
    let rows = result["truth"]
        .as_array()
        .ok_or("missing_table")?
        .iter()
        .map(|x| table(x, n))
        .collect::<Result<Vec<_>>>()?;
    if !matches!(rows.len(), 2 | 3) {
        return Err("invalid_table");
    }
    let mut observed = Vec::new();
    let mut mask_tests = Vec::new();
    for c in checks {
        if c.values.len() != keys.len() {
            return Err(BAD);
        }
        let mut i = 0;
        for (j, k) in keys.iter().enumerate() {
            if *c.values.get(k).ok_or(BAD)? {
                i |= 1 << j;
            }
        }
        let a = bit(&rows[0], i);
        let b = bit(&rows[1], i);
        observed.push(json!({"assignment":i,"expected":c.expected,"before":a,"after":b,"passes":b==c.expected}));
        mask_tests.push((i, c.expected));
    }
    let failed = observed.iter().filter(|v| v["passes"] == false).count();
    let mut mutations = Vec::new();
    if !mask_tests.is_empty() && failed == 0 {
        for (j, key) in keys.iter().enumerate() {
            // Substitute !x for every occurrence of x in the new guard.
            // This is exactly a permutation of its complete truth vector.
            let flip = 1 << j;
            let equivalent = (0..n).all(|i| bit(&rows[1], i) == bit(&rows[1], i ^ flip));
            let caught = mask_tests
                .iter()
                .position(|(i, expected)| bit(&rows[1], i ^ flip) != *expected);
            mutations.push(
                json!({"negatedVariable":key,"equivalent":equivalent,"caughtByCheck":caught}),
            );
        }
    }
    let mut diff = Vec::new();
    edit(&input["before"], &input["after"], &mut vec![], &mut diff);
    let minimized = if let Some(w) = result["counterexample"]["assignment"].as_u64() {
        if w as usize >= n {
            return Err("invalid_witness");
        }
        reduced(&keys, n, &rows, w as usize)
    } else {
        Value::Null
    };
    let target = if rows.len() == 3 {
        let (old, new, other) = (
            result["forbiddenGrants"][0]
                .as_u64()
                .ok_or("missing_scope")?,
            result["forbiddenGrants"][1]
                .as_u64()
                .ok_or("missing_scope")?,
            result["otherChanges"].as_u64().ok_or("missing_scope")?,
        );
        if new != 0 {
            "forbidden_grants_remain"
        } else if old == 0 {
            "no_original_witness"
        } else if other != 0 {
            "changed_outside_target"
        } else if failed != 0 {
            "regression_failed"
        } else {
            "removed_in_model"
        }
    } else {
        "insufficient_evidence"
    };
    Ok(
        json!({"status":target,"syntaxEdits":diff,"reducedCounterexample":minimized,"regressionChecks":observed,
        "failed":failed,"mutations":mutations,"actualRepairVerified":false,"canClose":false}),
    )
}

pub(crate) fn inspect(db: &Connection, project: &str, mut args: Value) -> Result<Value> {
    let request_digest = digest(&args);
    if args.to_string().len() > 16384 {
        return Err("request_too_large");
    }
    let fields = args.as_object_mut().ok_or(BAD)?;
    let context = fields
        .remove("context")
        .map(serde_json::from_value::<Context>)
        .transpose()
        .map_err(|_| BAD)?;
    let checks = fields
        .remove("checks")
        .map(serde_json::from_value::<Vec<Check>>)
        .transpose()
        .map_err(|_| BAD)?
        .unwrap_or_default();
    if checks.len() > 32 {
        return Err("check_budget");
    }
    let history = context.map(|c| history(db, project, c)).transpose()?;
    let start = Instant::now();
    let mut record = boolean::analyze(&serde_json::to_vec(&args).map_err(|_| BAD)?);
    let deadline =
        Duration::from_millis(record["budget"]["deadlineMs"].as_u64().unwrap_or_default());
    record["engine"] = json!(env!("CARGO_PKG_VERSION"));
    record["requestBlake3"] = json!(request_digest);
    record["reviewRules"] = json!("compoto/guard-review/1");
    record["requestLimits"] = json!({"bytes":16384,"checks":32,"outputBytes":131072});
    record["canClose"] = json!(false);
    record["history"] = json!(history);
    if record["result"]["status"] != "unknown" {
        let n = record["assignments"].as_u64().ok_or("incomplete_result")? as usize;
        record["review"] = details(&record["result"], &args, n, checks)?;
    }
    if record.to_string().len() > 131072 {
        return Err("output_budget");
    }
    if record["result"]["status"] != "unknown" && start.elapsed() >= deadline {
        record["result"] = json!({"status":"unknown","reason":"timeout"});
        record["review"] = Value::Null;
    }
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analyze(args: Value) -> Value {
        inspect(&Connection::open_in_memory().unwrap(), "demo", args).unwrap()
    }

    #[test]
    fn desktop_bridge_uses_the_same_bounded_review() {
        let tmp = tempfile::tempdir().unwrap();
        let db = crate::storage::Database::new(&tmp.path().join("workspace.db")).unwrap();
        let args = json!({"before":true,"after":false});
        assert_eq!(
            db.compare_guards("demo", args.clone()).unwrap(),
            analyze(args)
        );
        assert!(db
            .compare_guards(
                "demo",
                json!({"before":true,"after":true,
            "context":{"findingId":"absent","scanRunId":"wrong"}})
            )
            .is_err());
        let expired = db
            .compare_guards("demo", json!({"before":true,"after":true,"deadlineMs":0}))
            .unwrap();
        assert_eq!(expired["result"]["reason"], "timeout");
        assert!(expired["review"].is_null());
    }

    #[test]
    fn distinguish_local_change_cosmetic_edit_blanket_denial_and_regression() {
        let sample = json!({"before":["var","member"],"after":["and",["var","member"],["var","approved"]],
         "forbidden":["not",["var","approved"]],
         "checks":[{"values":{"member":true,"approved":true},"expected":true}]});
        let r = analyze(sample.clone());
        assert_eq!(r["result"]["status"], "not_equivalent");
        assert_eq!(r["result"]["forbiddenGrants"], json!([1, 0]));
        assert_eq!(r["review"]["status"], "removed_in_model");
        assert_eq!(r["review"]["actualRepairVerified"], false);
        assert_eq!(r["review"]["mutations"][0]["caughtByCheck"], 0);
        assert_eq!(r["review"]["mutations"][1]["caughtByCheck"], 0);
        assert_eq!(
            r["review"]["reducedCounterexample"]["values"],
            json!({"member":true,"approved":false})
        );
        let mut altered = sample.clone();
        altered["after"] = json!(["not", ["not", ["var", "member"]]]);
        let same = analyze(altered.clone());
        assert_eq!(same["result"]["status"], "equivalent");
        assert_eq!(same["review"]["status"], "forbidden_grants_remain");
        altered["after"] = json!(false);
        let blanket = analyze(altered);
        assert_eq!(blanket["review"]["status"], "changed_outside_target");
        assert_eq!(blanket["review"]["failed"], 1);
        let mut reverse = sample;
        reverse["checks"][0]["expected"] = json!(false);
        let failing = analyze(reverse);
        assert_eq!(failing["review"]["status"], "regression_failed");
        assert_eq!(failing["review"]["mutations"], json!([]));
        let reduced = analyze(
            json!({"before":["and",["var","p"],["or",true,["var","unused"]]],"after":false}),
        );
        assert_eq!(
            reduced["review"]["reducedCounterexample"]["values"],
            json!({"p":true})
        );
        assert_eq!(reduced["review"]["reducedCounterexample"]["completions"], 2);
        assert_eq!(reduced["review"]["status"], "insufficient_evidence");
    }

    #[test]
    fn unavailable_inputs_never_produce_scope_or_equivalence_claims() {
        for input in [
            json!({"before":false,"after":["and",false,["call","run"]]}),
            json!({"before":true,"after":true,"deadlineMs":0}),
            json!({"before":true,"after":true,"steps":1}),
            json!({"before":true,"after":true,"forbidden":null}),
            json!({"before":true,"after":null}),
            json!({"before":["add",2147483647,1],"after":true}),
            json!({"before":true,"after":true,"allowsNetwork":true}),
        ] {
            let r = analyze(input);
            assert_eq!(r["result"]["status"], "unknown");
            assert!(r["review"].is_null() && r["result"]["truth"].is_null());
            assert_eq!(r["canClose"], false);
        }
        let db = Connection::open_in_memory().unwrap();
        assert_eq!(
            inspect(
                &db,
                "demo",
                json!({"before":true,"after":true,"checks":[{"values":{"alien":true},"expected":true}]})
            ),
            Err(BAD)
        );
        assert_eq!(
            inspect(
                &db,
                "demo",
                json!({"before":true,"after":true,"checks":vec![json!({"values":{},"expected":true});33]})
            ),
            Err("check_budget")
        );
        assert_eq!(
            inspect(
                &db,
                "demo",
                json!({"before":true,"after":true,"context":{"findingId":"a","scanRunId":"s","root":"other"}})
            ),
            Err(BAD)
        );
    }

    // Exercise the reduction, variable mutations and syntax edits on the full
    // set of two-input truth vectors. Build trees in disjunctive normal form.
    fn tree(bits: u8) -> Value {
        let mut result = json!(false);
        for i in 0..4 {
            if bits & (1 << i) == 0 {
                continue;
            }
            let term = |name: &str, k| {
                if i & k == 0 {
                    json!(["not", ["var", name]])
                } else {
                    json!(["var", name])
                }
            };
            result = json!(["or", result, ["and", term("x", 1), term("y", 2)]]);
        }
        json!([
            "or",
            result,
            ["and", false, ["or", ["var", "x"], ["var", "y"]]]
        ])
    }

    #[test]
    fn all_two_variable_functions_replay_mutations_and_reduced_witnesses() {
        let db = Connection::open_in_memory().unwrap();
        for a in 0u8..16 {
            for b in 0u8..16 {
                let checks = (0..4)
                    .map(|i| json!({"values":{"x":i&1!=0,"y":i&2!=0},"expected":b&(1<<i)!=0}))
                    .collect::<Vec<_>>();
                let r = inspect(
                    &db,
                    "demo",
                    json!({"before":tree(a),"after":tree(b),"checks":checks}),
                )
                .unwrap();
                assert_eq!(r["result"]["differences"], (a ^ b).count_ones());
                for j in 0..2 {
                    let seen = &r["review"]["mutations"][j];
                    let mask = 1 << j;
                    let expected = (0..4).find(|i| ((b >> i) & 1) != ((b >> (i ^ mask)) & 1));
                    assert_eq!(seen["equivalent"], expected.is_none());
                    assert_eq!(seen["caughtByCheck"], json!(expected));
                }
                if a == b {
                    continue;
                }
                let condition = &r["review"]["reducedCounterexample"];
                let witness = &condition["values"];
                let mut completions = 0;
                for i in 0..4 {
                    if witness["x"].as_bool().is_some_and(|v| v != (i & 1 != 0))
                        || witness["y"].as_bool().is_some_and(|v| v != (i & 2 != 0))
                    {
                        continue;
                    }
                    completions += 1;
                    assert_eq!(condition["before"], a & (1 << i) != 0);
                    assert_eq!(condition["after"], b & (1 << i) != 0);
                    assert_ne!(condition["before"], condition["after"]);
                }
                assert!(completions > 0);
                assert_eq!(condition["completions"], completions);
            }
        }
    }

    #[test]
    fn deterministic_input_mutations_return_only_complete_proofs_or_unknown() {
        let seed = br#"{"before":["and",["var","x"],true],"after":["var","x"]}"#;
        for index in 0..seed.len() {
            for substitute in [0, b']', b'0', b'\\', 0xff] {
                let mut bytes = seed.to_vec();
                bytes[index] = substitute;
                let r = boolean::analyze(&bytes);
                if r["result"]["status"] == "unknown" {
                    assert!(r["result"]["truth"].is_null());
                } else {
                    let result = &r["result"];
                    let n = 1usize << result["variables"].as_array().unwrap().len();
                    assert_eq!(r["assignments"], n);
                    assert_eq!(
                        result["status"] == "equivalent",
                        result["truth"][0] == result["truth"][1]
                    );
                }
            }
        }
    }
}
