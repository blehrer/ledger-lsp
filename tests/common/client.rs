//! A minimal LSP client over the server's stdio, shared by tests and benches.
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

pub struct Client {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Value>,
    next_id: i64,
    /// Latest diagnostics per URI.
    pub diagnostics: HashMap<String, Vec<Value>>,
    pending: Vec<Value>,
}

pub fn uri(p: &Path) -> String {
    tower_lsp_server::ls_types::Uri::from_file_path(p)
        .expect("absolute path")
        .to_string()
}

pub fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn is_log(msg: &Value, needle: &str) -> bool {
    msg["method"] == "window/logMessage" && msg["params"]["message"].as_str().unwrap_or("").contains(needle)
}

impl Client {
    /// Starts `ledger-lsp`, initializes it on `root`, and waits until the
    /// initial index is published.
    pub fn start(root: &Path) -> Client {
        let mut c = Client::start_indexing(root);
        c.wait_indexed();
        c
    }

    /// Starts `ledger-lsp` on `root` and returns while it indexes.
    pub fn start_indexing(root: &Path) -> Client {
        Client::start_with(root, Value::Null).0
    }

    /// The same with `initializationOptions`, and what `initialize` answers.
    pub fn start_with(root: &Path, options: Value) -> (Client, Value) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ledger-lsp"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("spawn ledger-lsp");
        let stdin = child.stdin.take().unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            loop {
                let mut len = 0usize;
                loop {
                    let mut line = String::new();
                    if stdout.read_line(&mut line).unwrap_or(0) == 0 {
                        return;
                    }
                    let line = line.trim_end();
                    if line.is_empty() {
                        break;
                    }
                    if let Some(v) = line.strip_prefix("Content-Length: ") {
                        len = v.parse().unwrap();
                    }
                }
                let mut body = vec![0; len];
                stdout.read_exact(&mut body).unwrap();
                if tx.send(serde_json::from_slice(&body).unwrap()).is_err() {
                    return;
                }
            }
        });
        let mut c = Client {
            child,
            stdin,
            rx,
            next_id: 0,
            diagnostics: HashMap::new(),
            pending: Vec::new(),
        };
        let root_uri = uri(root);
        let answer = c.request(
            "initialize",
            json!({
                "processId": null,
                "rootUri": root_uri,
                "workspaceFolders": [{ "uri": root_uri, "name": "ws" }],
                "capabilities": {},
                "initializationOptions": options
            }),
        );
        c.notify("initialized", json!({}));
        (c, answer)
    }

    fn send(&mut self, msg: Value) {
        let body = msg.to_string();
        write!(self.stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body).unwrap();
        self.stdin.flush().unwrap();
    }

    pub fn notify(&mut self, method: &str, params: Value) {
        let mut msg = json!({ "jsonrpc": "2.0", "method": method });
        if !params.is_null() {
            msg["params"] = params;
        }
        self.send(msg);
    }

    fn handle(&mut self, msg: &Value) {
        if msg["method"] == "textDocument/publishDiagnostics" {
            let p = &msg["params"];
            self.diagnostics.insert(
                p["uri"].as_str().unwrap().to_string(),
                p["diagnostics"].as_array().unwrap().clone(),
            );
        }
        // Answer server requests (client/registerCapability) so the server is not left waiting.
        if msg.get("id").is_some() && msg.get("method").is_some() {
            let id = msg["id"].clone();
            self.send(json!({ "jsonrpc": "2.0", "id": id, "result": null }));
        }
    }

    fn recv(&mut self, deadline: Instant) -> Option<Value> {
        let left = deadline.saturating_duration_since(Instant::now());
        match self.rx.recv_timeout(left) {
            Ok(v) => {
                self.handle(&v);
                Some(v)
            }
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => panic!("server exited"),
        }
    }

    pub fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        let mut msg = json!({ "jsonrpc": "2.0", "id": id, "method": method });
        if !params.is_null() {
            msg["params"] = params;
        }
        self.send(msg);
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let msg = self.recv(deadline).unwrap_or_else(|| panic!("{method} timed out"));
            if msg["id"] == id && msg.get("method").is_none() {
                assert!(msg.get("error").is_none(), "{method} failed: {msg}");
                return msg["result"].clone();
            }
            self.pending.push(msg);
        }
    }

    /// Waits until the initial index is swapped in.
    pub fn wait_indexed(&mut self) {
        if !self.is_indexed() {
            self.wait_for_log("indexed");
        }
    }

    /// Whether the log saying that the initial index is complete has arrived.
    /// Reads what the server has already sent, and nothing later.
    pub fn is_indexed(&mut self) -> bool {
        while let Some(msg) = self.recv(Instant::now()) {
            self.pending.push(msg);
        }
        self.pending.iter().any(|m| is_log(m, "indexed"))
    }

    fn wait_for_log(&mut self, needle: &str) {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            if is_log(&self.recv(deadline).expect("index log"), needle) {
                return;
            }
        }
    }

    /// Waits for the next diagnostics notification for `uri`.
    pub fn wait_diagnostics(&mut self, uri: &str) -> Vec<Value> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let msg = self
                .recv(deadline)
                .unwrap_or_else(|| panic!("no diagnostics for {uri}"));
            if msg["method"] == "textDocument/publishDiagnostics" && msg["params"]["uri"] == uri {
                return msg["params"]["diagnostics"].as_array().unwrap().clone();
            }
        }
    }

    /// After didOpen of an unchanged file the server may publish nothing:
    /// drain briefly instead of waiting for a notification.
    pub fn wait_diagnostics_or_settle(&mut self, _uri: &str) {
        self.settle(Duration::from_millis(20));
    }

    /// Drains notifications that arrive within `quiet`.
    pub fn settle(&mut self, quiet: Duration) {
        while self.recv(Instant::now() + quiet).is_some() {}
    }

    pub fn open(&mut self, path: &Path) {
        self.open_text(path, &std::fs::read_to_string(path).unwrap());
    }

    pub fn open_text(&mut self, path: &Path, text: &str) {
        self.notify(
            "textDocument/didOpen",
            json!({ "textDocument": { "uri": uri(path), "languageId": "markdown", "version": 1, "text": text } }),
        );
    }

    pub fn change(&mut self, path: &Path, version: i64, text: &str) {
        self.notify(
            "textDocument/didChange",
            json!({ "textDocument": { "uri": uri(path), "version": version }, "contentChanges": [{ "text": text }] }),
        );
    }

    pub fn at(path: &Path, line: u32, character: u32) -> Value {
        json!({ "textDocument": { "uri": uri(path) }, "position": { "line": line, "character": character } })
    }

    pub fn definition(&mut self, path: &Path, line: u32, ch: u32) -> Value {
        self.request("textDocument/definition", Self::at(path, line, ch))
    }

    pub fn hover(&mut self, path: &Path, line: u32, ch: u32) -> Value {
        self.request("textDocument/hover", Self::at(path, line, ch))
    }

    pub fn references(&mut self, path: &Path, line: u32, ch: u32, decl: bool) -> Value {
        let mut p = Self::at(path, line, ch);
        p["context"] = json!({ "includeDeclaration": decl });
        self.request("textDocument/references", p)
    }

    pub fn shutdown(mut self) {
        self.request("shutdown", Value::Null);
        self.notify("exit", Value::Null);
        drop(self.stdin);
        let _ = self.child.wait();
    }
}

/// Finds `needle` in `path` and returns its (line, utf-16 column).
pub fn find(path: &Path, needle: &str) -> (u32, u32) {
    let text = std::fs::read_to_string(path).unwrap();
    for (i, line) in text.lines().enumerate() {
        if let Some(b) = line.find(needle) {
            return (i as u32, line[..b].encode_utf16().count() as u32);
        }
    }
    panic!("{needle:?} not in {}", path.display());
}
