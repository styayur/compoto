//! Real process, synthetic database. No Tauri or scanner is involved.
use rusqlite::Connection;
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Output, Stdio};

struct Fixture(tempfile::TempDir);

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = Connection::open(dir.path().join("test.db")).unwrap();
        db.execute_batch(
            "
        CREATE TABLE schema_migrations(version INTEGER);
        INSERT INTO schema_migrations VALUES (2);
        CREATE TABLE projects(id TEXT, path TEXT);
        CREATE TABLE scan_runs(id TEXT, project_id TEXT, security_ir_version INTEGER);
        CREATE TABLE finding_identities(id TEXT, project_id TEXT, note TEXT);
        CREATE TABLE findings(id TEXT, project_id TEXT, identity_id TEXT, scan_run_id TEXT,
        scanner_id TEXT, rule_id TEXT, severity TEXT, status TEXT, triage_note TEXT);
        INSERT INTO scan_runs VALUES ('first','one',1),('second','two',1);
        INSERT INTO finding_identities VALUES ('a','one',NULL),('b','two',NULL);
        INSERT INTO findings VALUES ('1','one','a','first','test','rule','high','new',NULL),
            ('2','two','b','second','private','hidden','low','new',NULL),
            ('3','one','a','first','test','rule','high','new',NULL);
        ",
        )
        .unwrap();
        db.execute(
            "INSERT INTO projects VALUES ('one',?1)",
            [dir.path().canonicalize().unwrap().to_str().unwrap()],
        )
        .unwrap();
        Self(dir)
    }
    fn run(&self, command: &str, allow: bool, body: &str) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_compoto-cli"));
        cmd.arg(command)
            .arg(self.0.path().join("test.db"))
            .arg(self.0.path());
        if allow {
            cmd.arg("--allow-note");
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(body.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }
}
fn parse(out: Output) -> Value {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn scope_paging_and_first_note_are_enforced_by_the_process() {
    let f = Fixture::new();
    let caps = parse(f.run("capabilities", false, ""));
    assert_eq!(caps["readOnly"], true);
    assert_eq!(
        caps["tools"].as_array().unwrap().len(),
        if cfg!(feature = "equivalence") { 5 } else { 4 }
    );
    if cfg!(feature = "equivalence") {
        assert_eq!(caps["tools"][4]["name"], "equivalence");
        assert_eq!(caps["tools"][4]["annotations"]["readOnlyHint"], true);
    }
    assert_eq!(caps["tools"][3]["name"], "evidence");
    assert_eq!(caps["tools"][3]["annotations"]["readOnlyHint"], true);
    assert_eq!(caps["tools"][2]["name"], "continuity");
    assert_eq!(caps["tools"][2]["annotations"]["readOnlyHint"], true);
    assert_eq!(caps["tools"][0]["name"], "findings");
    assert_eq!(caps["tools"][1]["name"], "identity");
    assert_eq!(caps["tools"][1]["annotations"]["readOnlyHint"], true);
    let first = parse(f.run("findings", false, r#"{"limit":1}"#));
    assert_eq!(first["nextCursor"], "1");
    assert_eq!(first["items"][0]["scanRunId"], "first");
    assert_eq!(first["items"][0]["sourceIrVersion"], 1);
    let last = parse(f.run("findings", false, r#"{"cursor":"1"}"#));
    assert_eq!(last["items"].as_array().unwrap().len(), 1);
    assert_eq!(last["items"][0]["id"], "3");
    assert!(last["nextCursor"].is_null());
    for bad in [
        r#"{"project":"two"}"#,
        r#"{"limit":0}"#,
        r#"{"limit":51}"#,
        r#"{"cursor":"-1"}"#,
        r#"{"workspace":".."}"#,
        r#"{"allowNote":true}"#,
    ] {
        assert!(!f.run("findings", false, bad).status.success());
    }
    let body = r#"{"findingId":"1","note":"investigating"}"#;
    assert!(!f.run("add_note", false, body).status.success());
    assert!(!f
        .run(
            "add_note",
            true,
            r#"{"findingId":"2","note":"unauthorized"}"#
        )
        .status
        .success());
    assert_eq!(parse(f.run("add_note", true, body))["recorded"], true);
    assert!(!f.run("add_note", true, body).status.success());
    let db = Connection::open(f.0.path().join("test.db")).unwrap();
    let n:i64=db.query_row("SELECT count(*) FROM findings WHERE triage_note='investigating' AND status='new' AND project_id='one'",[],|r|r.get(0)).unwrap();
    assert_eq!(n, 2);
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM findings WHERE project_id='two' AND triage_note IS NOT NULL",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn mcp_lifecycle_scoped_tools_and_budget() {
    let f = Fixture::new();
    let mut requests = String::from("invalid\n");
    for request in [
        json!({"jsonrpc":"2.0","method":"tools/list","id":1}),
        json!({"jsonrpc":"2.0","method":"initialize","id":2,"params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","method":"tools/list","id":"discovery"}),
        json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"add_note","arguments":{"findingId":"1","note":"fail"}},"id":4}),
        json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"findings","arguments":{"limit":2}},"id":5}),
        json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"run_scanner"},"id":6}),
    ] {
        requests.push_str(&format!("{request}\n"));
    }
    requests.push_str(&"a".repeat(16385));
    let out = f.run("mcp", false, &requests);
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(!stdout.contains("hidden"));
    let lines: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 8);
    assert_eq!(lines[0]["error"]["code"], -32700);
    assert_eq!(lines[1]["error"]["code"], -32002);
    assert_eq!(lines[2]["result"]["serverInfo"]["name"], "compoto");
    assert_eq!(lines[3]["id"], "discovery");
    assert_eq!(
        lines[3]["result"]["tools"].as_array().unwrap().len(),
        if cfg!(feature = "equivalence") { 5 } else { 4 }
    );
    assert_eq!(lines[3]["result"]["tools"][3]["name"], "evidence");
    assert_eq!(lines[3]["result"]["tools"][2]["name"], "continuity");
    assert_eq!(lines[3]["result"]["tools"][1]["name"], "identity");
    assert_eq!(lines[4]["error"]["message"], "tool_unavailable");
    assert_eq!(
        lines[5]["result"]["structuredContent"]["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(lines[6]["error"]["message"], "tool_unavailable");
    assert_eq!(lines[7]["error"]["message"], "request_too_large");
}

#[test]
fn identity_cli_and_mcp_do_not_cross_projects_or_accept_custom_evidence() {
    let f = Fixture::new();
    let conn = Connection::open(f.0.path().join("test.db")).unwrap();
    conn.execute_batch("
        ALTER TABLE scan_runs ADD COLUMN status TEXT DEFAULT 'completed';
        ALTER TABLE scan_runs ADD COLUMN source TEXT DEFAULT 'scan';
        ALTER TABLE findings ADD COLUMN file_path TEXT DEFAULT 'private.rs';
        ALTER TABLE findings ADD COLUMN candidate_json TEXT DEFAULT '{}';
        UPDATE findings SET candidate_json=json_object('id',id,'scanRunId',scan_run_id,
            'scannerId',scanner_id,'ruleId',rule_id);
        INSERT INTO scan_runs VALUES ('third','one',1,'completed','scan');
        UPDATE findings SET scan_run_id='third',candidate_json=json_set(candidate_json,'$.scanRunId','third') WHERE id='3';
    ").unwrap();
    let args = json!({"findingId":"1","scanRunId":"third"});
    let unknown = parse(f.run("identity", false, &args.to_string()));
    assert_eq!(unknown["state"], "unknown");
    assert_eq!(unknown["inheritDisposition"], false);
    assert!(!unknown.to_string().contains("private.rs"));
    let same = parse(f.run(
        "identity",
        false,
        r#"{"findingId":"1","scanRunId":"first"}"#,
    ));
    assert_eq!(same["state"], "verified");
    assert_eq!(same["linkedFindingId"], "1");
    for invalid in [
        json!({"findingId":"2","scanRunId":"first"}),
        json!({"findingId":"1","scanRunId":"second"}),
        json!({"findingId":"1","scanRunId":"third","site":"trusted"}),
        json!({"findingId":"1","scanRunId":"third","inheritDisposition":true}),
        json!({"findingId":"","scanRunId":"third"}),
    ] {
        let output = f.run("identity", true, &invalid.to_string());
        assert!(!output.status.success());
        assert!(!String::from_utf8_lossy(&output.stdout).contains("private"));
    }
    let requests=[
        json!({"jsonrpc":"2.0","method":"initialize","id":1,"params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"identity","arguments":args},"id":2}),
    ].into_iter().map(|v|format!("{v}\n")).collect::<String>();
    let output = f.run("mcp", false, &requests);
    assert!(output.status.success());
    let line = String::from_utf8(output.stdout).unwrap();
    let result: Value = serde_json::from_str(line.lines().last().unwrap()).unwrap();
    assert_eq!(result["result"]["structuredContent"], unknown);
    assert_eq!(
        conn.query_row(
            "SELECT COUNT(*) FROM findings WHERE triage_note IS NOT NULL",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

fn recorded_runs() -> (Fixture, Connection) {
    let f = Fixture::new();
    let conn = Connection::open(f.0.path().join("test.db")).unwrap();
    conn.execute_batch("
        ALTER TABLE scan_runs ADD COLUMN status TEXT DEFAULT 'completed';
        ALTER TABLE scan_runs ADD COLUMN source TEXT DEFAULT 'scan';
        ALTER TABLE scan_runs ADD COLUMN finding_count INTEGER DEFAULT 1;
        ALTER TABLE scan_runs ADD COLUMN git_commit TEXT DEFAULT 'abc123';
        INSERT INTO scan_runs(id,project_id,security_ir_version) VALUES ('third','one',2);
        CREATE TABLE scanner_runs(scan_run_id TEXT, scanner_id TEXT, status TEXT);
        INSERT INTO scanner_runs VALUES ('first','test','completed'),('second','private','completed'),('third','test','completed');
        ALTER TABLE findings ADD COLUMN file_path TEXT DEFAULT 'private.rs';
        ALTER TABLE findings ADD COLUMN candidate_json TEXT;
        ALTER TABLE findings ADD COLUMN provenance_json TEXT;
        ALTER TABLE findings ADD COLUMN start_line INTEGER DEFAULT 2;
        ALTER TABLE findings ADD COLUMN end_line INTEGER DEFAULT 2;
        ALTER TABLE findings ADD COLUMN start_column INTEGER DEFAULT 1;
        ALTER TABLE findings ADD COLUMN end_column INTEGER DEFAULT 2;
        ALTER TABLE findings ADD COLUMN code_flows_json TEXT DEFAULT '[]';
        ALTER TABLE findings ADD COLUMN related_locations_json TEXT DEFAULT '[]';
        ALTER TABLE findings ADD COLUMN fixes_json TEXT DEFAULT '[]';
        ALTER TABLE findings ADD COLUMN taxa_json TEXT DEFAULT '[]';
        UPDATE findings SET scan_run_id='third',severity='critical' WHERE id='3';
        UPDATE findings SET candidate_json=json_object('id',id,'scanRunId',scan_run_id,
            'scannerId',scanner_id,'ruleId',rule_id,'signature','sensitive'),
            provenance_json=json_object('scanRunId',scan_run_id,'scannerId',scanner_id);
    ").unwrap();
    (f, conn)
}

#[test]
fn continuity_is_read_only_project_bound_and_reusable_only_after_validation() {
    let (f, conn) = recorded_runs();
    let args = json!({"baseScanRunId":"first","scanRunId":"third"});
    let delta = parse(f.run("continuity", false, &args.to_string()));
    assert!(delta["commit"].is_null());
    assert_eq!(delta["verifiedByFullRecomputation"], true);
    assert_eq!(delta["counts"], json!([0, 0, 0, 0, 1]));
    assert_eq!(delta["baseCounts"], json!([0, 0, 0, 1, 0]));
    assert_eq!(delta["canClose"], false);
    assert_eq!(delta["scannerInvoked"], false);
    for invalid in [
        json!({"baseScanRunId":"first","scanRunId":"second"}),
        json!({"baseScanRunId":"second","scanRunId":"third"}),
        json!({"baseScanRunId":"first","scanRunId":"third","rules":[]}),
        json!({"baseScanRunId":"first","scanRunId":"third","runScanner":true}),
        json!({"baseScanRunId":"first","scanRunId":"third","projectId":"two"}),
        json!({"baseScanRunId":"first","scanRunId":"first"}),
    ] {
        let out = f.run("continuity", true, &invalid.to_string());
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
    let requests=[
        json!({"jsonrpc":"2.0","method":"initialize","id":1,"params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"continuity","arguments":args},"id":2}),
        json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"continuity","arguments":{"baseScanRunId":"third","scanRunId":"first"}},"id":3}),
    ].into_iter().map(|v|format!("{v}\n")).collect::<String>();
    let out = f.run("mcp", false, &requests);
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    for token in ["private.rs", "sensitive", "hidden"] {
        assert!(!stdout.contains(token));
    }
    let lines: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines[1]["result"]["structuredContent"], delta);
    assert_eq!(
        lines[2]["result"]["structuredContent"]["baseCache"],
        "validated"
    );
    assert_eq!(
        lines[2]["result"]["structuredContent"]["digest"],
        delta["baseDigest"]
    );
    assert_eq!(
        conn.query_row(
            "SELECT count(*) FROM findings WHERE status<>'new' OR triage_note IS NOT NULL",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn evidence_tools_accept_scoped_records_and_keep_user_assertions_separate() {
    let (f, conn) = recorded_runs();
    let body = json!({"findingId":"1","scanRunId":"third","documents":[{
        "source":"local","format":"spdx23","payload":{"spdxVersion":"SPDX-2.3","packages":[{
          "SPDXID":"SPDXRef-x","name":"sensitive_package","versionInfo":"1"}]}}]});
    let answer = parse(f.run("evidence", false, &body.to_string()));
    assert_eq!(answer["rescan"]["state"], "observed_again");
    assert_eq!(answer["supply"]["edges"][0]["relation"], "component_listed");
    assert_eq!(answer["supply"]["reachable"], "unknown");
    assert_eq!(answer["proofs"]["after"]["state"], "unknown");
    assert_eq!(answer["canClose"], false);
    let mut extra = answer["claim"].clone();
    extra.as_object_mut().unwrap().remove("now");
    extra.as_object_mut().unwrap().extend(
        json!({"id":"u1","producer":"p42","kind":"reproduced",
        "complete":true,"seen":0,"until":4102444800_u64})
        .as_object()
        .unwrap()
        .clone(),
    );
    let mut check = body.clone();
    check["facts"] = json!([extra]);
    check["withdraw"] = json!(["u1"]);
    let requests=[
        json!({"jsonrpc":"2.0","method":"initialize","id":1,"params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"evidence","arguments":check},"id":2}),
        json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"evidence","arguments":{"findingId":"2"}},"id":3}),
    ].into_iter().map(|v|format!("{v}\n")).collect::<String>();
    let out = f.run("mcp", false, &requests);
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    for token in ["private.rs", "sensitive", "hidden"] {
        assert!(!stdout.contains(token));
    }
    let lines: Vec<Value> = stdout
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    let proof = &lines[1]["result"]["structuredContent"]["proofs"];
    assert_eq!(proof["before"]["state"], "observed");
    assert_eq!(proof["after"]["state"], "unknown");
    assert_eq!(proof["recomputed"], true);
    assert_eq!(lines[2]["result"]["isError"], true);
    for bad in [
        json!({"findingId":"1","scanRunId":"second"}),
        json!({"findingId":"2"}),
        json!({"findingId":"1","now":0}),
        json!({"findingId":"1","facts":[{"id":"u1","kind":"verified"}]}),
        json!({"findingId":"1","projectId":"two"}),
        json!({"findingId":"1","documents":[{"source":"x","format":"shell","payload":{}}]}),
        json!({"findingId":"1","close":true}),
        json!({"findingId":"1","path":"private.rs"}),
        json!({"findingId":"1","withdraw":["u1"]}),
        json!({"findingId":"1","facts":vec![json!({"id":"u1"});33]}),
    ] {
        let out = f.run("evidence", true, &bad.to_string());
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
    assert_eq!(
        conn.query_row(
            "SELECT count(*) FROM findings WHERE status<>'new' OR triage_note IS NOT NULL",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[cfg(feature = "equivalence")]
#[test]
fn guard_comparison_scopes_history_and_never_runs_repairs() {
    let (f, conn) = recorded_runs();
    let args = json!({"before":true,"after":["var","approved"],"forbidden":["not",["var","approved"]],
        "context":{"findingId":"1","scanRunId":"third"}});
    let out = parse(f.run("equivalence", false, &args.to_string()));
    assert_eq!(out["review"]["status"], "removed_in_model");
    assert_eq!(out["history"]["rescan"]["state"], "observed_again");
    assert_eq!(out["history"]["actualRepairVerified"], false);
    assert_eq!(
        out["history"]["affected"]["verifiedByFullRecomputation"],
        true
    );
    assert_eq!(out["history"]["identity"]["inheritDisposition"], false);
    let requests=[
        json!({"jsonrpc":"2.0","method":"initialize","id":1,"params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"equivalence","arguments":args},"id":2}),
        json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"equivalence","arguments":{"before":true,"after":true,"deadlineMs":0}},"id":3})
    ].into_iter().map(|v|format!("{v}\n")).collect::<String>();
    let transport = f.run("mcp", false, &requests);
    assert!(transport.status.success());
    let stdout = String::from_utf8(transport.stdout).unwrap();
    assert!(!stdout.contains("sensitive") && !stdout.contains("private"));
    let lines: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(
        lines[1]["result"]["structuredContent"]["result"],
        out["result"]
    );
    assert_eq!(
        lines[2]["result"]["structuredContent"]["result"]["reason"],
        "timeout"
    );
    for mut invalid in [
        json!({"findingId":"2","scanRunId":"third"}),
        json!({"findingId":"1","scanRunId":"second"}),
        json!({"findingId":"1","scanRunId":"third","path":"elsewhere"}),
    ] {
        let mut bad = args.clone();
        bad["context"] = invalid.take();
        assert!(!f
            .run("equivalence", true, &bad.to_string())
            .status
            .success());
    }
    assert_eq!(
        conn.query_row(
            "SELECT count(*) FROM findings WHERE status<>'new' OR triage_note IS NOT NULL",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[cfg(not(feature = "equivalence"))]
#[test]
fn omitted_analyzer_has_no_tool_or_cli_authority() {
    let f = Fixture::new();
    assert!(!parse(f.run("capabilities", false, ""))
        .to_string()
        .contains("equivalence"));
    let out = f.run("equivalence", false, r#"{"before":true,"after":true}"#);
    assert!(!out.status.success() && out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown_tool"));
}
