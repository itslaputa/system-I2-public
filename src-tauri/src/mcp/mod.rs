use crate::import::{parse_batch, DevImportRuntime};
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};

mod operations;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Access {
    ReadOnly,
    ReadWrite,
}

fn server_name() -> &'static str {
    if cfg!(debug_assertions) {
        "system-i2-dev"
    } else {
        "system-i2"
    }
}

#[tauri::command]
pub fn mcp_connection_info() -> Result<Value, String> {
    let path = std::env::current_exe().map_err(|error| error.to_string())?;
    let command = path.to_str().ok_or("Путь к приложению не является UTF-8")?;
    let runtime = DevImportRuntime::open()?;
    let mut info = json!({"command":command,"name":server_name(),"runtimeId":runtime.runtime_id()});
    if cfg!(debug_assertions) {
        if let Ok(path) = std::env::var("SYSTEM_I2_DEV_CONFIG_PATH") {
            if !path.is_empty() {
                info["configOverride"] = json!(path);
            }
        }
    }
    Ok(info)
}

fn read_tool(name: &str) -> bool {
    matches!(
        name,
        "i2_get_status"
            | "i2_list_records"
            | "i2_list_catalog"
            | "i2_get_totals"
            | "i2_import_status"
            | "i2_planning_read"
    )
}

const PROTOCOL: &str = "2025-11-25";

fn tools(access: Access) -> Value {
    let mut batch: Value =
        serde_json::from_str(include_str!("batch_schema.json")).expect("valid schema");
    let definitions = batch
        .as_object_mut()
        .and_then(|object| object.remove("$defs"))
        .expect("batch schema definitions");
    let batch_input = json!({"type":"object","properties":{"batch":batch},"required":["batch"],"additionalProperties":false,"$defs":definitions});
    let mut commit_input = batch_input.clone();
    commit_input["properties"]["planToken"] = json!({"type":"string","minLength":1});
    commit_input["required"] = json!(["batch", "planToken"]);
    let receipt = json!({"type":"object","properties":{
        "batchId":{"type":"string"},"committedAt":{"type":"string"},
        "createdCount":{"type":"integer","minimum":0},"createdMinutes":{"type":"integer","minimum":0},
        "rows":{"type":"array","items":{"type":"object","properties":{
            "clientRowId":{"type":"string"},"status":{"enum":["created","alreadyImported","linkedExisting"]},
            "taskId":{"type":"string"}},"required":["clientRowId","status","taskId"]}}
    },"required":["batchId","committedAt","createdCount","createdMinutes","rows"]});
    let preview = json!({"type":"object","properties":{
        "readyToCommit":{"type":"boolean"},"planToken":{"type":["string","null"]},
        "counts":{"type":"object","properties":{
            "ready":{"type":"integer"},"alreadyImported":{"type":"integer"},
            "linkExisting":{"type":"integer"},"blocked":{"type":"integer"}},
            "required":["ready","alreadyImported","linkExisting","blocked"]},
        "days":{"type":"array","items":{"type":"object","properties":{
            "taskDate":{"type":"string","format":"date"},"existingMinutes":{"type":"integer"},
            "newMinutes":{"type":"integer"},"remainingMinutes":{"type":"integer"},
            "limitExceeded":{"type":"boolean"}},
            "required":["taskDate","existingMinutes","newMinutes","remainingMinutes","limitExceeded"]}},
        "rows":{"type":"array","items":{"type":"object","properties":{
            "clientRowId":{"type":"string"},"status":{"enum":["ready","alreadyImported","linkExisting","blocked"]},
            "taskId":{"type":["string","null"]},"candidateTaskIds":{"type":"array","items":{"type":"string"}},
            "issues":{"type":"array","items":{"type":"object","properties":{
                "code":{"type":"string"},"message":{"type":"string"}},"required":["code","message"]}}},
            "required":["clientRowId","status","taskId","candidateTaskIds","issues"]}}
    },"required":["readyToCommit","planToken","counts","days","rows"]});
    let status_output = json!({"type":"object","oneOf":[receipt.clone(),{
        "type":"object","properties":{"batchId":{"type":"string"},"status":{"const":"notFound"}},
        "required":["batchId","status"]}]});
    let record = json!({"type":"object","properties":{
        "taskId":{"type":"string"},"taskDate":{"type":"string","format":"date"},
        "createdAt":{"type":["string","null"],"format":"date-time"},
        "durationMinutes":{"type":"integer"},"categoryId":{"type":"string"},"categoryLabel":{"type":"string"},
        "projectId":{"type":["string","null"]},"projectLabel":{"type":["string","null"]},
        "projectTypeId":{"type":["string","null"]},"projectTypeLabel":{"type":["string","null"]},
        "actionId":{"type":["string","null"]},"actionLabel":{"type":["string","null"]},
        "recordedAtCapture":{"type":["boolean","null"]},"note":{"type":["string","null"]},
        "goalIds":{"type":"array","items":{"type":"string"}},"isProjectClosingTask":{"type":"boolean"},
        "relationship":{"anyOf":[{"type":"null"},{"type":"object","properties":{
            "interactionTypeId":{"type":"string"},"personIds":{"type":"array","items":{"type":"string"}}},
            "required":["interactionTypeId","personIds"]}]},
        "sourceRefs":{"type":"array","items":{"type":"object","properties":{
            "provider":{"type":"string"},"scope":{"type":"string"},"eventId":{"type":"string"}},
            "required":["provider","scope","eventId"]}}
    },"required":["taskId","goalIds","isProjectClosingTask","taskDate","durationMinutes","categoryId","categoryLabel","projectId","projectLabel", "projectTypeId","projectTypeLabel","actionId","actionLabel","recordedAtCapture","note","relationship","sourceRefs"]});
    let catalog_item = json!({"type":"object","properties":{
        "id":{"type":"string"},"label":{"type":"string"},"name":{"type":"string"},
        "parentId":{"type":["string","null"]},"path":{"type":"array","items":{"type":"string"}},
        "archived":{"type":"boolean"},"captureKind":{"enum":["standard","routine","relationship"]},
        "allowedCategoryIds":{"type":"array","items":{"type":"string"}},"projectTypeId":{"type":["string","null"]},
        "closed":{"type":"boolean"},"note":{"type":["string","null"]},"relationshipLabel":{"type":["string","null"]}},
        "required":["id"],"anyOf":[
            {"required":["label","parentId","path","archived","captureKind"]},
            {"required":["label","allowedCategoryIds","projectTypeId","closed"]},
            {"required":["label","archived"]},
            {"required":["name","relationshipLabel","archived"]}]});
    let mut list = json!([
        {"name":"i2_get_status","description":"Узнать текущий профиль, базу, часовой пояс и ограничения.",
         "inputSchema":{"type":"object","properties":{},"additionalProperties":false},
         "outputSchema":{"type":"object","properties":{
             "readOnly":{"type":"boolean"},"apiVersion":{"const":1},"profile":{"enum":["dev","release"]},"runtimeId":{"type":"string"},
             "timeZone":{"type":"string"},"today":{"type":"string","format":"date"},
             "catalogRevision":{"type":"string"},"limits":{"type":"object","properties":{
                 "maxBatchRows":{"type":"integer"},"maxBatchBytes":{"type":"integer"},
                 "maxReadDays":{"type":"integer"},"maxPageSize":{"type":"integer"},"maxDailyMinutes":{"type":"integer"}},
                 "required":["maxBatchRows","maxBatchBytes","maxReadDays","maxPageSize","maxDailyMinutes"]}
         },"required":["readOnly","apiVersion","profile","runtimeId","timeZone","today","catalogRevision","limits"]}},
        {"name":"i2_list_records","description":"Получить записи журнала за период с фильтрами.",
         "inputSchema":{"type":"object","properties":{
             "fromDate":{"type":"string","format":"date"},"toDate":{"type":"string","format":"date"},
             "categoryId":{"type":"string"},"projectId":{"type":"string"},"projectTypeId":{"type":"string"},
             "actionId":{"type":"string"},"query":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":200},
             "cursor":{"type":"string"}
         },"required":["fromDate","toDate"],"additionalProperties":false},
         "outputSchema":{"type":"object","properties":{
             "items":{"type":"array","items":record},"nextCursor":{"type":["string","null"]}
         },"required":["items","nextCursor"]}},
        {"name":"i2_list_catalog","description":"Получить справочники категорий, проектов, действий и людей.",
         "inputSchema":{"type":"object","properties":{
             "kind":{"enum":["categories","projects","projectTypes","actions","people","interactionTypes"]},
             "query":{"type":"string"},"categoryId":{"type":"string"},"projectTypeId":{"type":"string"},
             "includeArchived":{"type":"boolean"},"limit":{"type":"integer","minimum":1,"maximum":200},
             "cursor":{"type":"string"}
         },"required":["kind"],"additionalProperties":false},
         "outputSchema":{"type":"object","properties":{
             "items":{"type":"array","items":catalog_item},
             "nextCursor":{"type":["string","null"]},"catalogRevision":{"type":"string"}
         },"required":["items","nextCursor","catalogRevision"]}},
        {"name":"i2_get_totals","description":"Получить итоги времени и группировку за период.",
         "inputSchema":{"type":"object","properties":{
             "fromDate":{"type":"string","format":"date"},"toDate":{"type":"string","format":"date"},
             "categoryId":{"type":"string"},"projectId":{"type":"string"},
             "projectTypeId":{"type":"string"},"actionId":{"type":"string"},
             "groupBy":{"enum":["day","category","project","projectType","action"]}
         },"required":["fromDate","toDate"],"additionalProperties":false},
         "outputSchema":{"type":"object","properties":{
             "totalMinutes":{"type":"integer"},"recordCount":{"type":"integer"},
             "groups":{"type":"array","items":{"type":"object","properties":{
                 "key":{"type":["string","null"]},"label":{"type":"string"},
                 "totalMinutes":{"type":"integer"},"recordCount":{"type":"integer"}
             },"required":["key","label","totalMinutes","recordCount"]}}
         },"required":["totalMinutes","recordCount","groups"]}},
        {"name":"i2_import_preview","description":"Проверить пакет записей перед сохранением.",
         "inputSchema":batch_input,"outputSchema":preview},
        {"name":"i2_import_commit","description":"Сохранить проверенный пакет целиком.",
         "inputSchema":commit_input,"outputSchema":receipt},
        {"name":"i2_import_status","description":"Получить квитанцию сохранённого пакета.",
         "inputSchema":{"type":"object","properties":{"batchId":{"type":"string","minLength":1}},
         "required":["batchId"],"additionalProperties":false},"outputSchema":status_output},
    ]);
    let tools = list.as_array_mut().unwrap();
    let writable = access == Access::ReadWrite;
    tools.retain(|tool| writable || read_tool(tool["name"].as_str().unwrap()));
    operations::append(tools, writable);
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        let read = read_tool(name) || !writable || name == "i2_import_preview";
        tool["annotations"] =
            json!({"readOnlyHint":read, "destructiveHint":!read, "openWorldHint":false});
    }
    json!({"tools":list})
}

fn call(
    runtime: &DevImportRuntime,
    access: Access,
    name: &str,
    arguments: &Value,
) -> Result<Value, String> {
    if access == Access::ReadOnly
        && !read_tool(name)
        && !(name == "i2_manage"
            && operations::READ
                .iter()
                .any(|(op, _)| Some(*op) == arguments["operation"].as_str()))
    {
        return Err("READ_ONLY: this connection does not allow changes".into());
    }
    let object = arguments
        .as_object()
        .ok_or("INVALID_INPUT: arguments must be an object")?;
    match name {
        "i2_manage" | "i2_planning_read" | "i2_planning_write" => {
            if object.len() != 2 {
                return Err("INVALID_INPUT: expected operation and input".into());
            }
            let operation = object
                .get("operation")
                .and_then(Value::as_str)
                .ok_or("INVALID_INPUT: operation is required")?;
            let input = object
                .get("input")
                .filter(|v| v.is_object())
                .ok_or("INVALID_INPUT: input must be an object")?;
            match name {
                "i2_manage" => crate::import::manage(runtime, operation, input),
                "i2_planning_read" => crate::import::planning_read(runtime, operation, input),
                _ => crate::import::planning_write(runtime, operation, input),
            }
        }
        "i2_get_status" => {
            if !object.is_empty() {
                return Err("INVALID_INPUT: unexpected arguments".into());
            }
            let mut info = runtime.info()?;
            info["readOnly"] = json!(access == Access::ReadOnly);
            Ok(info)
        }
        "i2_list_records" => {
            let input = serde_json::from_value(arguments.clone())
                .map_err(|error| format!("INVALID_INPUT: {error}"))?;
            runtime.records(input)
        }
        "i2_list_catalog" => {
            let input = serde_json::from_value(arguments.clone())
                .map_err(|error| format!("INVALID_INPUT: {error}"))?;
            runtime.catalog(input)
        }
        "i2_get_totals" => {
            let input = serde_json::from_value(arguments.clone())
                .map_err(|error| format!("INVALID_INPUT: {error}"))?;
            runtime.totals(input)
        }
        "i2_import_preview" | "i2_import_commit" => {
            let expected = if name == "i2_import_commit" { 2 } else { 1 };
            if object.len() != expected {
                return Err("INVALID_INPUT: unexpected arguments".into());
            }
            let batch = object
                .get("batch")
                .ok_or("INVALID_INPUT: batch is required")?;
            let batch = parse_batch(&serde_json::to_vec(batch).map_err(|e| e.to_string())?)
                .map_err(|e| format!("INVALID_INPUT: {e}"))?;
            if name == "i2_import_preview" {
                serde_json::to_value(runtime.preview(&batch)?).map_err(|e| e.to_string())
            } else {
                let token = object
                    .get("planToken")
                    .and_then(Value::as_str)
                    .filter(|token| !token.is_empty())
                    .ok_or("INVALID_INPUT: planToken is required")?;
                serde_json::to_value(runtime.commit(&batch, token)?).map_err(|e| e.to_string())
            }
        }
        "i2_import_status" => {
            if object.len() != 1 {
                return Err("INVALID_INPUT: unexpected arguments".into());
            }
            let id = object
                .get("batchId")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .ok_or("INVALID_INPUT: batchId is required")?;
            match runtime.status(id)? {
                Some(receipt) => serde_json::to_value(receipt).map_err(|e| e.to_string()),
                None => Ok(json!({"batchId":id,"status":"notFound"})),
            }
        }
        _ => Err("INVALID_INPUT: unknown tool".into()),
    }
}

pub fn serve(access: Access) -> Result<(), String> {
    let runtime = DevImportRuntime::open()?;
    let catalog = tools(access);
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    let mut initialized = false;
    const MAX_FRAME: u64 = 2 * 1024 * 1024;
    let mut reader = stdin.lock();
    let mut frame = Vec::new();
    loop {
        frame.clear();
        let count = reader
            .by_ref()
            .take(MAX_FRAME + 1)
            .read_until(b'\n', &mut frame)
            .map_err(|error| format!("failed to read protocol input: {error}"))?;
        if count == 0 {
            break;
        }
        if count as u64 > MAX_FRAME {
            if !frame.ends_with(b"\n") {
                reader.skip_until(b'\n').map_err(|e| e.to_string())?;
            }
            writeln!(stdout, "{}", json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Request exceeds 2 MiB"}})).map_err(|e| e.to_string())?;
            stdout.flush().map_err(|e| e.to_string())?;
            continue;
        }
        let parsed: Value = match serde_json::from_slice(&frame) {
            Ok(value) => value,
            Err(_) => {
                writeln!(stdout, "{}", json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})).map_err(|e| e.to_string())?;
                stdout.flush().map_err(|e| e.to_string())?;
                continue;
            }
        };
        let Some(id) = parsed.get("id").cloned() else {
            continue;
        };
        let method = parsed.get("method").and_then(Value::as_str).unwrap_or("");
        let response = if parsed.get("jsonrpc") != Some(&json!("2.0")) {
            json!({"jsonrpc":"2.0","id":id,"error":{"code":-32600,"message":"Invalid Request"}})
        } else if method == "initialize" && !initialized {
            let requested = parsed
                .pointer("/params/protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(PROTOCOL);
            let version = match requested {
                "2025-03-26" | "2025-06-18" | PROTOCOL => requested,
                _ => PROTOCOL,
            };
            initialized = true;
            json!({"jsonrpc":"2.0","id":id,"result":{"protocolVersion":version,"capabilities":{"tools":{}},"serverInfo":{"name":server_name(),"version":env!("CARGO_PKG_VERSION")}}})
        } else if !initialized {
            json!({"jsonrpc":"2.0","id":id,"error":{"code":-32002,"message":"Server not initialized"}})
        } else {
            match method {
                "ping" => json!({"jsonrpc":"2.0","id":id,"result":{}}),
                "tools/list" => json!({"jsonrpc":"2.0","id":id,"result":catalog}),
                "tools/call" => {
                    let name = parsed
                        .pointer("/params/name")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let args = parsed
                        .pointer("/params/arguments")
                        .cloned()
                        .unwrap_or(json!({}));
                    match call(&runtime, access, name, &args) {
                        Ok(value) => {
                            // MCP structuredContent is always an object, including list results.
                            let value = if value.is_array() {
                                json!({"items":value})
                            } else {
                                value
                            };
                            json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":value.to_string()}],"structuredContent":value}})
                        }
                        Err(message) => {
                            let code = [
                                "READ_ONLY",
                                "STALE_REVISION",
                                "STALE_LINKS",
                                "PREVIEW_STALE",
                                "REPORT_LOCKED",
                                "NOT_FOUND",
                                "RUNTIME_UNAVAILABLE",
                                "INVALID_INPUT",
                                "INVALID_DATE",
                                "PLAN_STALE",
                                "BATCH_ID_REUSED",
                                "REQUEST_ID_REUSED",
                                "DATABASE_BUSY",
                            ]
                            .iter()
                            .find(|code| message.starts_with(**code))
                            .copied()
                            .unwrap_or("OPERATION_FAILED");
                            let error = json!({"code":code,"message":message,"retryable":code=="DATABASE_BUSY"});
                            json!({"jsonrpc":"2.0","id":id,"result":{"content":[{"type":"text","text":error.to_string()}],"structuredContent":error,"isError":true}})
                        }
                    }
                }
                _ => {
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}})
                }
            }
        };
        writeln!(stdout, "{response}").map_err(|e| e.to_string())?;
        stdout.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}
