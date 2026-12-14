use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    time::Duration,
};

const API: &str = include_str!("../../../docs/openapi.json");
struct Call {
    method: String,
    path: String,
    schema: Value,
    name: String,
}

fn operations() -> Vec<Call> {
    let doc: Value = serde_json::from_str(API).expect("embedded OpenAPI");
    let mut calls = Vec::new();
    for (path, methods) in doc["paths"].as_object().unwrap() {
        if !path.starts_with("/api/") {
            continue;
        }
        for (method, op) in methods.as_object().unwrap() {
            let mut schema = op["requestBody"]["content"]["application/json"]["schema"].clone();
            if schema.is_null() {
                schema = json!({"type":"object","properties":{},"required":[],"additionalProperties":false});
            }
            for param in op["parameters"].as_array().unwrap() {
                let name = param["name"].as_str().unwrap();
                schema["properties"][name] = param["schema"].clone();
                schema["required"].as_array_mut().unwrap().push(json!(name));
            }
            calls.push(Call {
                method: method.clone(),
                path: path.clone(),
                schema,
                name: op["operationId"].as_str().unwrap().into(),
            });
        }
    }
    calls
}
fn safe_tool(name: &str) -> bool {
    !matches!(name, "rotate" | "revoke" | "create_client" | "grant_access")
}
fn call(token: &str, name: &str, mut args: Value) -> Result<Value, &'static str> {
    let op = operations()
        .into_iter()
        .find(|x| x.name == name)
        .ok_or("unknown_operation")?;
    let mut path = op.path;
    let data = args.as_object_mut().ok_or("invalid_input")?;
    if data
        .keys()
        .any(|k| op.schema["properties"].get(k).is_none())
        || op.schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| !data.contains_key(k.as_str().unwrap()))
    {
        return Err("invalid_input");
    }
    for key in ["system_id", "plan_id"] {
        if let Some(value) = data.remove(key) {
            let id = value
                .as_str()
                .filter(|id| {
                    id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
                })
                .ok_or("invalid_input")?;
            path = path.replace(&format!("{{{key}}}"), id);
        }
    }
    let url = format!("http://127.0.0.1:8787{path}");
    let config = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let auth = format!("Bearer {token}");
    let mut response = if op.method == "get" {
        agent.get(&url).header("Authorization", &auth).call()
    } else {
        agent
            .post(&url)
            .header("Authorization", &auth)
            .header("Content-Type", "application/json")
            .send(args.to_string())
    }
    .map_err(|_| "unavailable")?;
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|_| "invalid_response")?;
    serde_json::from_str(&body).map_err(|_| "invalid_response")
}

fn rpc(token: &str, req: &Value) -> Result<Value, (i32, &'static str)> {
    let params = &req["params"];
    match req["method"].as_str().unwrap_or("") {
        "initialize" => Ok(
            json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{},"resources":{}},
            "serverInfo":{"name":"openlastro","version":env!("CARGO_PKG_VERSION")}}),
        ),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(
            json!({"tools":operations().into_iter().filter(|x|safe_tool(&x.name)).map(|x|
            json!({"name":x.name,"description":x.name.replace('_'," "),"inputSchema":x.schema})).collect::<Vec<_>>()}),
        ),
        "tools/call" => {
            let name = params["name"]
                .as_str()
                .filter(|x| safe_tool(x))
                .ok_or((-32602, "Unknown tool"))?;
            let value = call(
                token,
                name,
                params.get("arguments").cloned().unwrap_or(json!({})),
            )
            .unwrap_or_else(|error| json!({"error":error}));
            Ok(
                json!({"isError":value.get("error").is_some(),"content":[{"type":"text","text":value.to_string()}]}),
            )
        }
        "resources/list" => {
            let mut resources = vec![];
            let systems =
                call(token, "list_systems", json!({})).map_err(|_| (-32603, "Unavailable"))?;
            for system in systems["systems"].as_array().into_iter().flatten() {
                if let Some(id) = system["id"].as_str() {
                    resources.push(json!({"name":system["name"],"uri":format!("openlastro://systems/{id}"),"mimeType":"application/json"}));
                }
            }
            Ok(json!({"resources":resources}))
        }
        "resources/read" => {
            let uri = params["uri"].as_str().ok_or((-32602, "Invalid URI"))?;
            let id = uri
                .strip_prefix("openlastro://systems/")
                .ok_or((-32002, "Not found"))?;
            let value = call(token, "describe_schema", json!({"system_id":id}))
                .map_err(|_| (-32002, "Not found"))?;
            if value.get("error").is_some() {
                return Err((-32002, "Not found"));
            }
            Ok(
                json!({"contents":[{"uri":uri,"mimeType":"application/json","text":value.to_string()}]}),
            )
        }
        _ => Err((-32601, "Method not found")),
    }
}

pub fn run(args: &[String]) -> Result<(), &'static str> {
    let token = std::env::var("OL_TOKEN").map_err(|_| "Missing OL_TOKEN")?;
    match args {
        [command, name] if command == "call" => {
            let input: Value =
                serde_json::from_reader(io::stdin().lock()).map_err(|_| "Invalid JSON")?;
            let result = call(&token, name, input)?;
            println!("{result}");
            if result.get("error").is_some() {
                return Err("Request failed");
            }
        }
        [command] if command == "mcp" => {
            if std::env::vars_os().any(|(k, _)| {
                let k = k.to_string_lossy().to_ascii_uppercase();
                k.starts_with("OL_DEST_")
                    || k.starts_with("OL_DATA_")
                    || k.starts_with("PG")
                    || matches!(
                        k.as_str(),
                        "OL_RUNTIME_URL" | "OL_BOOTSTRAP_URL" | "OL_TEST_URL" | "DATABASE_URL"
                    )
            }) {
                return Err("Use a clean client environment");
            }
            for line in io::stdin().lock().lines() {
                let line = line.map_err(|_| "Input unavailable")?;
                let reply = match serde_json::from_str::<Value>(&line) {
                    Err(_) => {
                        json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})
                    }
                    Ok(req) if req["jsonrpc"] != "2.0" || !req["method"].is_string() => {
                        json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Invalid request"}})
                    }
                    Ok(req) if req.get("id").is_none() => continue,
                    Ok(req) => match rpc(&token, &req) {
                        Ok(result) => json!({"jsonrpc":"2.0","id":req["id"],"result":result}),
                        Err((code, message)) => {
                            json!({"jsonrpc":"2.0","id":req["id"],"error":{"code":code,"message":message}})
                        }
                    },
                };
                println!("{reply}");
                io::stdout().flush().map_err(|_| "Output unavailable")?;
            }
        }
        _ => return Err("Expected call OPERATION or mcp"),
    }
    Ok(())
}

#[test]
fn routes_are_unique_and_secrets_stay_out_of_tools() {
    let calls = operations();
    let names = calls
        .iter()
        .map(|c| &c.name)
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(names.len(), calls.len());
    assert!(!safe_tool("create_client") && !safe_tool("rotate"));
    assert_eq!(
        call("", "describe_system", json!({"system_id":"../me"})),
        Err("invalid_input")
    );
}
