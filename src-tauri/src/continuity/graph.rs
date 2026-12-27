//! Revision-local dependency summaries. No database, I/O, global state or scanner access.
use std::collections::BTreeSet;

pub type Digest = [u8; 32];

#[derive(Clone, Copy, Debug)]
pub struct Fact {
    pub file: Digest,
    pub symbol: Digest,
    pub evidence: Digest,
    pub severity: u8,
    pub parent: Option<usize>,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Summary {
    pub digest: Digest,
    pub highest: u8,
}

fn compute(f: &Fact, rule: u64, earlier: &[Summary]) -> Summary {
    let mut h = blake3::Hasher::new();
    h.update(b"compoto/priority/v1\0");
    h.update(&rule.to_le_bytes());
    h.update(&f.file);
    h.update(&f.symbol);
    h.update(&f.evidence);
    h.update(&[f.severity]);
    let mut highest = f.severity;
    if let Some(p) = f.parent {
        let prior = &earlier[p];
        h.update(&(p as u64).to_le_bytes());
        h.update(&prior.digest);
        highest = highest.max(prior.highest);
    }
    Summary {
        digest: *h.finalize().as_bytes(),
        highest,
    }
}

pub struct Graph {
    rule: u64,
    inputs: Vec<Fact>,
    children: Vec<Vec<usize>>,
    values: Vec<Summary>,
    counts: [usize; 5],
}

impl Graph {
    pub fn build(inputs: Vec<Fact>, rule: u64) -> Result<Self, &'static str> {
        if inputs.len() > 1_000_000 {
            return Err("node_budget");
        }
        let mut children = vec![Vec::new(); inputs.len()];
        let mut values = Vec::with_capacity(inputs.len());
        let mut counts = [0; 5];
        for (index, f) in inputs.iter().enumerate() {
            if f.severity > 4 {
                return Err("severity");
            }
            if let Some(p) = f.parent {
                if p >= index {
                    return Err("dependency_order");
                }
                children[p].push(index);
            }
            let s = compute(f, rule, &values);
            counts[usize::from(s.highest)] += 1;
            values.push(s);
        }
        Ok(Self {
            inputs,
            rule,
            children,
            values,
            counts,
        })
    }

    pub fn values(&self) -> &[Summary] {
        &self.values
    }
    pub fn counts(&self) -> [usize; 5] {
        self.counts
    }

    fn refresh(&mut self, i: usize) {
        let old = self.values[i];
        let new = compute(&self.inputs[i], self.rule, &self.values[..i]);
        self.counts[usize::from(old.highest)] -= 1;
        self.counts[usize::from(new.highest)] += 1;
        self.values[i] = new;
    }

    /// Validate the entire delta before publishing any changes. A topology change
    /// requires a fresh build. Return the number of nodes recomputed.
    pub fn update(&mut self, rule: u64, updates: &[(usize, Fact)]) -> Result<usize, &'static str> {
        if updates.len() > self.inputs.len() {
            return Err("edit_budget");
        }
        let mut dirty = BTreeSet::new();
        for (i, f) in updates {
            let Some(previous) = self.inputs.get(*i) else {
                return Err("ordinal");
            };
            if f.parent != previous.parent {
                return Err("rebuild_required");
            }
            if f.severity > 4 || !dirty.insert(*i) {
                return Err("invalid_delta");
            }
        }
        for &(i, f) in updates {
            self.inputs[i] = f
        }
        if rule != self.rule || dirty.len() == self.inputs.len() {
            self.rule = rule;
            for i in 0..self.inputs.len() {
                self.refresh(i)
            }
            return Ok(self.inputs.len());
        }
        let mut count = 0;
        while let Some(i) = dirty.pop_first() {
            self.refresh(i);
            count += 1;
            dirty.extend(self.children[i].iter().copied());
        }
        Ok(count)
    }

    /// Compact snapshot. Verify the entire derived state against the current
    /// source of truth at reopen. Never deserialize or trust caller-provided edges.
    pub fn snapshot(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(24 + 33 * self.values.len());
        bytes.extend_from_slice(b"CCB1\0\0\0\0");
        bytes.extend_from_slice(&self.rule.to_le_bytes());
        bytes.extend_from_slice(&(self.values.len() as u64).to_le_bytes());
        for value in &self.values {
            bytes.extend_from_slice(&value.digest);
            bytes.push(value.highest);
        }
        bytes
    }

    pub fn recover(
        inputs: Vec<Fact>,
        rule: u64,
        bytes: &[u8],
    ) -> Result<(Self, bool), &'static str> {
        let fresh = Self::build(inputs, rule)?;
        let invalid = fresh.snapshot() != bytes;
        Ok((fresh, invalid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_delta_preserves_graph() {
        let a = Fact {
            file: [0; 32],
            symbol: [1; 32],
            evidence: [2; 32],
            severity: 0,
            parent: None,
        };
        let b = Fact {
            parent: Some(0),
            ..a
        };
        let c = Fact {
            parent: Some(1),
            ..b
        };
        let changed = Fact { severity: 4, ..a };
        let mut g = Graph::build(vec![a, b, c, a], 9).unwrap();
        let initial = g.snapshot();
        for delta in [
            vec![(0, changed), (1, a)],
            vec![(0, changed), (0, a)],
            vec![(0, changed), (4, b)],
        ] {
            assert!(g.update(10, &delta).is_err());
            assert_eq!(g.snapshot(), initial);
        }
        assert_eq!(g.update(9, &[(0, changed)]), Ok(3));
        assert_eq!(g.counts(), [1, 0, 0, 0, 3]);
        assert_eq!(
            g.values()[3].digest,
            Graph::build(vec![a], 9).unwrap().values()[0].digest
        );
        assert_eq!(g.update(10, &[]), Ok(4));
        assert_eq!(g.update(10, &[(0, a)]), Ok(3));
        assert_eq!(g.counts(), [4, 0, 0, 0, 0]);
        assert!(Graph::recover(vec![a, b, c, a], 10, &initial).unwrap().1);
        assert!(
            Graph::recover(vec![a, b, c, a], 9, &initial[2..])
                .unwrap()
                .1
        );
        assert!(!Graph::recover(vec![a, b, c, a], 9, &initial).unwrap().1);
        assert!(Graph::build(vec![b], 0).is_err());
        assert!(Graph::build(vec![Fact { severity: 5, ..a }], 0).is_err());
    }
}
