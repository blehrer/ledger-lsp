//! tower-lsp-server front end over [`Workspace`].

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use tower_lsp_server::jsonrpc::Result;
use tower_lsp_server::{Client, LanguageServer, LspService, Server};

use crate::lsp::*;
use crate::syntax::Kind;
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
    /// The client shows `CompletionItem.labelDetails`.
    label_details: bool,
    /// Set once the first scan has been swapped in.
    scanned: bool,
    /// Files changed on disk or closed while the first scan ran. The scan
    /// builds a fresh index off-lock, so these are re-read after the swap.
    dirty: HashSet<PathBuf>,
}

impl State {
    /// Notes a disk-side change to `p` that the first scan may have missed.
    fn touch(&mut self, p: &Path) {
        if !self.scanned {
            self.dirty.insert(p.to_path_buf());
        }
    }

    /// Swaps in the index built by the first scan. Open documents keep their
    /// buffer text, and files touched during the scan are re-read from disk.
    /// Returns every path whose diagnostics may have changed.
    fn adopt(&mut self, mut ws: Workspace) -> Vec<PathBuf> {
        for p in &self.open {
            if let Some(t) = self.ws.text(p) {
                ws.update(p, t);
            }
        }
        let dirty = std::mem::take(&mut self.dirty);
        for p in &dirty {
            if self.open.contains(p) {
                continue;
            }
            match std::fs::read_to_string(p) {
                Ok(t) => {
                    ws.update(p, &t);
                }
                Err(_) => ws.remove(p),
            }
        }
        self.ws = ws;
        self.scanned = true;
        let mut files: Vec<PathBuf> = self.ws.paths().map(Path::to_path_buf).collect();
        files.extend(dirty.into_iter().filter(|p| self.ws.text(p).is_none()));
        files
    }
}

fn path_of(uri: &Uri) -> Option<PathBuf> {
    uri.to_file_path().map(|p| p.into_owned())
}

fn location(p: &Path, range: Range) -> Option<Location> {
    Some(Location::new(Uri::from_file_path(p)?, range))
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
            if let Some(uri) = Uri::from_file_path(&p) {
                self.client.publish_diagnostics(uri, d, None).await;
            }
        }
    }
}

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
        st.label_details = params
            .capabilities
            .text_document
            .as_ref()
            .and_then(|t| t.completion.as_ref())
            .and_then(|c| c.completion_item.as_ref())
            .and_then(|i| i.label_details_support)
            .unwrap_or(false);
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
                definition_provider: Some(OneOf::Left(true)),
                references_provider: Some(OneOf::Left(true)),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                workspace_symbol_provider: Some(OneOf::Left(true)),
                completion_provider: Some(CompletionOptions {
                    trigger_characters: Some(
                        [":", "-", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]
                            .map(String::from)
                            .to_vec(),
                    ),
                    resolve_provider: Some(true),
                    ..Default::default()
                }),
                ..Default::default()
            },
            server_info: Some(ServerInfo {
                name: "ledger-lsp".into(),
                version: Some(env!("CARGO_PKG_VERSION").into()),
            }),
            ..Default::default()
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
        let files = self.state.write().unwrap().adopt(ws);
        let indexed = self.state.read().unwrap().ws.paths().count();
        self.client
            .log_message(MessageType::INFO, format!("ledger-lsp indexed {indexed} files"))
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
            st.touch(&p);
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
                st.touch(&p);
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

    async fn symbol(&self, params: WorkspaceSymbolParams) -> Result<Option<WorkspaceSymbolResponse>> {
        let st = self.state.read().unwrap();
        let symbols = st.ws.find_symbols(&params.query).into_iter().filter_map(|s| {
            #[allow(deprecated)] // `deprecated` has no default to fall back on
            Some(SymbolInformation {
                name: s.name,
                kind: match s.kind {
                    Kind::Entity => SymbolKind::CLASS,
                    _ => SymbolKind::KEY,
                },
                tags: None,
                deprecated: None,
                location: location(&s.path, s.range)?,
                container_name: Some(s.feature),
            })
        });
        Ok(Some(WorkspaceSymbolResponse::Flat(symbols.collect())))
    }

    async fn completion(&self, params: CompletionParams) -> Result<Option<CompletionResponse>> {
        let pp = params.text_document_position;
        let Some(p) = path_of(&pp.text_document.uri) else {
            return Ok(None);
        };
        let st = self.state.read().unwrap();
        let items = st.ws.completion(&p, pp.position, st.label_details);
        // The server filters; ask again on every keystroke (research R3).
        Ok(Some(CompletionResponse::List(CompletionList {
            is_incomplete: true,
            items,
        })))
    }

    async fn completion_resolve(&self, item: CompletionItem) -> Result<CompletionItem> {
        Ok(self.state.read().unwrap().ws.completion_resolve(item))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root() -> PathBuf {
        let d = std::env::temp_dir().join(format!("ledger-lsp-adopt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("specs/001-a")).unwrap();
        std::fs::create_dir_all(d.join("specs/002-b")).unwrap();
        d
    }

    #[test]
    fn adopt_replays_changes_made_during_the_scan() {
        let root = temp_root();
        let kept = root.join("specs/001-a/spec.md");
        let gone = root.join("specs/002-b/spec.md");
        let open = root.join("specs/001-a/plan.md");
        std::fs::write(&kept, "- **FR-001**: old\n").unwrap();
        std::fs::write(&gone, "- **FR-001**: doomed\n").unwrap();
        std::fs::write(&open, "disk text\n").unwrap();

        // The scan reads the disk as it was when it started.
        let mut scanned = Workspace::new();
        scan(&mut scanned, &root);
        assert!(scanned.text(&gone).is_some());

        // Meanwhile: one file is edited, one deleted, one opened with unsaved text.
        let mut st = State::default();
        std::fs::write(&kept, "- **FR-002**: new\n").unwrap();
        st.touch(&kept);
        std::fs::remove_file(&gone).unwrap();
        st.touch(&gone);
        st.open.insert(open.clone());
        st.ws.update(&open, "buffer text\n");

        let files = st.adopt(scanned);
        assert_eq!(st.ws.text(&kept), Some("- **FR-002**: new\n"));
        assert!(st.ws.text(&gone).is_none(), "deleted during scan stays deleted");
        assert!(files.contains(&gone), "its diagnostics get cleared");
        assert_eq!(st.ws.text(&open), Some("buffer text\n"));

        // After the swap, changes apply directly and are not queued.
        st.touch(&kept);
        assert!(st.dirty.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
