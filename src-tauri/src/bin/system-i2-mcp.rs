use serde_json::{json, Value};
use std::{
    env, fs,
    io::{self, Read},
    process,
};
use system_i2_lib::import::{parse_batch, DevImportRuntime};
use system_i2_lib::mcp::{self, Access};

fn read_file(path: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    if path == "-" {
        io::stdin()
            .take(1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
    } else {
        fs::File::open(path)
            .map_err(|e| format!("cannot open input file: {e}"))?
            .take(1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
    }
    if bytes.len() > 1024 * 1024 {
        return Err("INVALID_INPUT: input exceeds 1 MiB".into());
    }
    Ok(bytes)
}

fn option<'a>(args: &'a [String], name: &str) -> Result<&'a str, String> {
    let indexes: Vec<_> = args
        .iter()
        .enumerate()
        .filter(|(_, arg)| arg.as_str() == name)
        .collect();
    if indexes.len() != 1 {
        return Err(format!("INVALID_INPUT: provide {name} once"));
    }
    args.get(indexes[0].0 + 1)
        .filter(|value| !value.starts_with("--"))
        .map(String::as_str)
        .ok_or_else(|| format!("INVALID_INPUT: missing {name} value"))
}

fn read_query(args: &[String], kind: &str) -> Result<Value, String> {
    let mut query = serde_json::Map::new();
    let mut index = 0;
    while index < args.len() {
        let key = match args[index].as_str() {
            "--kind" if kind == "catalog" => "kind",
            "--query" if kind == "catalog" => "query",
            "--include-archived" if kind == "catalog" => {
                if query
                    .insert("includeArchived".into(), json!(true))
                    .is_some()
                {
                    return Err("INVALID_INPUT: duplicate --include-archived".into());
                }
                index += 1;
                continue;
            }
            "--from" if kind != "catalog" => "fromDate",
            "--to" if kind != "catalog" => "toDate",
            "--category-id" => "categoryId",
            "--project-id" if kind != "catalog" => "projectId",
            "--project-type-id" => "projectTypeId",
            "--action-id" if kind != "catalog" => "actionId",
            "--group-by" if kind == "totals" => "groupBy",
            "--limit" if kind != "totals" => "limit",
            "--cursor" if kind != "totals" => "cursor",
            _ => return Err(format!("INVALID_INPUT: unknown option {}", args[index])),
        };
        let value = args
            .get(index + 1)
            .filter(|value| !value.starts_with("--"))
            .ok_or_else(|| format!("INVALID_INPUT: missing value for {}", args[index]))?;
        let value = if key == "limit" {
            json!(value
                .parse::<usize>()
                .map_err(|_| "INVALID_INPUT: invalid limit")?)
        } else {
            json!(value)
        };
        if query.insert(key.to_string(), value).is_some() {
            return Err(format!("INVALID_INPUT: duplicate option {}", args[index]));
        }
        index += 2;
    }
    Ok(Value::Object(query))
}

fn run(args: &[String]) -> Result<(Value, i32), String> {
    if let Some((command, rest)) = args.split_first() {
        match command.as_str() {
            "catalog" | "records" | "totals" => {
                let query = read_query(rest, command)?;
                let runtime = DevImportRuntime::open()?;
                let output = match command.as_str() {
                    "catalog" => runtime.catalog(
                        serde_json::from_value(query)
                            .map_err(|error| format!("INVALID_INPUT: {error}"))?,
                    )?,
                    "records" => runtime.records(
                        serde_json::from_value(query)
                            .map_err(|error| format!("INVALID_INPUT: {error}"))?,
                    )?,
                    "totals" => runtime.totals(
                        serde_json::from_value(query)
                            .map_err(|error| format!("INVALID_INPUT: {error}"))?,
                    )?,
                    _ => unreachable!(),
                };
                return Ok((output, 0));
            }
            "status" if rest.is_empty() => return Ok((DevImportRuntime::open()?.info()?, 0)),
            _ => {}
        }
    }
    let [command, subcommand, rest @ ..] = args else {
        return Err("INVALID_INPUT: expected import preview, commit, or status".into());
    };
    if command != "import" {
        return Err("INVALID_INPUT: unknown command".into());
    }
    match subcommand.as_str() {
        "preview" => {
            if rest.len() != 2 {
                return Err("INVALID_INPUT: expected --file".into());
            }
            let batch = parse_batch(&read_file(option(rest, "--file")?)?)
                .map_err(|error| format!("INVALID_INPUT: {error}"))?;
            let runtime = DevImportRuntime::open()?;
            let plan = runtime.preview(&batch)?;
            let exit = if plan.ready_to_commit { 0 } else { 2 };
            Ok((serde_json::to_value(plan).map_err(|e| e.to_string())?, exit))
        }
        "commit" => {
            if rest.len() != 4 {
                return Err("INVALID_INPUT: expected --file and --preview".into());
            }
            let batch = parse_batch(&read_file(option(rest, "--file")?)?)
                .map_err(|error| format!("INVALID_INPUT: {error}"))?;
            let preview: Value = serde_json::from_slice(&read_file(option(rest, "--preview")?)?)
                .map_err(|_| "INVALID_INPUT: invalid preview JSON")?;
            let token = preview
                .get("planToken")
                .and_then(Value::as_str)
                .ok_or("INVALID_INPUT: preview has no planToken")?;
            let receipt = DevImportRuntime::open()?.commit(&batch, token)?;
            Ok((serde_json::to_value(receipt).map_err(|e| e.to_string())?, 0))
        }
        "status" => {
            if rest.len() != 2 {
                return Err("INVALID_INPUT: expected --batch-id".into());
            }
            let id = option(rest, "--batch-id")?;
            let result = DevImportRuntime::open()?.status(id)?;
            Ok((
                match result {
                    Some(receipt) => serde_json::to_value(receipt).map_err(|e| e.to_string())?,
                    None => json!({"batchId":id,"status":"notFound"}),
                },
                0,
            ))
        }
        _ => Err("INVALID_INPUT: unknown import command".into()),
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let current_profile = if cfg!(debug_assertions) {
        "dev"
    } else {
        "release"
    };
    if args == ["serve"] || args == ["serve", "--profile", current_profile] {
        if let Err(error) = mcp::serve(Access::ReadWrite) {
            eprintln!("{error}");
            process::exit(1);
        }
        return;
    }
    let (output, code) = match run(&args) {
        Ok(result) => result,
        Err(message) => {
            let code = [
                "INVALID_INPUT",
                "INVALID_DATE",
                "PLAN_STALE",
                "BATCH_ID_REUSED",
                "DATABASE_BUSY",
            ]
            .iter()
            .find(|code| message.starts_with(**code))
            .copied()
            .unwrap_or("RUNTIME_UNAVAILABLE");
            let exit = if code == "RUNTIME_UNAVAILABLE" { 1 } else { 2 };
            (
                json!({"code":code,"message":message,"retryable":code == "DATABASE_BUSY"}),
                exit,
            )
        }
    };
    println!("{}", output);
    if code != 0 {
        process::exit(code);
    }
}
