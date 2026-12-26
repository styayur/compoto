//! Bounded offline projections. No network, resolver, build execution or disposition authority.
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Check<T> = Result<T, &'static str>;
const INVALID: &str = "invalid_document";
const BUDGET: &str = "document_budget";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    format: String,
    source: String,
    payload: Value,
}

fn text<'a>(obj: &'a Value, key: &str) -> Check<&'a str> {
    let s = obj.get(key).and_then(Value::as_str).ok_or(INVALID)?;
    if s.trim().is_empty() || s.len() > 256 || s.chars().any(char::is_control) {
        return Err(INVALID);
    }
    Ok(s)
}
fn list<'a>(obj: &'a Value, key: &str) -> Check<&'a [Value]> {
    let values = obj.get(key).and_then(Value::as_array).ok_or(INVALID)?;
    if values.len() > 64 {
        return Err(BUDGET);
    }
    Ok(values)
}
fn optional<'a>(v: &'a Value, k: &str) -> Check<Option<&'a str>> {
    v.get(k).map(|_| text(v, k)).transpose()
}
fn key(v: &Value) -> String {
    blake3::hash(v.to_string().as_bytes()).to_hex().to_string()
}
fn decimal(v: &str) -> bool {
    match v.split_once('.') {
        None => matches!(v, "0" | "1"),
        Some((whole, frac)) => {
            !frac.is_empty()
                && frac.len() <= 16
                && ((whole == "0" && frac.bytes().all(|b| b.is_ascii_digit()))
                    || (whole == "1" && frac.bytes().all(|b| b == b'0')))
        }
    }
}
fn day(v: &str) -> bool {
    let [y, m, d] = v.split('-').collect::<Vec<_>>()[..] else {
        return false;
    };
    if y.len() != 4
        || m.len() != 2
        || d.len() != 2
        || ![y, m, d]
            .into_iter()
            .all(|s| s.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (y.parse::<i32>(), m.parse::<u8>(), d.parse::<u8>())
    else {
        return false;
    };
    year >= 2000
        && time::Month::try_from(month)
            .is_ok_and(|mon| time::Date::from_calendar_date(year, mon, day).is_ok())
}
fn cve(v: &str) -> bool {
    let mut parts = v.split('-');
    matches!((parts.next(),parts.next(),parts.next(),parts.next()),(Some("CVE"),Some(year),Some(index),None)
        if year.len()==4 && year.bytes().all(|b|b.is_ascii_digit()) && (4..=16).contains(&index.len()) && index.bytes().all(|b|b.is_ascii_digit()))
}

struct Projection {
    documents: Vec<Value>,
    edges: Vec<Value>,
    ranges: usize,
}
impl Projection {
    fn edge(&mut self, kind: &str, fields: Value) -> Check<()> {
        if self.edges.len() >= 64 {
            return Err(BUDGET);
        }
        self.edges
            .push(json!({"document":self.documents.len()-1,"relation":kind,"fields":fields}));
        Ok(())
    }
    fn spdx(&mut self, v: &Value) -> Check<()> {
        if text(v, "spdxVersion")? != "SPDX-2.3" {
            return Err(INVALID);
        }
        let mut ids = BTreeSet::new();
        for p in list(v, "packages")? {
            let id = text(p, "SPDXID")?;
            if !id.starts_with("SPDXRef-") || id.len() == 8 || !ids.insert(id) {
                return Err(INVALID);
            }
            let term = json!([id, text(p, "name")?, optional(p, "versionInfo")?]);
            self.edge(
                "component_listed",
                json!({"component":key(&term),"versionSupplied":p.get("versionInfo").is_some()}),
            )?;
        }
        Ok(())
    }
    fn cyclone(&mut self, v: &Value) -> Check<()> {
        if text(v, "bomFormat")? != "CycloneDX" || text(v, "specVersion")? != "1.6" {
            return Err(INVALID);
        }
        let mut refs = BTreeMap::new();
        for p in list(v, "components")? {
            let id = text(p, "bom-ref")?;
            let term = json!([
                id,
                text(p, "type")?,
                text(p, "name")?,
                optional(p, "version")?
            ]);
            let digest = key(&term);
            if refs.insert(id, digest.clone()).is_some() {
                return Err(INVALID);
            }
            self.edge(
                "component_listed",
                json!({"component":digest,"versionSupplied":p.get("version").is_some()}),
            )?;
        }
        if v.get("vulnerabilities").is_some() {
            for advisory in list(v, "vulnerabilities")? {
                let id = text(advisory, "id")?;
                let analysis = advisory.get("analysis").ok_or(INVALID)?;
                let state = text(analysis, "state")?;
                if !matches!(
                    state,
                    "not_affected"
                        | "exploitable"
                        | "in_triage"
                        | "resolved"
                        | "resolved_with_pedigree"
                        | "false_positive"
                ) {
                    return Err(INVALID);
                }
                let affected = list(advisory, "affects")?;
                if affected.is_empty() {
                    return Err(INVALID);
                }
                for a in affected {
                    let component = refs.get(text(a, "ref")?).ok_or("unresolved_component")?;
                    self.edge(
                        "vex_claim",
                        json!({"advisory":key(&json!(id)),"component":component,"state":state,
                        "justificationSupplied":optional(analysis,"justification")?.is_some()}),
                    )?;
                }
            }
        }
        Ok(())
    }
    fn osv(&mut self, v: &Value) -> Check<()> {
        let id = key(&json!(text(v, "id")?));
        let withdrawn = optional(v, "withdrawn")?.is_some();
        for a in list(v, "affected")? {
            let p = a.get("package").ok_or(INVALID)?;
            let package = key(&json!([text(p, "ecosystem")?, text(p, "name")?]));
            let ranges = if a.get("ranges").is_some() {
                list(a, "ranges")?.len()
            } else {
                0
            };
            self.ranges += ranges;
            let versions = if a.get("versions").is_some() {
                list(a, "versions")?
            } else {
                &[]
            };
            if versions.is_empty() && ranges == 0 {
                return Err(INVALID);
            }
            for version in versions {
                let s = version.as_str().ok_or(INVALID)?;
                if s.trim().is_empty() || s.len() > 256 || s.chars().any(char::is_control) {
                    return Err(INVALID);
                }
                self.edge("version_listed",json!({"advisory":id,"package":package,"version":key(version),"withdrawn":withdrawn}))?;
            }
            if ranges > 0 {
                self.edge(
                    "ranges_unresolved",
                    json!({"advisory":id,"package":package,"count":ranges,"withdrawn":withdrawn}),
                )?;
            }
        }
        Ok(())
    }
    fn epss(&mut self, v: &Value) -> Check<()> {
        for r in list(v, "data")? {
            let (name, date, score) = (text(r, "cve")?, text(r, "date")?, text(r, "epss")?);
            if !cve(name) || !day(date) || !decimal(score) {
                return Err(INVALID);
            }
            self.edge("external_score",json!({"advisory":key(&json!(name)),"source":"FIRST EPSS","date":date,"score":score}))?;
        }
        Ok(())
    }
    fn slsa(&mut self, v: &Value) -> Check<()> {
        if text(v, "_type")? != "https://in-toto.io/Statement/v1"
            || text(v, "predicateType")? != "https://slsa.dev/provenance/v1"
            || !v
                .pointer("/predicate/buildDefinition")
                .is_some_and(Value::is_object)
            || !v
                .pointer("/predicate/runDetails")
                .is_some_and(Value::is_object)
        {
            return Err(INVALID);
        }
        for s in list(v, "subject")? {
            let d = text(s.get("digest").ok_or(INVALID)?, "sha256")?;
            if d.len() != 64 || !d.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(INVALID);
            }
            self.edge(
                "attested_subject",
                json!({"sha256":d.to_ascii_lowercase(),"signatureChecked":false}),
            )?;
        }
        Ok(())
    }
}

pub fn inspect(input: Value) -> Check<Value> {
    if input.to_string().len() > 16_384 {
        return Err(BUDGET);
    }
    let docs: Vec<Document> = serde_json::from_value(input).map_err(|_| INVALID)?;
    if docs.is_empty() || docs.len() > 8 {
        return Err(BUDGET);
    }
    let mut p = Projection {
        documents: Vec::new(),
        edges: Vec::new(),
        ranges: 0,
    };
    for d in docs {
        if d.source.is_empty()
            || d.source.len() > 64
            || !d
                .source
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err(INVALID);
        }
        p.documents.push(json!({"format":d.format,"sourceDigest":key(&json!(d.source)),"projectionDigest":key(&d.payload)}));
        let n = p.edges.len();
        match d.format.as_str() {
            "spdx23" => p.spdx(&d.payload)?,
            "cyclonedx16" => p.cyclone(&d.payload)?,
            "epss" => p.epss(&d.payload)?,
            "osv" => p.osv(&d.payload)?,
            "slsa1" => p.slsa(&d.payload)?,
            _ => return Err("unsupported_document"),
        };
        if p.edges.len() == n {
            return Err("no_claims");
        }
    }
    Ok(
        json!({"version":"supply-claims/1","documents":p.documents,"edges":p.edges,
       "unresolvedRanges":p.ranges,"authority":"unverified_input","installed":"unknown",
       "affected":"unknown","reachable":"unknown","deployed":"unknown","fixVerified":false,"canClose":false}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(fmt: &str, payload: Value) -> Value {
        json!({"source":"example.dataset","format":fmt,"payload":payload})
    }
    fn component() -> Value {
        json!({"type":"library","name":"private-example","version":"1.2.3","bom-ref":"component-1"})
    }
    fn bom() -> Value {
        json!({"bomFormat":"CycloneDX","specVersion":"1.6","components":[component()],
       "vulnerabilities":[{"id":"CVE-2099-0001","analysis":{"state":"not_affected","justification":"code_not_present"},"affects":[{"ref":"component-1"}]},
                           {"id":"CVE-2099-0001","analysis":{"state":"exploitable"},"affects":[{"ref":"component-1"}]}]})
    }
    #[test]
    fn contradictory_claims_and_invented_score_never_grant_authority() {
        let rows = json!([
            doc(
                "spdx23",
                json!({"spdxVersion":"SPDX-2.3","packages":[{"SPDXID":"SPDXRef-p","name":"private-example","versionInfo":"1.2.3"}]})
            ),
            doc("cyclonedx16", bom()),
            doc(
                "osv",
                json!({"id":"CVE-2099-0001","affected":[{"package":{"name":"private-example","ecosystem":"Example"},"versions":["1.2.3"],"ranges":[{"type":"SEMVER"}]}]})
            ),
            doc(
                "epss",
                json!({"data":[{"cve":"CVE-2099-0001","epss":"0.004","date":"2024-02-29"}]})
            ),
            doc(
                "slsa1",
                json!({"_type":"https://in-toto.io/Statement/v1","predicateType":"https://slsa.dev/provenance/v1",
            "subject":[{"digest":{"sha256":"a".repeat(64)}}],"predicate":{"buildDefinition":{"externalParameters":{"command":"private-example"}},"runDetails":{}}})
            )
        ]);
        let graph = inspect(rows).unwrap();
        assert_eq!(graph["documents"].as_array().unwrap().len(), 5);
        assert_eq!(graph["edges"].as_array().unwrap().len(), 8);
        assert_eq!(
            graph["edges"][2]["fields"]["component"],
            graph["edges"][1]["fields"]["component"]
        );
        assert_eq!(graph["edges"][2]["fields"]["state"], "not_affected");
        assert_eq!(graph["edges"][3]["fields"]["state"], "exploitable");
        assert_eq!(
            graph["edges"][4]["fields"]["advisory"],
            graph["edges"][6]["fields"]["advisory"]
        );
        assert_eq!(graph["edges"][7]["fields"]["signatureChecked"], false);
        assert_eq!(graph["unresolvedRanges"], 1);
        assert_eq!(graph["reachable"], "unknown");
        assert_eq!(graph["affected"], "unknown");
        assert_eq!(graph["fixVerified"], false);
        assert_eq!(graph["canClose"], false);
        assert!(!graph.to_string().contains("private-example"));
    }

    #[test]
    fn ambiguous_unknown_and_over_budget_values_are_rejected() {
        let mut b = bom();
        b["components"] = json!([component(), component()]);
        assert_eq!(inspect(json!([doc("cyclonedx16", b)])), Err(INVALID));
        let mut b = bom();
        b["components"] = json!([]);
        assert_eq!(
            inspect(json!([doc("cyclonedx16", b)])),
            Err("unresolved_component")
        );
        for (score, date) in [
            ("1.1", "2024-12-01"),
            ("NaN", "2024-03-02"),
            ("-0.1", "2024-02-03"),
            ("0.8", "2025-02-29"),
        ] {
            let data = json!({"data":[{"epss":score,"cve":"CVE-2099-0001","date":date}]});
            assert_eq!(inspect(json!([doc("epss", data)])), Err(INVALID));
        }
        assert!(inspect(json!([doc("slsa1", json!({"payload":"unsigned"}))])).is_err());
        assert_eq!(
            inspect(json!(vec![doc("cyclonedx16", bom()); 9])),
            Err(BUDGET)
        );
        assert_eq!(inspect(json!(["a".repeat(16384)])), Err(BUDGET));
        assert_eq!(
            inspect(json!([doc("program", json!({}))])),
            Err("unsupported_document")
        );
    }
}
