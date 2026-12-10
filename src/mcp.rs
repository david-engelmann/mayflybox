//! Fail-closed, bounded stdio JSON-RPC 2.0 Model Context Protocol server for mayflybox.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use serde_json::{json, Map, Value};

use crate::backend::backend_names;
use crate::inspect::{
    doctor_report, doctor_report_to_value, explain_report_to_value, explain_spec,
    host_supports_namespace_sandbox, inspect_root, root_inspection_to_value,
};
use crate::report::RunSpec;

const MAX_REQUEST_BYTES: usize = 1024 * 1024;
const MAX_JSON_DEPTH: usize = 256;
const PROTOCOL_VERSION: &str = "2024-11-05";

enum BoundLine {
    Eof,
    TooLong,
    Line(String),
}

fn read_bounded_line<R: BufRead>(reader: &mut R) -> io::Result<BoundLine> {
    let mut raw = Vec::new();
    let mut exceeded = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if raw.is_empty() && !exceeded {
                return Ok(BoundLine::Eof);
            }
            break;
        }
        let newline_pos = available.iter().position(|&b| b == b'\n');
        let content_len = newline_pos.unwrap_or(available.len());
        let take_len = newline_pos.map_or(available.len(), |p| p + 1);
        if !exceeded {
            if raw.len() + content_len > MAX_REQUEST_BYTES {
                exceeded = true;
                raw.clear();
            } else {
                raw.extend_from_slice(&available[..content_len]);
            }
        }
        reader.consume(take_len);
        if newline_pos.is_some() {
            break;
        }
    }
    if exceeded || raw.len() > MAX_REQUEST_BYTES {
        return Ok(BoundLine::TooLong);
    }
    match String::from_utf8(raw) {
        Ok(s) => Ok(BoundLine::Line(s)),
        Err(err) => Err(io::Error::new(io::ErrorKind::InvalidData, err)),
    }
}

fn find_duplicate_json_key(raw: &str) -> Result<Option<String>, String> {
    struct Cursor<'a> {
        bytes: &'a [u8],
        pos: usize,
    }

    impl<'a> Cursor<'a> {
        fn skip_ws(&mut self) {
            while let Some(&b) = self.bytes.get(self.pos) {
                if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }

        fn parse_string(&mut self) -> Result<String, String> {
            if self.bytes.get(self.pos) != Some(&b'"') {
                return Err("expected string".to_string());
            }
            let start = self.pos;
            self.pos += 1;
            let mut escaped = false;
            while let Some(&b) = self.bytes.get(self.pos) {
                self.pos += 1;
                if escaped {
                    escaped = false;
                    continue;
                }
                if b == b'\\' {
                    escaped = true;
                } else if b == b'"' {
                    let slice = std::str::from_utf8(&self.bytes[start..self.pos])
                        .map_err(|e| e.to_string())?;
                    return serde_json::from_str::<String>(slice).map_err(|e| e.to_string());
                }
            }
            Err("unterminated string".to_string())
        }

        fn scan_value(&mut self, depth: usize) -> Result<Option<String>, String> {
            if depth > MAX_JSON_DEPTH {
                return Err("JSON nesting depth exceeds 256 levels".to_string());
            }
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(&b'{') => {
                    self.pos += 1;
                    self.skip_ws();
                    let mut seen = BTreeSet::new();
                    if self.bytes.get(self.pos) == Some(&b'}') {
                        self.pos += 1;
                        return Ok(None);
                    }
                    loop {
                        self.skip_ws();
                        let key = self.parse_string()?;
                        if !seen.insert(key.clone()) {
                            return Ok(Some(key));
                        }
                        self.skip_ws();
                        if self.bytes.get(self.pos) != Some(&b':') {
                            return Err("expected ':' after object key".to_string());
                        }
                        self.pos += 1;
                        if let Some(dup) = self.scan_value(depth + 1)? {
                            return Ok(Some(dup));
                        }
                        self.skip_ws();
                        match self.bytes.get(self.pos) {
                            Some(&b',') => self.pos += 1,
                            Some(&b'}') => {
                                self.pos += 1;
                                return Ok(None);
                            }
                            _ => return Err("expected ',' or '}' in object".to_string()),
                        }
                    }
                }
                Some(&b'[') => {
                    self.pos += 1;
                    self.skip_ws();
                    if self.bytes.get(self.pos) == Some(&b']') {
                        self.pos += 1;
                        return Ok(None);
                    }
                    loop {
                        if let Some(dup) = self.scan_value(depth + 1)? {
                            return Ok(Some(dup));
                        }
                        self.skip_ws();
                        match self.bytes.get(self.pos) {
                            Some(&b',') => self.pos += 1,
                            Some(&b']') => {
                                self.pos += 1;
                                return Ok(None);
                            }
                            _ => return Err("expected ',' or ']' in array".to_string()),
                        }
                    }
                }
                Some(&b'"') => {
                    let _ = self.parse_string()?;
                    Ok(None)
                }
                Some(_) => {
                    while let Some(&b) = self.bytes.get(self.pos) {
                        if matches!(b, b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n') {
                            break;
                        }
                        self.pos += 1;
                    }
                    Ok(None)
                }
                None => Err("unexpected end of JSON input".to_string()),
            }
        }
    }

    let mut cur = Cursor {
        bytes: raw.as_bytes(),
        pos: 0,
    };
    let dup = cur.scan_value(0)?;
    cur.skip_ws();
    if dup.is_some() {
        return Ok(dup);
    }
    if cur.pos != cur.bytes.len() {
        return Err("trailing characters after JSON value".to_string());
    }
    Ok(None)
}

fn rpc_result(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    })
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message,
        }
    })
}

fn valid_id(v: &Value) -> bool {
    match v {
        Value::Null | Value::String(_) => true,
        Value::Number(n) => {
            n.as_i64().is_some() || n.as_u64().is_some() || n.as_f64().is_some_and(f64::is_finite)
        }
        _ => false,
    }
}

fn reject_unknown_keys(map: &Map<String, Value>, allowed: &[&str]) -> Result<(), String> {
    let allow: BTreeSet<&str> = allowed.iter().copied().collect();
    for k in map.keys() {
        if !allow.contains(k.as_str()) {
            return Err(format!("unknown argument {k}"));
        }
    }
    Ok(())
}

fn optional_string(map: &Map<String, Value>, key: &str) -> Result<Option<String>, String> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("argument {key} must be a string")),
    }
}

fn required_string(map: &Map<String, Value>, key: &str) -> Result<String, String> {
    match map.get(key) {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(_) => Err(format!("argument {key} must be a string")),
        None => Err(format!("missing required argument {key}")),
    }
}

fn optional_bool(map: &Map<String, Value>, key: &str, default: bool) -> Result<bool, String> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("argument {key} must be a boolean")),
    }
}

fn optional_u64(map: &Map<String, Value>, key: &str) -> Result<Option<u64>, String> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("argument {key} must be a non-negative integer")),
        Some(_) => Err(format!("argument {key} must be a non-negative integer")),
    }
}

fn optional_string_array(map: &Map<String, Value>, key: &str) -> Result<Vec<String>, String> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    Value::String(s) => out.push(s.clone()),
                    _ => return Err(format!("elements of {key} must be strings")),
                }
            }
            Ok(out)
        }
        Some(_) => Err(format!("argument {key} must be an array of strings")),
    }
}

fn tool_def(
    name: &str,
    description: &str,
    properties: Vec<(&str, &str, &str)>,
    required: &[&str],
) -> Value {
    let mut props = Map::new();
    for (k, ty, desc) in properties {
        let mut prop = Map::new();
        prop.insert("type".to_string(), Value::String(ty.to_string()));
        if ty == "array" {
            prop.insert("items".to_string(), json!({"type": "string"}));
        }
        prop.insert("description".to_string(), Value::String(desc.to_string()));
        props.insert(k.to_string(), Value::Object(prop));
    }
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": Value::Object(props),
            "required": required,
            "additionalProperties": false,
        }
    })
}

fn tool_list_value() -> Value {
    json!({
        "tools": [
            tool_def(
                "mayflybox_doctor",
                "Inspect host Linux namespace support and optional run root residue strictly read-only without creating directories.",
                vec![(
                    "root",
                    "string",
                    "Optional run root path to inspect read-only without creating files or following symlinks",
                )],
                &[],
            ),
            tool_def(
                "mayflybox_backends",
                "List registered mayflybox sandbox backends and whether the current host supports namespace execution.",
                vec![],
                &[],
            ),
            tool_def(
                "mayflybox_inspect_root",
                "Audit run-* directories, bounded provenance files, symlinks, and clean markers under a run root without deleting or modifying anything.",
                vec![("root", "string", "Path to the run root directory to inspect")],
                &["root"],
            ),
            tool_def(
                "mayflybox_explain",
                "Validate and explain a candidate RunSpec (bounds, --ro-bind pairs, network profile, and allow_env key names only) without creating a sandbox.",
                vec![
                    ("backend", "string", "Registered backend name (default: namespace)"),
                    ("root", "string", "Run root directory path (default: /tmp/mayfly-runs)"),
                    ("allow_env", "array", "Allowlisted environment variable names (names only)"),
                    ("net", "boolean", "Whether --net shares host networking (default false)"),
                    ("timeout_seconds", "integer", "Optional task wall-clock timeout in seconds"),
                    ("max_cpu_seconds", "integer", "Optional task CPU ceiling in seconds"),
                    ("max_memory_bytes", "integer", "Optional task address-space ceiling in bytes"),
                    ("ro_binds", "array", "Read-only bind specs formatted as host_src:sandbox_dest"),
                ],
                &[],
            ),
        ]
    })
}

fn tool_text_result(val: Value, is_error: bool) -> Value {
    let text = serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_string());
    json!({
        "content": [{
            "type": "text",
            "text": text,
        }],
        "isError": is_error,
    })
}

fn call_tool(id: Value, name: &str, args: &Map<String, Value>) -> Value {
    match name {
        "mayflybox_doctor" => {
            if let Err(msg) = reject_unknown_keys(args, &["root"]) {
                return rpc_error(id, -32602, &msg);
            }
            let root = match optional_string(args, "root") {
                Ok(r) => r.map(PathBuf::from),
                Err(msg) => return rpc_error(id, -32602, &msg),
            };
            let report = doctor_report(root.as_deref());
            rpc_result(id, tool_text_result(doctor_report_to_value(&report), false))
        }
        "mayflybox_backends" => {
            if let Err(msg) = reject_unknown_keys(args, &[]) {
                return rpc_error(id, -32602, &msg);
            }
            let val = json!({
                "backends": backend_names(),
                "default_backend": "namespace",
                "sandbox_supported": host_supports_namespace_sandbox(),
                "pre_prepare_supported": true,
            });
            rpc_result(id, tool_text_result(val, false))
        }
        "mayflybox_inspect_root" => {
            if let Err(msg) = reject_unknown_keys(args, &["root"]) {
                return rpc_error(id, -32602, &msg);
            }
            let root = match required_string(args, "root") {
                Ok(r) => r,
                Err(msg) => return rpc_error(id, -32602, &msg),
            };
            let rep = inspect_root(PathBuf::from(root).as_path());
            let is_err = rep.error.is_some();
            rpc_result(id, tool_text_result(root_inspection_to_value(&rep), is_err))
        }
        "mayflybox_explain" => {
            if let Err(msg) = reject_unknown_keys(
                args,
                &[
                    "backend",
                    "root",
                    "allow_env",
                    "net",
                    "timeout_seconds",
                    "max_cpu_seconds",
                    "max_memory_bytes",
                    "ro_binds",
                ],
            ) {
                return rpc_error(id, -32602, &msg);
            }
            let backend = match optional_string(args, "backend") {
                Ok(Some(b)) => b,
                Ok(None) => "namespace".to_string(),
                Err(msg) => return rpc_error(id, -32602, &msg),
            };
            let root = match optional_string(args, "root") {
                Ok(Some(r)) => PathBuf::from(r),
                Ok(None) => PathBuf::from("/tmp/mayfly-runs"),
                Err(msg) => return rpc_error(id, -32602, &msg),
            };
            let allow_env = match optional_string_array(args, "allow_env") {
                Ok(v) => v,
                Err(msg) => return rpc_error(id, -32602, &msg),
            };
            let net = match optional_bool(args, "net", false) {
                Ok(b) => b,
                Err(msg) => return rpc_error(id, -32602, &msg),
            };
            let timeout_seconds = match optional_u64(args, "timeout_seconds") {
                Ok(v) => v,
                Err(msg) => return rpc_error(id, -32602, &msg),
            };
            let max_cpu_seconds = match optional_u64(args, "max_cpu_seconds") {
                Ok(v) => v,
                Err(msg) => return rpc_error(id, -32602, &msg),
            };
            let max_memory_bytes = match optional_u64(args, "max_memory_bytes") {
                Ok(v) => v,
                Err(msg) => return rpc_error(id, -32602, &msg),
            };
            let raw_binds = match optional_string_array(args, "ro_binds") {
                Ok(v) => v,
                Err(msg) => return rpc_error(id, -32602, &msg),
            };
            let mut ro_binds = Vec::with_capacity(raw_binds.len());
            for raw in raw_binds {
                let Some((src, dst)) = raw.split_once(':') else {
                    return rpc_error(
                        id,
                        -32602,
                        "ro_binds entry must match host_src:sandbox_dest",
                    );
                };
                if src.is_empty() || dst.is_empty() {
                    return rpc_error(id, -32602, "ro_binds entry requires non-empty halves");
                }
                ro_binds.push((PathBuf::from(src), PathBuf::from(dst)));
            }
            let mut spec = RunSpec::new(vec![OsString::from("/bin/true")], root);
            if !allow_env.is_empty() {
                spec.allow_env = allow_env.into_iter().map(OsString::from).collect();
            }
            spec.network = net;
            spec.timeout_seconds = timeout_seconds;
            spec.max_cpu_seconds = max_cpu_seconds;
            spec.max_memory_bytes = max_memory_bytes;
            spec.ro_binds = ro_binds;

            let explained = explain_spec(&backend, &spec);
            let is_err = !explained.pre_prepare_ok;
            rpc_result(
                id,
                tool_text_result(explain_report_to_value(&explained), is_err),
            )
        }
        other => rpc_error(id, -32601, &format!("unknown tool {other}")),
    }
}

/// Handle a single raw JSON-RPC 2.0 request line, returning `None` for notifications.
pub fn handle_request_line(line: &str) -> Option<String> {
    match find_duplicate_json_key(line) {
        Ok(Some(key)) => {
            return Some(
                rpc_error(Value::Null, -32700, &format!("duplicate JSON key {key}")).to_string(),
            );
        }
        Ok(None) => {}
        Err(detail) => {
            return Some(
                rpc_error(Value::Null, -32700, &format!("invalid JSON: {detail}")).to_string(),
            );
        }
    }
    let parsed: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(err) => {
            return Some(
                rpc_error(Value::Null, -32700, &format!("invalid JSON: {err}")).to_string(),
            );
        }
    };
    let Some(obj) = parsed.as_object() else {
        return Some(rpc_error(Value::Null, -32600, "request must be a JSON object").to_string());
    };
    let id = match obj.get("id") {
        Some(v) if valid_id(v) => Some(v.clone()),
        Some(_) => {
            return Some(rpc_error(Value::Null, -32600, "invalid request id").to_string());
        }
        None => None,
    };
    let fallback_id = id.clone().unwrap_or(Value::Null);
    let version_ok = obj.get("jsonrpc").and_then(Value::as_str) == Some("2.0");
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return Some(rpc_error(fallback_id, -32600, "missing string method").to_string());
    };
    if method.is_empty() {
        return Some(rpc_error(fallback_id, -32600, "method must be non-empty").to_string());
    }
    if !version_ok {
        return Some(rpc_error(fallback_id, -32600, "jsonrpc must equal 2.0").to_string());
    }
    if let Some(params) = obj.get("params") {
        if !params.is_object() && !params.is_array() {
            return Some(
                rpc_error(fallback_id, -32602, "params must be an object or array").to_string(),
            );
        }
    }
    let req_id = id?;
    let response = match method {
        "initialize" => {
            let client_ver = obj
                .get("params")
                .and_then(Value::as_object)
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str)
                .filter(|v| !v.is_empty())
                .unwrap_or(PROTOCOL_VERSION);
            rpc_result(
                req_id,
                json!({
                    "protocolVersion": client_ver,
                    "capabilities": {
                        "tools": {
                            "listChanged": false
                        }
                    },
                    "serverInfo": {
                        "name": "mayflybox",
                        "version": env!("CARGO_PKG_VERSION"),
                    }
                }),
            )
        }
        "ping" => {
            if let Some(params) = obj.get("params").and_then(Value::as_object) {
                if let Err(msg) = reject_unknown_keys(params, &[]) {
                    return Some(rpc_error(req_id, -32602, &msg).to_string());
                }
            }
            rpc_result(req_id, json!({}))
        }
        "tools/list" => {
            if let Some(params) = obj.get("params").and_then(Value::as_object) {
                if let Err(msg) = reject_unknown_keys(params, &[]) {
                    return Some(rpc_error(req_id, -32602, &msg).to_string());
                }
            }
            rpc_result(req_id, tool_list_value())
        }
        "tools/call" => {
            let Some(params) = obj.get("params").and_then(Value::as_object) else {
                return Some(
                    rpc_error(req_id, -32602, "tools/call params must be an object").to_string(),
                );
            };
            if let Err(msg) = reject_unknown_keys(params, &["name", "arguments"]) {
                return Some(rpc_error(req_id, -32602, &msg).to_string());
            }
            let tool_name = match required_string(params, "name") {
                Ok(n) => n,
                Err(msg) => return Some(rpc_error(req_id, -32602, &msg).to_string()),
            };
            let tool_args = match params.get("arguments") {
                None => Map::new(),
                Some(Value::Object(m)) => m.clone(),
                Some(_) => {
                    return Some(
                        rpc_error(req_id, -32602, "tool arguments must be an object").to_string(),
                    );
                }
            };
            call_tool(req_id, &tool_name, &tool_args)
        }
        other => rpc_error(req_id, -32601, &format!("method not found {other}")),
    };
    Some(response.to_string())
}

/// Serve read-only MCP stdio requests line-by-line until EOF.
pub fn serve_stdio<R: BufRead, W: Write + ?Sized>(
    reader: &mut R,
    writer: &mut W,
) -> io::Result<()> {
    loop {
        match read_bounded_line(reader) {
            Ok(BoundLine::Eof) => break,
            Ok(BoundLine::TooLong) => {
                let err = rpc_error(Value::Null, -32700, "request exceeds 1 MiB bound").to_string();
                writeln!(writer, "{err}")?;
                writer.flush()?;
            }
            Ok(BoundLine::Line(line)) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Some(reply) = handle_request_line(trimmed) {
                    writeln!(writer, "{reply}")?;
                    writer.flush()?;
                }
            }
            Err(err) if err.kind() == io::ErrorKind::InvalidData => {
                let rpc = rpc_error(Value::Null, -32700, "request is not valid UTF-8").to_string();
                writeln!(writer, "{rpc}")?;
                writer.flush()?;
            }
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

/// Emit client setup JSON for `claude`, `codex`, `cursor`, or `generic` without secrets.
pub fn mcp_config_json(client: &str) -> Result<String, String> {
    let val = match client {
        "claude" | "claude-code" => json!({
            "mcpServers": {
                "mayflybox": {
                    "command": "mayflybox",
                    "args": ["mcp"]
                }
            }
        }),
        "codex" => json!({
            "mcp_servers": {
                "mayflybox": {
                    "command": "mayflybox",
                    "args": ["mcp"]
                }
            }
        }),
        "cursor" => json!({
            "mcpServers": {
                "mayflybox": {
                    "command": "mayflybox",
                    "args": ["mcp"]
                }
            }
        }),
        "generic" => json!({
            "name": "mayflybox",
            "transport": "stdio",
            "command": "mayflybox",
            "args": ["mcp"],
            "readOnly": true
        }),
        other => {
            return Err(format!(
                "unknown MCP client {other} (expected claude, codex, cursor, or generic)"
            ))
        }
    };
    serde_json::to_string_pretty(&val).map_err(|e| e.to_string())
}
