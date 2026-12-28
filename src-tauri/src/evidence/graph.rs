//! Four-valued local observations on a bounded, retractable prerequisite graph.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub subject: String,
    pub revision: String,
    pub digest: String,
    pub scope: String,
    pub now: u64,
}

#[derive(Clone, Debug, Deserialize, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub id: String,
    pub subject: Option<String>,
    pub revision: Option<String>,
    pub digest: Option<String>,
    pub scope: Option<String>,
    pub producer: Option<String>,
    pub kind: Option<String>,
    pub seen: Option<u64>,
    pub until: Option<u64>,
    pub complete: Option<bool>,
    #[serde(default)]
    pub requires: Vec<String>,
}

#[derive(Serialize, Debug)]
pub struct Decision {
    state: &'static str,
    support: Vec<String>,
    refute: Vec<[String; 2]>,
    provenance: BTreeSet<String>,
    active: usize,
    filled: usize,
    required: usize,
}

pub struct Graph {
    records: BTreeMap<String, Fact>,
    dependents: BTreeMap<String, Vec<String>>,
    active: BTreeSet<String>,
    filled: usize,
    required: usize,
}

fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_:.".contains(&b))
}

fn digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Fact {
    fn fields(&self) -> usize {
        [
            Some(&self.id),
            self.subject.as_ref(),
            self.revision.as_ref(),
            self.digest.as_ref(),
            self.scope.as_ref(),
            self.producer.as_ref(),
            self.kind.as_ref(),
        ]
        .iter()
        .filter(|value| value.is_some_and(|s| !s.trim().is_empty()))
        .count()
            + usize::from(self.seen.is_some())
            + usize::from(self.until.is_some())
            + usize::from(self.complete.is_some())
    }

    fn available(&self, c: &Claim) -> bool {
        self.fields() == 10
            && self.subject.as_ref() == Some(&c.subject)
            && self.revision.as_ref() == Some(&c.revision)
            && self.scope.as_ref() == Some(&c.scope)
            && self.digest.as_ref() == Some(&c.digest)
            && self.producer.as_deref().is_some_and(id)
            && self.complete == Some(true)
            && self.seen.is_some_and(|t| t <= c.now)
            && self.until.is_some_and(|t| t > c.now)
    }
}

impl Graph {
    pub fn build(claim: &Claim, facts: Vec<Fact>) -> Result<Self, &'static str> {
        if !id(&claim.subject)
            || !id(&claim.scope)
            || !id(&claim.revision)
            || !digest(&claim.digest)
        {
            return Err("invalid_claim");
        }
        if facts.len() > 4096 {
            return Err("fact_budget");
        }
        let mut records = BTreeMap::new();
        let mut filled = 0;
        let required = facts.len() * 10;
        for f in facts {
            if !id(&f.id) || f.requires.len() > 32 || f.requires.iter().any(|p| !id(p)) {
                return Err("invalid_record");
            }
            filled += f.fields();
            if let Some(old) = records.get(&f.id) {
                if old != &f {
                    return Err("reused_evidence_id");
                }
            } else {
                records.insert(f.id.clone(), f);
            }
        }
        let mut active = BTreeSet::new();
        let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut indegrees = BTreeMap::new();
        let mut queue = VecDeque::new();
        for (k, f) in &records {
            let mut inputs = 0;
            for key in &f.requires {
                if records.contains_key(key) {
                    dependents.entry(key.clone()).or_default().push(k.clone());
                    inputs += 1;
                }
            }
            indegrees.insert(k, inputs);
            if inputs == 0 {
                queue.push_back(k.clone())
            }
        }
        let mut visited = 0;
        while let Some(k) = queue.pop_front() {
            let fact = &records[&k];
            visited += 1;
            if fact.available(claim) && fact.requires.iter().all(|r| active.contains(r)) {
                active.insert(k.clone());
            }
            if let Some(children) = dependents.get(&k) {
                for child in children {
                    let n = indegrees.get_mut(child).ok_or("missing_node")?;
                    *n -= 1;
                    if *n == 0 {
                        queue.push_back(child.clone())
                    }
                }
            }
        }
        if visited != records.len() {
            return Err("dependency_cycle");
        }
        Ok(Self {
            records,
            dependents,
            active,
            filled,
            required,
        })
    }

    pub fn revoke(&mut self, key: &str) {
        // Monotone removal. Reinstatement requires a fresh claim evaluation.
        let mut pending = vec![key.to_owned()];
        while let Some(k) = pending.pop() {
            if self.active.remove(&k) {
                if let Some(children) = self.dependents.get(&k) {
                    pending.extend(children.iter().cloned());
                }
            }
        }
    }

    pub fn evaluate(&self) -> Result<Decision, &'static str> {
        let selected = |role: &str| {
            self.active
                .iter()
                .filter(|k| self.records[*k].kind.as_deref() == Some(role))
                .cloned()
                .collect::<Vec<_>>()
        };
        let support = selected("reproduced");
        let coverage = selected("target_covered");
        let negatives = selected("negative_regression");
        if coverage.len().saturating_mul(negatives.len()) > 4096 {
            return Err("proof_budget");
        }
        let mut refute = Vec::new();
        for a in &negatives {
            for b in &coverage {
                if self.records[a].producer != self.records[b].producer {
                    refute.push([a.clone(), b.clone()]);
                }
            }
        }
        let state = match (support.is_empty(), refute.is_empty()) {
            (true, true) => "unknown",
            (false, true) => "observed",
            (true, false) => "verified_local_negative",
            (false, false) => "contradicted",
        };
        let mut pending = support.clone();
        pending.extend(refute.iter().flatten().cloned());
        let mut provenance = BTreeSet::new();
        while let Some(k) = pending.pop() {
            if !self.active.contains(&k) {
                return Err("stale_provenance");
            }
            if provenance.insert(k.clone()) {
                pending.extend(self.records[&k].requires.iter().cloned());
            }
        }
        Ok(Decision {
            state,
            support,
            refute,
            provenance,
            active: self.active.len(),
            filled: self.filled,
            required: self.required,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn claim() -> Claim {
        Claim {
            subject: "q".into(),
            scope: "scope".into(),
            digest: "a".repeat(64),
            revision: "v1".into(),
            now: 10,
        }
    }
    fn record(key: &str, role: &str) -> Fact {
        Fact {
            id: key.into(),
            subject: Some("q".into()),
            scope: Some("scope".into()),
            revision: Some("v1".into()),
            digest: Some("a".repeat(64)),
            kind: Some(role.into()),
            seen: Some(10),
            until: Some(11),
            producer: Some(role.into()),
            complete: Some(true),
            requires: Vec::new(),
        }
    }
    #[test]
    fn conflicts_cycles_and_budget_fail_closed() {
        let mut a = record("a", "reproduced");
        let mut b = record("b", "reproduced");
        a.requires.push("b".into());
        b.requires.push("a".into());
        assert!(matches!(
            Graph::build(&claim(), vec![a.clone(), b]),
            Err("dependency_cycle")
        ));
        assert!(matches!(
            Graph::build(&claim(), vec![a.clone(), record("a", "source")]),
            Err("reused_evidence_id")
        ));
        assert!(matches!(
            Graph::build(&claim(), vec![record("", "source")]),
            Err("invalid_record")
        ));
        assert!(matches!(
            Graph::build(&claim(), vec![a; 4097]),
            Err("fact_budget")
        ));
        let facts = (0..65)
            .flat_map(|i| {
                [
                    record(&format!("a{i}"), "target_covered"),
                    record(&format!("b{i}"), "negative_regression"),
                ]
            })
            .collect();
        let g = Graph::build(&claim(), facts).unwrap();
        assert!(matches!(g.evaluate(), Err("proof_budget")));
    }
    #[test]
    fn deleting_one_positive_preserves_independent_support() {
        let mut a = record("a", "reproduced");
        a.requires.push("source".into());
        let mut g = Graph::build(
            &claim(),
            vec![record("source", "source"), a, record("b", "reproduced")],
        )
        .unwrap();
        g.revoke("source");
        assert_eq!(g.evaluate().unwrap().support, ["b"]);
        g.revoke("b");
        assert_eq!(g.evaluate().unwrap().state, "unknown");
    }
}
