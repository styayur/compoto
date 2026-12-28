//! CLI and MCP share a single scoped API. Only the operator selects a database,
//! workspace and permissions. Tool arguments never contain filesystem paths.
use crate::secret_redaction::SecretRedactor;
use rusqlite::{params, Connection, OpenFlags};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

const INPUT: usize = 16_384;
const PAGE: usize = 50;
const PROTOCOL: &str = "2025-06-18";
const INVALID: &str = "invalid_arguments";

type Result<T> = std::result::Result<T, &'static str>;

pub struct Session {
    db: Connection,
    project: String,
    allow_note: bool,
    continuity: crate::continuity::Cache,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Page {
    #[serde(default)]
    cursor: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Note {
    finding_id: String,
    note: String,
}

impl Session {
    pub fn open(file: &Path, workspace: &Path, allow_note: bool) -> Result<Self> {
        let root = workspace
            .canonicalize()
            .map_err(|_| "workspace_unavailable")?;
        if !root.is_dir() || !file.is_file() {
            return Err("scope_unavailable");
        }
        let flags = if allow_note {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        } else {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        };
        let db = Connection::open_with_flags(file, flags).map_err(|_| "database_unavailable")?;
        db.busy_timeout(Duration::from_millis(250))
            .map_err(|_| "database_unavailable")?;
        db.execute_batch("PRAGMA trusted_schema=OFF;PRAGMA foreign_keys=ON;")
            .map_err(|_| "database_unavailable")?;
        if !allow_note {
            db.execute_batch("PRAGMA query_only=ON;")
                .map_err(|_| "database_unavailable")?;
        }
        let version: i64 = db
            .query_row("SELECT max(version) FROM schema_migrations", [], |r| {
                r.get(0)
            })
            .map_err(|_| "unsupported_schema")?;
        if version != 2 {
            return Err("unsupported_schema");
        }
        let project = db
            .query_row(
                "SELECT id FROM projects WHERE path=?1",
                [root.to_str().ok_or("invalid_path")?],
                |r| r.get(0),
            )
            .map_err(|_| "workspace_not_registered")?;
        Ok(Self {
            db,
            project,
            allow_note,
            continuity: crate::continuity::Cache::default(),
        })
    }

    fn tools(&self) -> Value {
        let mut tools = vec![json!({
            "name":"findings", "description":"Page through recorded observations in the authorized workspace.",
            "annotations":{"readOnlyHint":true},
            "inputSchema":{"type":"object","additionalProperties":false,"properties":{
                "limit":{"type":"integer","minimum":1,"maximum":PAGE},
                "cursor":{"type":"string","pattern":"^[0-9]{1,19}$"}
            }}
        })];
        tools.push(json!({
          "name":"identity","description":"Compare one stored finding with a complete scan in this workspace. Never transfer triage.",
          "annotations":{"readOnlyHint":true},
          "inputSchema":{"type":"object","additionalProperties":false,"required":["findingId","scanRunId"],"properties":{
            "findingId":{"type":"string","minLength":1,"maxLength":128},
            "scanRunId":{"type":"string","minLength":1,"maxLength":128}
          }}
        }));
        tools.push(json!({
          "name":"continuity","description":"Compare recorded evidence in two completed workspace runs. No source reads, scanner runs or changes to triage.",
          "annotations":{"readOnlyHint":true},
          "inputSchema":{"type":"object","additionalProperties":false,"required":["baseScanRunId","scanRunId"],"properties":{
            "baseScanRunId":{"type":"string","minLength":1,"maxLength":128},
            "scanRunId":{"type":"string","minLength":1,"maxLength":128}
          }}
        }));
        tools.push(json!({
            "name":"evidence","description":"Read a saved occurrence, check local evidence and simulate withdrawals. Claims and document metadata are unverified. Never change triage.",
            "annotations":{"readOnlyHint":true},
            "inputSchema":{"type":"object","additionalProperties":false,"required":["findingId"],"properties":{
                "findingId":{"type":"string","minLength":1,"maxLength":128},
                "scanRunId":{"type":"string","minLength":1,"maxLength":128},
                "facts":{"type":"array","maxItems":32,"items":{"type":"object","additionalProperties":false,
                    "required":["id"],"properties":{
                        "id":{"type":"string","pattern":"^u[0-9]{1,6}$"},"subject":{"type":"string"},
                        "revision":{"type":"string"},"digest":{"type":"string"},"scope":{"type":"string"},
                        "producer":{"type":"string","pattern":"^p[0-9]{1,6}$"},
                        "kind":{"enum":["reproduced","target_covered","negative_regression","test","review","proposed_fix","reachability"]},
                        "seen":{"type":"integer","minimum":0},"until":{"type":"integer","minimum":0},
                        "complete":{"type":"boolean"},"requires":{"type":"array","maxItems":31,"items":{"type":"string"}}
                    }}},
                "withdraw":{"type":"array","maxItems":16,"items":{"type":"string"}},
                "documents":{"type":"array","maxItems":8,"items":{"type":"object","required":["format","source","payload"],
                    "properties":{"format":{"enum":["spdx23","cyclonedx16","osv","epss","slsa1"]},"source":{"type":"string"},"payload":{"type":"object"}}}}
            }}
        }));
        #[cfg(feature="equivalence")]
        tools.push(json!({
            "name":"equivalence","description":"Compare two pure Boolean trees under explicit limits. Use JSON booleans or arrays [var,name], [not,x], [and,x,y], [or,x,y] with quoted operators. No source reads or scanner runs. No disposition authority.",
            "annotations":{"readOnlyHint":true},
            "inputSchema":{"type":"object","additionalProperties":false,"required":["before","after"],"properties":{
                "before":{"type":["boolean","array"]},"after":{"type":["boolean","array"]},
                "forbidden":{"type":["boolean","array"]},"steps":{"type":"integer","minimum":0,"maximum":1000000},
                "deadlineMs":{"type":"integer","minimum":0,"maximum":250},
                "checks":{"type":"array","maxItems":32,"items":{"type":"object","additionalProperties":false,"required":["values","expected"],
                    "properties":{"values":{"type":"object","additionalProperties":{"type":"boolean"}},"expected":{"type":"boolean"}}}},
                "context":{"type":"object","additionalProperties":false,"required":["findingId","scanRunId"],"properties":{
                    "findingId":{"type":"string","minLength":1,"maxLength":128},
                    "scanRunId":{"type":"string","minLength":1,"maxLength":128}
                }}
            }}
        }));
        if self.allow_note {
            tools.push(json!({
                "name":"add_note", "description":"Set the first note on one finding identity. Existing notes are protected.",
                "annotations":{"readOnlyHint":false,"destructiveHint":false},
                "inputSchema":{"type":"object","additionalProperties":false,"required":["findingId","note"],"properties":{
                    "findingId":{"type":"string","minLength":1,"maxLength":128},
                    "note":{"type":"string","minLength":1,"maxLength":1024}
                }}
            }));
        }
        json!({"tools":tools})
    }

    pub fn capabilities(&self) -> Value {
        json!({"name":"compoto","version":env!("CARGO_PKG_VERSION"),"protocolVersion":PROTOCOL,
            "irVersion":2,"readOnly":!self.allow_note,"maxInputBytes":INPUT,"maxPageSize":PAGE,
            "maxSqlSteps":2_000_000,"tools":self.tools()["tools"]})
    }

    fn page(&self, args: Page) -> Result<Value> {
        let count = args.limit.unwrap_or(20);
        let cursor = args.cursor.unwrap_or_else(|| "0".into());
        if !(1..=PAGE).contains(&count)
            || cursor.len() > 19
            || !cursor.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(INVALID);
        }
        let after: i64 = cursor.parse().map_err(|_| INVALID)?;
        let mut stmt = self.db.prepare(
            "SELECT f.rowid, f.id, f.identity_id, f.scan_run_id, f.scanner_id, f.rule_id,
                    s.security_ir_version, f.severity, f.status
             FROM findings AS f JOIN scan_runs AS s ON f.scan_run_id=s.id AND s.project_id=f.project_id
             WHERE f.project_id=?1 AND f.rowid>?2 ORDER BY f.rowid LIMIT ?3"
        ).map_err(|_|"query_failed")?;
        let mut rows = stmt
            .query(params![self.project, after, (count + 1) as i64])
            .map_err(|_| "query_failed")?;
        let mut items = Vec::new();
        let mut last = 0i64;
        let mut next = None;
        while let Some(row) = rows.next().map_err(|_| "query_failed")? {
            if items.len() == count {
                next = Some(last.to_string());
                break;
            }
            let field = |col: usize| -> Result<String> {
                let value = row
                    .get_ref(col)
                    .map_err(|_| "invalid_record")?
                    .as_str()
                    .map_err(|_| "invalid_record")?;
                if value.len() > 256 {
                    return Err("field_budget_exceeded");
                }
                Ok(SecretRedactor::redact_text(value))
            };
            last = row.get(0).map_err(|_| "invalid_record")?;
            items.push(json!({"id":field(1)?,"identityId":field(2)?,"scanRunId":field(3)?,
                "scannerId":field(4)?,"ruleId":field(5)?,"sourceIrVersion":row.get::<_,i64>(6).map_err(|_|"invalid_record")?,
                "severity":field(7)?,"status":field(8)?,"evidence":"observed"}));
        }
        Ok(json!({"irVersion":2,"items":items,"nextCursor":next}))
    }

    fn note(&mut self, args: Note) -> Result<Value> {
        if args.note.trim().is_empty()
            || args.note.chars().count() > 1024
            || args.finding_id.is_empty()
            || args.finding_id.chars().count() > 128
        {
            return Err(INVALID);
        }
        let tx = self.db.transaction().map_err(|_| "write_failed")?;
        let note = SecretRedactor::redact_text(&args.note);
        let identity: String = tx
            .query_row(
                "SELECT identity_id FROM findings WHERE project_id=?1 AND id=?2",
                params![self.project, args.finding_id],
                |row| row.get(0),
            )
            .map_err(|_| "not_found")?;
        if tx.execute("UPDATE finding_identities SET note=?1 WHERE project_id=?2 AND id=?3 AND coalesce(note,'')=''
                 AND NOT EXISTS (SELECT 1 FROM findings WHERE identity_id=?3 AND project_id=?2 AND coalesce(triage_note,'')<>'')",
            params![note,self.project,identity]).map_err(|_|"write_failed")? != 1 {
            return Err("note_conflict");
        }
        if tx
            .execute(
                "UPDATE findings SET triage_note=?1 WHERE project_id=?2 AND identity_id=?3",
                params![note, self.project, identity],
            )
            .map_err(|_| "write_failed")?
            == 0
        {
            return Err("write_failed");
        }
        tx.commit().map_err(|_| "write_failed")?;
        Ok(json!({"recorded":true}))
    }

    pub fn call(&mut self, name: &str, args: Value) -> Result<Value> {
        let start = Instant::now();
        let mut remaining = 2000usize;
        self.db
            .progress_handler(
                1000,
                Some(move || {
                    remaining = remaining.saturating_sub(1);
                    remaining == 0 || start.elapsed() >= Duration::from_secs(2)
                }),
            )
            .map_err(|_| "budget_unavailable")?;
        let result = match name {
            "findings" => serde_json::from_value(args)
                .map_err(|_| INVALID)
                .and_then(|a| self.page(a)),
            "identity" => serde_json::from_value(args)
                .map_err(|_| INVALID)
                .and_then(|a| crate::identity::inspect(&self.db, &self.project, a)),
            "continuity" => serde_json::from_value(args)
                .map_err(|_| INVALID)
                .and_then(|a| {
                    crate::continuity::inspect(&self.db, &self.project, a, &mut self.continuity)
                }),
            "evidence" => crate::evidence::inspect(&self.db, &self.project, args),
            #[cfg(feature = "equivalence")]
            "equivalence" => crate::equivalence::inspect(&self.db, &self.project, args),
            "add_note" if self.allow_note => serde_json::from_value(args)
                .map_err(|_| INVALID)
                .and_then(|a| self.note(a)),
            "add_note" => Err("read_only"),
            _ => Err("unknown_tool"),
        };
        self.db
            .progress_handler(0, None::<fn() -> bool>)
            .map_err(|_| "budget_unavailable")?;
        result
    }
}

#[derive(PartialEq)]
enum Phase {
    New,
    Initializing,
    Ready,
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn handle(session: &mut Session, phase: &mut Phase, mut req: Value) -> Option<Value> {
    let Some(method) = req.get("method").and_then(Value::as_str).map(str::to_owned) else {
        return Some(error(Value::Null, -32600, "invalid_request"));
    };
    if req["jsonrpc"] != "2.0" || req.get("params").is_some_and(|v| !v.is_object()) {
        return Some(error(Value::Null, -32600, "invalid_request"));
    }
    let Some(id) = req.get("id").cloned() else {
        if method == "notifications/initialized" && *phase == Phase::Initializing {
            *phase = Phase::Ready;
        }
        return None;
    };
    if !id.is_string() && !id.is_i64() && !id.is_u64() {
        return Some(error(Value::Null, -32600, "invalid_id"));
    }
    let params = req["params"].take();
    let result = match method.as_str() {
        "ping" => json!({}),
        "initialize" if *phase == Phase::New => {
            if !params["protocolVersion"].is_string()
                || !params["capabilities"].is_object()
                || !params["clientInfo"]["name"].is_string()
                || !params["clientInfo"]["version"].is_string()
            {
                return Some(error(id, -32602, INVALID));
            }
            *phase = Phase::Initializing;
            json!({"protocolVersion":PROTOCOL,"capabilities":{"tools":{}},
                "serverInfo":{"name":"compoto","version":env!("CARGO_PKG_VERSION")}})
        }
        _ if *phase != Phase::Ready => return Some(error(id, -32002, "not_initialized")),
        "tools/list" => session.tools(),
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Some(error(id, -32602, INVALID));
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let (content, failed) = match session.call(name, args) {
                Ok(value) => (value, false),
                Err("unknown_tool" | "read_only") => {
                    return Some(error(id, -32602, "tool_unavailable"))
                }
                Err(INVALID) => return Some(error(id, -32602, INVALID)),
                Err(reason) => (json!({"error":reason}), true),
            };
            json!({"isError":failed,"content":[{"type":"text","text":content.to_string()}],"structuredContent":content})
        }
        _ => return Some(error(id, -32601, "method_not_found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

pub fn serve(
    session: &mut Session,
    mut input: impl BufRead,
    mut output: impl Write,
) -> io::Result<()> {
    let mut phase = Phase::New;
    loop {
        let mut line = Vec::new();
        let len = input
            .by_ref()
            .take((INPUT + 1) as u64)
            .read_until(b'\n', &mut line)?;
        if len == 0 {
            break;
        }
        if len > INPUT {
            writeln!(
                output,
                "{}",
                error(Value::Null, -32600, "request_too_large")
            )?;
            output.flush()?;
            break;
        }
        let response = match serde_json::from_slice(&line) {
            Ok(req) => handle(session, &mut phase, req),
            Err(_) => Some(error(Value::Null, -32700, "parse_error")),
        };
        if let Some(value) = response {
            serde_json::to_writer(&mut output, &value)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
    Ok(())
}
