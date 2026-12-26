//! A conservative, read-only comparison of occurrence evidence.
//! No database updates and no scanner or filesystem access.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Site {
    pub digest: String,
    pub form: String,
}

impl Site {
    pub fn from_line(text: &str) -> Option<Self> {
        if text.len() > 4096 || text.contains(['\r', '\n', '\0']) {
            return None;
        }
        let source = text.trim();
        if source.is_empty() {
            return None;
        }
        // Canonicalize only an entire pure two-identifier Boolean guard.
        // No operand reorder, string folding, call semantics or type inference.
        let expr = source
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(source)
            .trim();
        let id = |s: &str| {
            let mut b = s.bytes();
            matches!(b.next(),Some(c) if c.is_ascii_alphabetic() || c==b'_')
                && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
        };
        for op in ["&&", "||"] {
            if let Some((left, right)) = expr.split_once(op) {
                let (l, r) = (left.trim(), right.trim());
                if id(l) && id(r) {
                    return Some(Self {
                        form: "boolean_guard_v1".into(),
                        digest: crate::fingerprint::hash_parts(&["guard/v1", l, op, r]),
                    });
                }
            }
        }
        if !source.bytes().any(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        Some(Self {
            form: "literal_line_v1".into(),
            digest: crate::fingerprint::hash_parts(&["literal/v1", source]),
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Evidence {
    pub scanner: String,
    pub rule: String,
    pub path: String,
    pub symbols: Vec<String>,
    pub native: Option<String>,
    pub site: Option<Site>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Verified,
    Candidate,
    Ambiguous,
    Conflict,
    Unknown,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub state: State,
    pub index: Option<usize>,
    pub reasons: Vec<&'static str>,
    pub inherit_disposition: bool,
}

impl Decision {
    pub fn decline(state: State, why: &'static str) -> Self {
        Self {
            state,
            index: None,
            reasons: vec![why],
            inherit_disposition: false,
        }
    }
}

/// Internal verification is limited to an identical DB occurrence in the same
/// workspace. A pair of arbitrary caller-supplied strings cannot assert this.
pub(crate) fn same_occurrence() -> Decision {
    Decision {
        state: State::Verified,
        index: Some(0),
        reasons: vec!["same_stored_occurrence"],
        inherit_disposition: false,
    }
}

fn classify(a: &Evidence, b: &Evidence) -> Result<Vec<&'static str>, (State, &'static str)> {
    if a.scanner.is_empty() || b.scanner.is_empty() || a.rule.is_empty() || b.rule.is_empty() {
        return Err((State::Unknown, "incomplete_origin"));
    }
    if a.scanner != b.scanner || a.rule != b.rule {
        return Err((State::Conflict, "origin_changed"));
    }
    if let (Some(x), Some(y)) = (&a.native, &b.native) {
        if !x.is_empty() && !y.is_empty() && x != y {
            return Err((State::Conflict, "different_native_identifiers"));
        }
    }
    let (Some(x), Some(y)) = (&a.site, &b.site) else {
        return Err((State::Unknown, "missing_source_evidence"));
    };
    if x.digest.is_empty() || y.digest.is_empty() || x.form != y.form {
        return Err((State::Unknown, "incomparable_source_evidence"));
    }
    if x != y {
        return Err((State::Conflict, "different_source_evidence"));
    }
    let same_file = !a.path.is_empty()
        && !b.path.is_empty()
        && crate::fingerprint::normalize_path(&a.path)
            == crate::fingerprint::normalize_path(&b.path);
    let same_symbol = a.symbols == b.symbols && a.symbols.iter().any(|s| !s.trim().is_empty());
    let same_native =
        a.native == b.native && a.native.as_ref().is_some_and(|s| !s.trim().is_empty());
    if !same_file && !same_symbol && !same_native {
        return Err((State::Unknown, "no_common_anchor"));
    }
    let mut reasons = vec!["same_origin", "same_site"];
    if same_file {
        reasons.push("same_path");
    }
    if same_symbol {
        reasons.push("same_symbol");
    }
    if same_native {
        reasons.push("same_native_identifier");
    }
    Ok(reasons)
}

/// Input must cover the full comparison set for the given rule and scanner.
/// Abstain on ties even when the input order is stable.
pub fn propose(previous: &Evidence, candidates: &[Evidence]) -> Decision {
    if candidates.len() > 4096 {
        return Decision::decline(State::Unknown, "candidate_budget");
    }
    let mut eligible = None;
    let mut uncertain = None;
    let mut conflict = None;
    for (index, current) in candidates.iter().enumerate() {
        match classify(previous, current) {
            Ok(reasons) => {
                if eligible.is_some() {
                    return Decision::decline(State::Ambiguous, "multiple_eligible_candidates");
                }
                eligible = Some(Decision {
                    state: State::Candidate,
                    index: Some(index),
                    reasons,
                    inherit_disposition: false,
                });
            }
            Err((State::Unknown, why)) => uncertain = Some(why),
            Err((_, why)) => conflict = Some(why),
        }
    }
    if let Some(why) = uncertain {
        return Decision::decline(State::Unknown, why);
    }
    eligible.unwrap_or_else(|| match conflict {
        Some(reason) => Decision::decline(State::Conflict, reason),
        None => Decision::decline(State::Unknown, "no_current_observation"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn anchor() -> Evidence {
        Evidence {
            scanner: "a".into(),
            rule: "r".into(),
            path: "src/guard.ts".into(),
            symbols: vec!["allow".into()],
            site: Site::from_line("member && allowed"),
            native: None,
        }
    }
    #[test]
    fn complete_guard_only() {
        let base = Site::from_line("member && allowed");
        assert_eq!(base, Site::from_line(" ( member&&allowed ) "));
        for text in [
            "member || allowed",
            "allowed && member",
            "member && allowed()",
            "member && allowed;",
            "member && (allowed)",
        ] {
            assert_ne!(base, Site::from_line(text));
        }
        for text in ["", "(", "a\nb", "a\0b", &"x".repeat(4097)] {
            assert_eq!(Site::from_line(text), None);
        }
    }
    #[test]
    fn verified_same_occurrence_still_carries_no_write_grant() {
        let result = same_occurrence();
        assert_eq!(result.state, State::Verified);
        assert!(!result.inherit_disposition);
    }
    #[test]
    fn never_inherit_or_break_ties() {
        let a = anchor();
        let b = Evidence {
            path: "lib/moved.ts".into(),
            ..a.clone()
        };
        let c = Evidence {
            site: None,
            ..a.clone()
        };
        let proposal = propose(&a, std::slice::from_ref(&b));
        assert_eq!(proposal.state, State::Candidate);
        assert!(!proposal.inherit_disposition);
        for order in [[a.clone(), b.clone()], [b.clone(), a.clone()]] {
            assert_eq!(propose(&a, &order).state, State::Ambiguous);
        }
        for order in [[b.clone(), c.clone()], [c.clone(), b.clone()]] {
            assert_eq!(propose(&a, &order).state, State::Unknown);
        }
        assert_eq!(propose(&a, &vec![a.clone(); 4097]).state, State::Unknown);
    }
}
