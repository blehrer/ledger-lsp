//! tower-lsp front end over [`Workspace`].

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};

use crate::workspace::Workspace;

pub struct Backend {
    client: Client,
    state: RwLock<State>,
}

#[derive(Default)]
struct State {
    ws: Workspace,
    roots: Vec<PathBuf>,
    open: HashSet<PathBuf>,
    /// What was last published per file, so unchanged sets are not resent.
    published: HashMap<PathBuf, Vec<Diagnostic>>,
    watch_dynamic: bool,
}

fn path_of(uri: &Url) -> Option<PathBuf> {
    uri.to_file_path().ok()
}

fn location(p: &Path, range: Range) -> Option<Location> {
    Some(Location::new(Url::from_file_path(p).ok()?, range))
}

/// Walks `root` for markdown files, honoring `.gitignore`.
pub fn scan(ws: &mut Workspace, root: &Path) {
    let walker = ignore::WalkBuilder::new(root)
        .hidden(false)
        .filter_entry(|e| !matches!(e.file_name().to_str(), Some(".git" | "node_modules" | "target")))
        .build();
    for entry in walker.flatten() {
        let p = entry.path();
        if entry.file_type().is_some_and(|t| t.is_file())
            && crate::workspace::classify(p).is_some()
            && let Ok(text) = std::fs::read_to_string(p)
        {
            ws.update(p, &text);
        }
    }
}

impl Backend {
    /// Recomputes diagnostics for every file in the roots touched by `changed`
    /// and returns the sets that differ from what was last published.
    fn refresh(&self, changed: &[PathBuf]) -> Vec<(PathBuf, Vec<Diagnostic>)> {
        let mut st = self.state.write().unwrap();
        let roots: HashSet<PathBuf> = changed
            .iter()
            .filter_map(|p| crate::workspace::classify(p).map(|l| l.root.to_path_buf()))
            .collect();
        let st = &mut *st;
        let mut out = Vec::new();
        let paths: Vec<PathBuf> = st
            .ws
            .paths()
            .filter(|p| st.ws.loc(p).is_some_and(|l| roots.contains(&*l.root)))
            .map(Path::to_path_buf)
            .collect();
        for p in paths {
            let d = st.ws.diagnostics(&p);
            if st.published.get(&p).map_or(!d.is_empty(), |old| *old != d) {
                st.published.insert(p.clone(), d.clone());
                out.push((p, d));
            }
        }
        // Files that left the index keep no diagnostics.
        for p in changed {
            if st.ws.loc(p).is_none() && st.published.remove(p).is_some() {
                out.push((p.clone(), vec![]));
            }
        }
        out
    }

    async fn publish(&self, changed: &[PathBuf]) {
        for (p, d) in self.refresh(changed) {
            if let Ok(uri) = Url::from_file_path(&p) {
                self.client.publish_diagnostics(uri, d, None).await;
            }
        }
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        let mut roots: Vec<PathBuf> = params
            .workspace_folders
            .unwrap_or_default()
            .iter()
            .filter_map(|f| path_of(&f.uri))
            .collect();
        #[allow(deprecated)]
        if roots.is_empty() {
            roots.extend(params.root_uri.as_ref().and_then(path_of));
        }
        let mut st = self.state.write().unwrap();
        st.roots = roots;
        st.watch_dynamic = params
            .capabilities
            .workspace
            .and_then(|w| w.did_change_watched_files)
            .and_then(|d| d.dynamic_registration)
            .unwrap_or(false);
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
                definition_provider: Some(OneOf::Left(true)),
                references_provider: Some(OneOf::Left(true)),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                ..Default::default()
            },
            server_info: Some(ServerInfo {
                name: "ledger-lsp".into(),
                version: Some(env!("CARGO_PKG_VERSION").into()),
            }),
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        let (roots, dynamic) = {
            let st = self.state.read().unwrap();
            (st.roots.clone(), st.watch_dynamic)
        };
        let mut ws = Workspace::new();
        for r in &roots {
            scan(&mut ws, r);
        }
        let files: Vec<PathBuf> = ws.paths().map(Path::to_path_buf).collect();
        {
            let mut st = self.state.write().unwrap();
            // Documents opened before the scan finished win over disk.
            let open: Vec<(PathBuf, String)> = st
                .open
                .iter()
                .filter_map(|p| st.ws.text(p).map(|t| (p.clone(), t.to_string())))
                .collect();
            for (p, t) in open {
                ws.update(&p, &t);
            }
            st.ws = ws;
        }
        self.client
            .log_message(MessageType::INFO, format!("ledger-lsp indexed {} files", files.len()))
            .await;
        if dynamic {
            let opts = DidChangeWatchedFilesRegistrationOptions {
                watchers: vec![FileSystemWatcher {
                    glob_pattern: GlobPattern::String("**/*.md".into()),
                    kind: None,
                }],
            };
            let reg = Registration {
                id: "ledger-md".into(),
                method: "workspace/didChangeWatchedFiles".into(),
                register_options: serde_json::to_value(opts).ok(),
            };
            let _ = self.client.register_capability(vec![reg]).await;
        }
        self.publish(&files).await;
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let Some(p) = path_of(&params.text_document.uri) else {
            return;
        };
        {
            let mut st = self.state.write().unwrap();
            st.open.insert(p.clone());
            st.ws.update(&p, &params.text_document.text);
        }
        self.publish(&[p]).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let Some(p) = path_of(&params.text_document.uri) else {
            return;
        };
        let Some(change) = params.content_changes.into_iter().last() else {
            return;
        };
        self.state.write().unwrap().ws.update(&p, &change.text);
        self.publish(&[p]).await;
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let Some(p) = path_of(&params.text_document.uri) else {
            return;
        };
        {
            let mut st = self.state.write().unwrap();
            st.open.remove(&p);
            // Fall back to what is on disk.
            match std::fs::read_to_string(&p) {
                Ok(t) => {
                    st.ws.update(&p, &t);
                }
                Err(_) => st.ws.remove(&p),
            }
        }
        self.publish(&[p]).await;
    }

    async fn did_change_watched_files(&self, params: DidChangeWatchedFilesParams) {
        let mut changed = Vec::new();
        {
            let mut st = self.state.write().unwrap();
            for ev in params.changes {
                let Some(p) = path_of(&ev.uri) else { continue };
                if st.open.contains(&p) {
                    continue;
                }
                if ev.typ == FileChangeType::DELETED {
                    st.ws.remove(&p);
                } else if let Ok(t) = std::fs::read_to_string(&p) {
                    st.ws.update(&p, &t);
                }
                changed.push(p);
            }
        }
        self.publish(&changed).await;
    }

    async fn goto_definition(&self, params: GotoDefinitionParams) -> Result<Option<GotoDefinitionResponse>> {
        let pp = params.text_document_position_params;
        let Some(p) = path_of(&pp.text_document.uri) else {
            return Ok(None);
        };
        let st = self.state.read().unwrap();
        let locs: Vec<Location> = st
            .ws
            .definition(&p, pp.position)
            .into_iter()
            .filter_map(|(p, r)| location(&p, r))
            .collect();
        Ok((!locs.is_empty()).then_some(GotoDefinitionResponse::Array(locs)))
    }

    async fn references(&self, params: ReferenceParams) -> Result<Option<Vec<Location>>> {
        let pp = params.text_document_position;
        let Some(p) = path_of(&pp.text_document.uri) else {
            return Ok(None);
        };
        let st = self.state.read().unwrap();
        let locs: Vec<Location> = st
            .ws
            .references(&p, pp.position, params.context.include_declaration)
            .into_iter()
            .filter_map(|(p, r)| location(&p, r))
            .collect();
        Ok((!locs.is_empty()).then_some(locs))
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let pp = params.text_document_position_params;
        let Some(p) = path_of(&pp.text_document.uri) else {
            return Ok(None);
        };
        let st = self.state.read().unwrap();
        Ok(st.ws.hover(&p, pp.position).map(|(value, range)| Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value,
            }),
            range: Some(range),
        }))
    }
}

pub async fn run_stdio() {
    let (service, socket) = LspService::new(|client| Backend {
        client,
        state: RwLock::new(State::default()),
    });
    Server::new(tokio::io::stdin(), tokio::io::stdout(), socket)
        .serve(service)
        .await;
}
