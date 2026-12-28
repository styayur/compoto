use compoto_core::{
    agent::{self, Session},
    migration,
};
use serde_json::{json, Value};
use std::{
    io::{self, Read},
    path::Path,
    process::ExitCode,
};

fn run(args: &[String]) -> Result<Option<Value>, &'static str> {
    if let [cmd, source, target, flag] = args {
        if cmd == "migrate-dsw" && flag == "--allow-write" {
            migration::migrate(Path::new(source), Path::new(target))
                .map_err(|_| "migration_failed")?;
            return Ok(Some(
                json!({"database":"workspace.db","backup":"dsw-backup.db"}),
            ));
        }
    }
    let [cmd, file, root, rest @ ..] = args else {
        return Err("usage");
    };
    let grant = match rest {
        [] => false,
        [flag] if flag == "--allow-note" => true,
        _ => return Err("usage"),
    };
    let mut session = Session::open(Path::new(file), Path::new(root), grant)?;
    match cmd.as_str() {
        "capabilities" => Ok(Some(session.capabilities())),
        "mcp" => {
            agent::serve(&mut session, io::stdin().lock(), io::stdout().lock())
                .map_err(|_| "transport_failed")?;
            Ok(None)
        }
        "findings" | "identity" | "continuity" | "evidence" | "equivalence" | "add_note" => {
            let mut bytes = Vec::new();
            io::stdin()
                .take(16_385)
                .read_to_end(&mut bytes)
                .map_err(|_| "input_failed")?;
            if bytes.len() > 16_384 {
                return Err("request_too_large");
            }
            let args = if bytes.is_empty() {
                json!({})
            } else {
                serde_json::from_slice(&bytes).map_err(|_| "invalid_json")?
            };
            session.call(cmd, args).map(Some)
        }
        _ => Err("usage"),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if matches!(
        args.first().map(String::as_str),
        Some("--help" | "-h") | None
    ) {
        println!("Compoto {}\ncompoto-cli capabilities|findings|identity|continuity|evidence{}|add_note|mcp DATABASE WORKSPACE [--allow-note]\ncompoto-cli migrate-dsw SOURCE_DB FRESH_DIRECTORY --allow-write\nSupply findings, identity, continuity, evidence and add_note arguments as JSON on stdin. MCP uses stdio.{}",env!("CARGO_PKG_VERSION"),if cfg!(feature="equivalence"){"|equivalence"}else{""},if cfg!(feature="equivalence"){" Equivalence accepts a bounded pair of Boolean trees on stdin."}else{""});
        return ExitCode::SUCCESS;
    }
    match run(&args) {
        Ok(Some(value)) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Ok(None) => ExitCode::SUCCESS,
        Err(code) => {
            eprintln!("{}", json!({"error":{"code":code}}));
            ExitCode::FAILURE
        }
    }
}
