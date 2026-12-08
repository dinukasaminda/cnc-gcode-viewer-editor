//! JSON-RPC 2.0 message handling for the MCP stdio transport.
use crate::tools;
use crate::workspace::Workspace;
use serde_json::{json, Value};

/// Protocol revisions this server speaks, newest first.
pub const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
/// Longest accepted message line.
pub const MAX_MESSAGE_BYTES: usize = 4 * 1024 * 1024;

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

const INSTRUCTIONS: &str = "Dhorix Print Optimizer tools. Paths are relative to the \
workspace folder; outputs must be new paths (nothing is overwritten). Robot results are \
quasi-static simulations, mesh numbers are geometric proxies: neither is a measured or \
slicer result. To edit robot parts in Blender: dpo_robot_export_parts, run \
blender_import.py in Blender (dpo_robot_blender_script returns it), edit, run \
blender_export.py, then dpo_robot_import_parts into a new folder.";

pub struct Server {
    workspace: Workspace,
}

fn response(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

impl Server {
    pub fn new(workspace: Workspace) -> Self {
        Self { workspace }
    }

    pub fn workspace(&self) -> &Workspace {
        &self.workspace
    }

    /// Handles one message line; returns the reply line, if any.
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        if line.len() > MAX_MESSAGE_BYTES {
            return Some(error(Value::Null, INVALID_REQUEST, "message too large").to_string());
        }
        let reply = match serde_json::from_str::<Value>(line) {
            Ok(message) => self.handle(message),
            Err(_) => Some(error(Value::Null, PARSE_ERROR, "invalid JSON")),
        };
        reply.map(|value| value.to_string())
    }

    fn handle(&mut self, message: Value) -> Option<Value> {
        let Value::Object(map) = message else {
            return Some(error(
                Value::Null,
                INVALID_REQUEST,
                "expected one JSON-RPC object per line",
            ));
        };
        let id = map.get("id").cloned();
        let method = map.get("method").and_then(Value::as_str);
        let valid_id = matches!(id, None | Some(Value::String(_) | Value::Number(_)));
        let (Some(method), true, Some("2.0")) =
            (method, valid_id, map.get("jsonrpc").and_then(Value::as_str))
        else {
            // A reply from the client, or a malformed request.
            return match (id, map.contains_key("result") || map.contains_key("error")) {
                (_, true) => None,
                (id, false) => Some(error(
                    id.unwrap_or(Value::Null),
                    INVALID_REQUEST,
                    "invalid request",
                )),
            };
        };
        let params = map.get("params").cloned().unwrap_or(json!({}));
        // Notifications (no id) never get a reply.
        let id = id?;
        Some(match method {
            "initialize" => response(id, self.initialize(&params)),
            "ping" => response(id, json!({})),
            "tools/list" => response(id, json!({"tools": tools::catalog()})),
            "tools/call" => match self.call(&params) {
                Ok(result) => response(id, result),
                Err(message) => error(id, INVALID_PARAMS, &message),
            },
            _ => error(id, METHOD_NOT_FOUND, "method not found"),
        })
    }

    fn initialize(&self, params: &Value) -> Value {
        let requested = params.get("protocolVersion").and_then(Value::as_str);
        let version = PROTOCOL_VERSIONS
            .iter()
            .find(|v| Some(**v) == requested)
            .unwrap_or(&PROTOCOL_VERSIONS[0]);
        json!({
            "protocolVersion": version,
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {
                "name": "dhorix-print-optimizer",
                "title": "Dhorix Print Optimizer",
                "version": env!("CARGO_PKG_VERSION"),
            },
            "instructions": INSTRUCTIONS,
        })
    }

    fn call(&mut self, params: &Value) -> Result<Value, String> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or("tools/call needs a tool name")?;
        let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
        if !arguments.is_object() {
            return Err("tool arguments must be an object".into());
        }
        if !tools::catalog().iter().any(|t| t["name"] == name) {
            return Err(format!("unknown tool {name}"));
        }
        let outcome = tools::call(&self.workspace, name, &arguments);
        let (structured, is_error) = match outcome {
            Ok(result) => (tools::envelope(name, result), false),
            Err(e) => (
                json!({"ok": false, "error": {"class": e.class(), "message": e.to_string()}}),
                true,
            ),
        };
        let text = serde_json::to_string_pretty(&structured).unwrap_or_default();
        Ok(json!({
            "content": [{"type": "text", "text": text}],
            "structuredContent": structured,
            "isError": is_error,
        }))
    }
}
