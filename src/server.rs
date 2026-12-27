//! tower-lsp-server front end over [`Workspace`].

use std::collections::{BTreeSet, HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use tokio::sync::Mutex;
use tower_lsp_server::jsonrpc::{Error, ErrorCode, Result};
use tower_lsp_server::{Client, LanguageServer, LspService, Server};

use crate::lsp::*;
use crate::prompt::prompt;
use crate::syntax::{FileRole, Kind};
use crate::walk::{self, Item, Node, Step};
use crate::workspace::{
    File, Loc, Workspace, classify, classify_with, contract_with, real_path, real_specs, specs_root,
};

/// What handlers share. Cloned into the task that runs the first scan.
#[derive(Clone)]
pub struct Backend {
    client: Client,
    state: Arc<RwLock<State>>,
    /// What was last published per document, so unchanged sets are not resent.
    /// Held while diagnostics are computed and sent, so that of two edits the
    /// later one's diagnostics always arrive last.
    published: Arc<Mutex<HashMap<Uri, Vec<Diagnostic>>>>,
}

#[derive(Default)]
struct State {
    ws: Workspace,
    roots: Vec<PathBuf>,
    open: HashSet<PathBuf>,
    /// How the client names an open document that it reached through a linked
    /// `specs/`. The index knows the document by its real path.
    linked: HashMap<PathBuf, Uri>,
    watch_dynamic: bool,
    /// The client shows `CompletionItem.labelDetails`.
    label_details: bool,
    /// The client can copy the prompt it gets from [`PROMPT`].
    copy_prompt: bool,
    /// Set once the first scan has been swapped in. Until then no diagnostics
    /// are published: a partial index would report unread definitions as missing.
    scanned: bool,
    /// Files changed on disk or closed while the first scan ran. The scan
    /// builds a fresh index off-lock, so these are re-read after the swap.
    dirty: HashSet<PathBuf>,
}

/// The command behind the code action (specs/006-related-places/contracts/related.md).
const PROMPT: &str = "speckit-ls.prompt";

/// Which files an index change can have given new diagnostics (research R9).
#[derive(Default)]
struct Changed {
    paths: Vec<PathBuf>,
    /// A definition or a feature changed, so every file under the same
    /// `specs/` root is re-checked, not only `paths`.
    defs: bool,
    /// A name of a document that the client no longer uses.
    closed: Option<Uri>,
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
        for p in dirty.iter().filter(|p| !self.open.contains(*p)) {
            reload(&mut ws, &self.roots, p);
        }
        self.ws = ws;
        self.scanned = true;
        let mut files: Vec<PathBuf> = self.ws.paths().map(Path::to_path_buf).collect();
        files.extend(dirty.into_iter().filter(|p| self.ws.text(p).is_none()));
        files
    }

    /// The directory that holds `specs`, as `speckit-ls related` finds it: the
    /// one with the link, when a workspace folder is in the code's repository.
    fn project<'a>(&'a self, specs: &'a Path) -> &'a Path {
        let mut around = self.roots.iter().flat_map(|r| r.ancestors());
        let linked = around.find(|d| real_specs(&d.join("specs")) == specs);
        linked.or(specs.parent()).unwrap_or(specs)
    }

    /// What the code action at `line` of `p` asks about. Nothing before the
    /// first scan is done: the answer would leave out what is not read yet.
    /// Related places start at an entity or a feature, not at a contract.
    fn asked_at(&self, p: &Path, line: u32) -> Option<Item> {
        let found = self.scanned.then(|| walk::defined_at(&self.ws, p, line)).flatten();
        found.filter(|i| !matches!(i.node, Node::Contract(_)))
    }
}

/// Indexes `p` from disk as the scan of `roots` would, or drops it if the scan
/// would not read it. Returns whether that changed any definition.
fn reload(ws: &mut Workspace, roots: &[PathBuf], p: &Path) -> bool {
    let contract = contract_with(p, &mut specs_root);
    let contract = contract.filter(|c| p.is_file() && walks_to(roots, &c.top, p));
    ws.set_contract(p, contract);
    // Markdown under a `specs/` directory is indexed wherever it is.
    let wanted = |text: &str| match classify(p) {
        Some(loc) if is_code(&loc) => is_stored(&loc, text) && walks_to(roots, &loc.root, p),
        loc => loc.is_some(),
    };
    match std::fs::read_to_string(p) {
        Ok(t) if wanted(&t) => ws.update(p, &t),
        _ => ws.remove(p),
    }
}

fn is_code(loc: &Loc) -> bool {
    matches!(loc.role, FileRole::Code(_))
}

/// Whether a file on disk belongs in the index. A code file that can't cite
/// anything doesn't (research R8), except in a feature directory, where bare
/// entity names count and any word can be one.
fn is_stored(loc: &Loc, text: &str) -> bool {
    !is_code(loc) || loc.feature.is_some() || crate::code::may_cite(text)
}

/// Reads the state, also after a handler panicked while holding the lock:
/// `Workspace::update` parses before it changes anything, so what a parser
/// panic leaves behind is the previous index (research R3).
fn read(state: &RwLock<State>) -> RwLockReadGuard<'_, State> {
    state.read().unwrap_or_else(PoisonError::into_inner)
}

/// Like [`read`], for changes.
fn write(state: &RwLock<State>) -> RwLockWriteGuard<'_, State> {
    state.write().unwrap_or_else(PoisonError::into_inner)
}

/// Runs `f`, turning a panic into its message.
fn guard<T>(f: impl FnOnce() -> T) -> std::result::Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|panic| {
        let text = panic.downcast_ref::<&str>().map(|s| s.to_string());
        text.or_else(|| panic.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".into())
    })
}

/// The answer to a request whose handler panicked (contracts/server.md, Failure).
fn internal_error(method: &str) -> Error {
    Error {
        code: ErrorCode::InternalError,
        message: format!("speckit-ls internal error in {method}").into(),
        data: None,
    }
}

fn path_of(uri: &Uri) -> Option<PathBuf> {
    uri.to_file_path().map(|p| real_path(&p))
}

fn location(p: &Path, range: Range) -> Option<Location> {
    Some(Location::new(Uri::from_file_path(p)?, range))
}

fn locations(found: Vec<(PathBuf, Range)>) -> Vec<Location> {
    found.into_iter().filter_map(|(p, r)| location(&p, r)).collect()
}

fn symbol_kind(kind: Kind) -> SymbolKind {
    match kind {
        Kind::Entity => SymbolKind::CLASS,
        _ => SymbolKind::KEY,
    }
}

/// An item of the citation walk (specs/005-citation-walk/contracts/walk.md).
/// `data` names the entity, feature or contract, so that an edit before the next step does not
/// lose it; without it the walk ends.
fn hierarchy_item(i: Item) -> Option<CallHierarchyItem> {
    let (kind, data) = match &i.node {
        Node::Entity((feature, key)) => {
            let data = serde_json::json!({ "feature": feature.to_string_lossy(), "id": key.display() });
            (symbol_kind(key.kind), Some(data))
        }
        Node::Feature(dir) => {
            let data = serde_json::json!({ "feature": dir.to_string_lossy() });
            (SymbolKind::MODULE, Some(data))
        }
        Node::Contract(path) => {
            let data = serde_json::json!({ "contract": path.to_string_lossy() });
            (SymbolKind::FILE, Some(data))
        }
        Node::Section => (SymbolKind::STRING, None),
        Node::Code => (SymbolKind::FILE, None),
    };
    Some(CallHierarchyItem {
        name: i.name,
        kind,
        tags: None,
        detail: Some(i.detail),
        uri: Uri::from_file_path(&i.path)?,
        range: i.range,
        selection_range: i.selection,
        data,
    })
}

/// What an item sent by [`hierarchy_item`] stands for, if a walk goes on from it.
fn node_of(ws: &Workspace, item: &CallHierarchyItem) -> Option<Node> {
    let data = item.data.as_ref()?;
    if let Some(path) = data["contract"].as_str() {
        return Some(Node::Contract(ws.contract(Path::new(path))?.0.into()));
    }
    let feature = ws.feature_at(data["feature"].as_str()?)?;
    let Some(id) = data["id"].as_str() else {
        return Some(Node::Feature(feature.dir.clone()));
    };
    let key = feature.keys().find(|k| k.display() == id)?;
    Some(Node::Entity((feature.dir.clone(), key.clone())))
}

/// The files under `root` that the index may read, honoring `.gitignore`, and
/// the links named `specs`. With `target`, only the way to that file.
fn walk(root: &Path, target: Option<&Path>) -> impl Iterator<Item = PathBuf> {
    let target = target.map(Path::to_path_buf);
    ignore::WalkBuilder::new(root)
        .hidden(false)
        .filter_entry(move |e| {
            !matches!(e.file_name().to_str(), Some(".git" | "node_modules" | "target"))
                && target.as_ref().is_none_or(|t| t.starts_with(e.path()))
        })
        .build()
        .flatten()
        .filter(|e| {
            e.file_type()
                .is_some_and(|t| t.is_file() || t.is_symlink() && e.file_name() == "specs")
        })
        .map(ignore::DirEntry::into_path)
}

/// Whether the scan of `roots` reaches `p`, which ignore files can prevent.
/// `home` is the directory of the specs that `p` belongs to, which the scan also
/// reads when it is outside every root.
fn walks_to(roots: &[PathBuf], home: &Path, p: &Path) -> bool {
    let mut around = roots
        .iter()
        .map(PathBuf::as_path)
        .filter(|r| p.starts_with(r))
        .peekable();
    let outside = around.peek().is_none() && p.starts_with(home);
    around
        .chain(outside.then_some(home))
        .any(|r| walk(r, Some(p)).any(|found| found == p))
}

/// Indexes the SpecKit documents under `root` and the code files that cite
/// them, honoring `.gitignore`. A file whose parse panics is left out; the
/// returned messages name each one.
///
/// If `root` is a part of a project (`packages/web`), the `specs/` directory
/// its code cites is above it, and is indexed too. So is one that a link
/// named `specs` leads to.
pub fn scan(ws: &mut Workspace, root: &Path) -> Vec<String> {
    scan_once(ws, root, &mut BTreeSet::from([root.into()]))
}

/// [`scan`], for a `root` that is in `seen`: links can lead back to it.
fn scan_once(ws: &mut Workspace, root: &Path, seen: &mut BTreeSet<Arc<Path>>) -> Vec<String> {
    let mut failed = Vec::new();
    let mut outside: BTreeSet<Arc<Path>> = BTreeSet::new();
    // Each directory is asked once, however many files are under it.
    let mut known: HashMap<PathBuf, Option<Arc<Path>>> = HashMap::new();
    let mut root_at = |dir: &Path| {
        if let Some(known) = known.get(dir) {
            return known.clone();
        }
        let found = specs_root(dir);
        known.insert(dir.to_path_buf(), found.clone());
        found
    };
    let mut found: Vec<(PathBuf, Loc)> = Vec::new();
    for p in walk(root, None) {
        if p.file_name().is_some_and(|n| n == "specs") {
            if let Some(real) = root_at(&p)
                && (*real == *p || !real.starts_with(root))
            {
                outside.insert(real);
            }
            continue;
        }
        if let Some(contract) = contract_with(&p, &mut root_at) {
            ws.set_contract(&p, Some(contract));
        }
        if let Some(loc) = classify_with(&p, &mut root_at) {
            found.push((p, loc));
        }
    }
    if root.file_name().is_some_and(|n| n == "specs")
        && let Some(top) = root.parent()
    {
        scan_contracts(ws, top);
    }
    for ((p, loc), file) in found.iter().zip(parse_all(&found)) {
        match file {
            Ok(None) => continue,
            Ok(Some(file)) => {
                ws.insert(p, file);
            }
            Err(panic) => failed.push(format!("speckit-ls skipped {}: {panic}", p.display())),
        }
        if is_code(loc) && !loc.root.starts_with(root) && !root.starts_with(&loc.root) {
            outside.insert(loc.root.clone());
        }
    }
    for specs in outside {
        if seen.insert(specs.clone()) {
            failed.extend(scan_once(ws, &specs, seen));
        }
    }
    failed
}

/// Notes the contracts beside `top/specs`, which a scan of the `specs/`
/// directory alone does not pass.
pub fn scan_contracts(ws: &mut Workspace, top: &Path) {
    for p in walk(&top.join("contracts"), None) {
        if let Some(contract) = contract_with(&p, &mut specs_root) {
            ws.set_contract(&p, Some(contract));
        }
    }
}

/// Reads and parses `files` on every core, in their order: `None` for one that
/// is not read or not stored, and the message of a parse that panics.
fn parse_all(files: &[(PathBuf, Loc)]) -> Vec<std::result::Result<Option<File>, String>> {
    let parse = |(p, loc): &(PathBuf, Loc)| {
        let text = std::fs::read_to_string(p).ok().filter(|t| is_stored(loc, t));
        text.map_or(Ok(None), |text| guard(|| File::parse(p, &text)))
    };
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(file) = files.get(i) else { return done };
            done.push((i, parse(file)));
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut parsed = std::thread::scope(|s| {
        let each: Vec<_> = (0..threads.min(files.len())).map(|_| s.spawn(work)).collect();
        let joined = each
            .into_iter()
            .map(|t| t.join().expect("a parse that panics is caught"));
        joined.flatten().collect::<Vec<_>>()
    });
    parsed.sort_unstable_by_key(|(i, _)| *i);
    parsed.into_iter().map(|(_, file)| file).collect()
}

/// An index of `specs`, a directory under `project`, and of the code files
/// outside it whose text is `wanted`. Those define nothing and only one thing
/// is asked for, so the rest are not worth parsing. The two parts share
/// nothing until they are joined, so each has a thread.
pub fn scan_for(project: &Path, specs: &Path, wanted: impl Fn(&str) -> bool + Sync) -> Workspace {
    std::thread::scope(|s| {
        let code = s.spawn(|| scan_citing_code(project, specs, &wanted));
        let mut ws = Workspace::new();
        scan(&mut ws, specs);
        ws.add_code(code.join().expect("a file whose parse panics is left out"));
        ws
    })
}

/// An index of the code files of `project` that cite `specs` and whose text
/// is `wanted`.
pub fn scan_citing_code(project: &Path, specs: &Path, wanted: impl Fn(&str) -> bool) -> Workspace {
    let mut ws = Workspace::new();
    let mut known: HashMap<PathBuf, Option<Arc<Path>>> = HashMap::new();
    let mut root_at = |dir: &Path| {
        known
            .entry(dir.to_path_buf())
            .or_insert_with(|| specs_root(dir))
            .clone()
    };
    for p in walk(project, None).filter(|p| !p.starts_with(specs)) {
        if let Some(loc) = classify_with(&p, &mut root_at)
            && is_code(&loc)
            && *loc.root == *specs
            && let Ok(text) = std::fs::read_to_string(&p)
            && is_stored(&loc, &text)
            && wanted(&text)
            && let Err(panic) = guard(|| ws.update(&p, &text))
        {
            eprintln!("speckit-ls skipped {}: {panic}", p.display());
        }
    }
    ws
}

impl Backend {
    /// Runs the synchronous body of `method`'s handler. A panic is logged to
    /// the client and gives `None`, and the server carries on.
    async fn attempt<T: Send>(&self, method: &str, f: impl FnOnce() -> T + Send) -> Option<T> {
        match guard(f) {
            Ok(v) => Some(v),
            Err(panic) => {
                let text = format!("speckit-ls internal error in {method}: {panic}");
                self.client.log_message(MessageType::ERROR, text).await;
                None
            }
        }
    }

    /// Answers a request from the state, or with an internal error if `f` panics.
    async fn answer<T: Send>(&self, method: &str, f: impl FnOnce(&State) -> T + Send) -> Result<T> {
        self.attempt(method, || f(&read(&self.state)))
            .await
            .ok_or_else(|| internal_error(method))
    }

    /// Applies a notification to the state, then publishes what it changed.
    ///
    /// The state changes before the first `.await`. The message loop runs
    /// handlers concurrently but first polls them in the order the messages
    /// arrived, so this is what makes notifications take effect in order.
    /// Keep it so in every notification handler.
    async fn apply(&self, method: &str, f: impl FnOnce(&mut State) -> Changed + Send) {
        if let Some(changed) = self.attempt(method, || f(&mut write(&self.state))).await {
            self.publish(changed).await;
        }
    }

    /// The diagnostics of every file `changed` can have affected, under the
    /// name the client has for it.
    fn diagnose(&self, changed: &Changed) -> Vec<(Uri, Vec<Diagnostic>)> {
        let st = read(&self.state);
        if !st.scanned {
            return vec![];
        }
        let mut paths: BTreeSet<&Path> = changed.paths.iter().map(PathBuf::as_path).collect();
        let roots: HashSet<_> = changed
            .paths
            .iter()
            .filter_map(|p| classify(p).map(|l| l.root))
            .collect();
        if changed.defs {
            paths.extend(roots.iter().flat_map(|r| st.ws.paths_in_root(r)));
        }
        // A file that left the index has no diagnostics.
        let mut sets: Vec<_> = changed.closed.iter().map(|uri| (uri.clone(), vec![])).collect();
        for p in paths {
            let named = st.linked.get(p).cloned();
            let real = Uri::from_file_path(p);
            // One document must not show its problems under two names.
            if let (Some(_), Some(real)) = (&named, &real) {
                sets.push((real.clone(), vec![]));
            }
            if let Some(uri) = named.or(real) {
                sets.push((uri, st.ws.diagnostics(p)));
            }
        }
        sets
    }

    /// Publishes the diagnostics that differ from what was last published.
    async fn publish(&self, changed: Changed) {
        let mut published = self.published.lock().await;
        let Some(sets) = self
            .attempt("textDocument/publishDiagnostics", || self.diagnose(&changed))
            .await
        else {
            return;
        };
        for (uri, d) in sets {
            if published.get(&uri).map_or(d.is_empty(), |old| *old == d) {
                continue;
            }
            self.client.publish_diagnostics(uri.clone(), d.clone(), None).await;
            if d.is_empty() {
                published.remove(&uri);
            } else {
                published.insert(uri, d);
            }
        }
    }

    /// Asks the client to report changes on disk to the files the server indexes.
    async fn watch_files(&self) {
        let opts = DidChangeWatchedFilesRegistrationOptions {
            watchers: ["**/*.md", "**/contracts/**"]
                .map(|glob| FileSystemWatcher {
                    glob_pattern: GlobPattern::String(glob.into()),
                    kind: None,
                })
                .into(),
        };
        let reg = Registration {
            id: "speckit-ls-md".into(),
            method: "workspace/didChangeWatchedFiles".into(),
            register_options: serde_json::to_value(opts).ok(),
        };
        let _ = self.client.register_capability(vec![reg]).await;
    }

    /// Builds the first index on a blocking thread, so requests are answered
    /// meanwhile (FR-015), then swaps it in and publishes every diagnostic.
    async fn index(&self, roots: Vec<PathBuf>) {
        let scanned = tokio::task::spawn_blocking(move || {
            let mut ws = Workspace::new();
            let failed: Vec<String> = roots.iter().flat_map(|r| scan(&mut ws, r)).collect();
            (ws, failed)
        })
        .await;
        let (ws, failed) = scanned.unwrap_or_else(|e| (Workspace::new(), vec![format!("speckit-ls scan failed: {e}")]));
        for text in failed {
            self.client.log_message(MessageType::ERROR, text).await;
        }
        let adopt = || {
            let mut st = write(&self.state);
            let files = st.adopt(ws);
            (files, st.ws.file_count())
        };
        let Some((paths, indexed)) = self.attempt("initialized", adopt).await else {
            return;
        };
        self.client
            .log_message(MessageType::INFO, format!("speckit-ls indexed {indexed} files"))
            .await;
        self.publish(Changed {
            paths,
            ..Default::default()
        })
        .await;
    }
}

impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        let options = params.initialization_options.as_ref();
        let copy_prompt = options.is_some_and(|o| o["copyPrompt"] == true);
        let configure = || {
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
            let mut st = write(&self.state);
            st.roots = roots;
            st.copy_prompt = copy_prompt;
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
        };
        self.attempt("initialize", configure)
            .await
            .ok_or_else(|| internal_error("initialize"))?;
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
                definition_provider: Some(OneOf::Left(true)),
                references_provider: Some(OneOf::Left(true)),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                call_hierarchy_provider: Some(true.into()),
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
                // LSP has no request that copies text, so only a client that
                // says it does so is offered the action (research R6).
                code_action_provider: copy_prompt.then_some(CodeActionProviderCapability::Simple(true)),
                execute_command_provider: copy_prompt.then(|| ExecuteCommandOptions {
                    commands: vec![PROMPT.into()],
                    ..Default::default()
                }),
                ..Default::default()
            },
            server_info: Some(ServerInfo {
                name: "speckit-ls".into(),
                version: Some(env!("CARGO_PKG_VERSION").into()),
            }),
            ..Default::default()
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        let (roots, dynamic) = {
            let st = read(&self.state);
            (st.roots.clone(), st.watch_dynamic)
        };
        let this = self.clone();
        tokio::spawn(async move {
            // The registration is sent first, so the client reports changes
            // made during the scan. The scan doesn't wait for its answer.
            let watch = async {
                if dynamic {
                    this.watch_files().await;
                }
            };
            tokio::join!(watch, this.index(roots));
        });
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let Some(p) = path_of(&params.text_document.uri) else {
            return;
        };
        self.apply("textDocument/didOpen", |st| {
            st.open.insert(p.clone());
            let uri = params.text_document.uri;
            if uri.to_file_path().is_some_and(|named| *named != *p) {
                st.linked.insert(p.clone(), uri);
            }
            let defs = st.ws.update(&p, &params.text_document.text);
            Changed {
                paths: vec![p],
                defs,
                ..Default::default()
            }
        })
        .await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let Some(p) = path_of(&params.text_document.uri) else {
            return;
        };
        let Some(change) = params.content_changes.into_iter().last() else {
            return;
        };
        self.apply("textDocument/didChange", |st| {
            let defs = st.ws.update(&p, &change.text);
            Changed {
                paths: vec![p],
                defs,
                ..Default::default()
            }
        })
        .await;
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let Some(p) = path_of(&params.text_document.uri) else {
            return;
        };
        self.apply("textDocument/didClose", |st| {
            st.open.remove(&p);
            st.touch(&p);
            // Fall back to what is on disk.
            let defs = reload(&mut st.ws, &st.roots, &p);
            Changed {
                closed: st.linked.remove(&p),
                paths: vec![p],
                defs,
            }
        })
        .await;
    }

    async fn did_change_watched_files(&self, params: DidChangeWatchedFilesParams) {
        self.apply("workspace/didChangeWatchedFiles", |st| {
            let mut changed = Changed::default();
            for p in params.changes.iter().filter_map(|ev| path_of(&ev.uri)) {
                // The editor's text wins over the disk (FR-016).
                if st.open.contains(&p) {
                    continue;
                }
                st.touch(&p);
                changed.defs |= reload(&mut st.ws, &st.roots, &p);
                changed.paths.push(p);
            }
            changed
        })
        .await;
    }

    async fn goto_definition(&self, params: GotoDefinitionParams) -> Result<Option<GotoDefinitionResponse>> {
        let pp = params.text_document_position_params;
        let Some(p) = path_of(&pp.text_document.uri) else {
            return Ok(None);
        };
        self.answer("textDocument/definition", |st| {
            let locs = locations(st.ws.definition(&p, pp.position));
            (!locs.is_empty()).then_some(GotoDefinitionResponse::Array(locs))
        })
        .await
    }

    async fn references(&self, params: ReferenceParams) -> Result<Option<Vec<Location>>> {
        let pp = params.text_document_position;
        let Some(p) = path_of(&pp.text_document.uri) else {
            return Ok(None);
        };
        self.answer("textDocument/references", |st| {
            let declaration = params.context.include_declaration;
            let locs = locations(st.ws.references(&p, pp.position, declaration));
            (!locs.is_empty()).then_some(locs)
        })
        .await
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let pp = params.text_document_position_params;
        let Some(p) = path_of(&pp.text_document.uri) else {
            return Ok(None);
        };
        self.answer("textDocument/hover", |st| {
            st.ws.hover(&p, pp.position).map(|(value, range)| Hover {
                contents: HoverContents::Markup(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value,
                }),
                range: Some(range),
            })
        })
        .await
    }

    async fn prepare_call_hierarchy(
        &self,
        params: CallHierarchyPrepareParams,
    ) -> Result<Option<Vec<CallHierarchyItem>>> {
        let pp = params.text_document_position_params;
        let Some(p) = path_of(&pp.text_document.uri) else {
            return Ok(None);
        };
        self.answer("textDocument/prepareCallHierarchy", |st| {
            let items = walk::start(&st.ws, &p, pp.position).into_iter();
            let items: Vec<_> = items.filter_map(hierarchy_item).collect();
            (!items.is_empty()).then_some(items)
        })
        .await
    }

    async fn incoming_calls(
        &self,
        params: CallHierarchyIncomingCallsParams,
    ) -> Result<Option<Vec<CallHierarchyIncomingCall>>> {
        self.answer("callHierarchy/incomingCalls", |st| {
            let steps = node_of(&st.ws, &params.item).map(|start| match start {
                Node::Entity(id) => walk::citing(&st.ws, &id),
                Node::Feature(dir) => walk::citing_feature(&st.ws, &dir).0,
                Node::Contract(path) => walk::citing_contract(&st.ws, &path),
                Node::Section | Node::Code => vec![],
            });
            let call = |s: Step| {
                Some(CallHierarchyIncomingCall {
                    from: hierarchy_item(s.item)?,
                    from_ranges: s.citations.into_iter().map(|(_, r)| r).collect(),
                })
            };
            Some(steps.into_iter().flatten().filter_map(call).collect())
        })
        .await
    }

    async fn outgoing_calls(
        &self,
        params: CallHierarchyOutgoingCallsParams,
    ) -> Result<Option<Vec<CallHierarchyOutgoingCall>>> {
        self.answer("callHierarchy/outgoingCalls", |st| {
            let title = params.item.selection_range;
            let file = path_of(&params.item.uri)?;
            let steps = node_of(&st.ws, &params.item).and_then(|start| match start {
                Node::Entity(id) => {
                    let d = walk::definition(&st.ws, &id, &file, title.start.line)?;
                    Some(walk::cited(&st.ws, d))
                }
                Node::Feature(dir) => Some(walk::cited_by_feature(&st.ws, &dir).0),
                Node::Contract(path) => Some(walk::cited_by_contract(&st.ws, &path)),
                Node::Section | Node::Code => None,
            });
            // A client reads the ranges in the start's file. A citation in
            // another file of a feature is given as the feature's title.
            let ranges = |s: Vec<(PathBuf, Range)>| {
                let place = |(p, r)| if p == file { r } else { title };
                let mut ranges: Vec<Range> = s.into_iter().map(place).collect();
                ranges.sort_by_key(|r| (r.start.line, r.start.character));
                ranges.dedup();
                ranges
            };
            let call = |s: Step| {
                Some(CallHierarchyOutgoingCall {
                    to: hierarchy_item(s.item)?,
                    from_ranges: ranges(s.citations),
                })
            };
            Some(steps.into_iter().flatten().filter_map(call).collect())
        })
        .await
    }

    async fn code_action(&self, params: CodeActionParams) -> Result<Option<CodeActionResponse>> {
        let (uri, at, context) = (params.text_document.uri, params.range.start, params.context);
        // The action is of no kind, and shows only when someone looks for one.
        let automatic = context.trigger_kind == Some(CodeActionTriggerKind::AUTOMATIC);
        let Some(p) = path_of(&uri).filter(|_| context.only.is_none() && !automatic) else {
            return Ok(None);
        };
        self.answer("textDocument/codeAction", |st| {
            st.asked_at(&p, at.line).filter(|_| st.copy_prompt)?;
            let title = "What could a change here affect?";
            Some(vec![CodeActionOrCommand::CodeAction(CodeAction {
                title: title.into(),
                command: Some(Command {
                    title: title.into(),
                    command: PROMPT.into(),
                    arguments: Some(vec![serde_json::json!(uri), serde_json::json!(at)]),
                }),
                ..Default::default()
            })])
        })
        .await
    }

    async fn execute_command(&self, params: ExecuteCommandParams) -> Result<Option<LSPAny>> {
        if params.command != PROMPT {
            return Err(Error::invalid_params(format!("unknown command {}", params.command)));
        }
        let args = serde_json::from_value(params.arguments.into());
        let (uri, at): (Uri, Position) = args.map_err(|e| Error::invalid_params(e.to_string()))?;
        let Some(p) = path_of(&uri) else { return Ok(None) };
        self.answer("workspace/executeCommand", |st| {
            let start = st.asked_at(&p, at.line)?;
            let base = st.project(&st.ws.loc(&p)?.root);
            Some(prompt(&st.ws, base, &start.node, None).into())
        })
        .await
    }

    async fn symbol(&self, params: WorkspaceSymbolParams) -> Result<Option<WorkspaceSymbolResponse>> {
        self.answer("workspace/symbol", |st| {
            let symbols = st.ws.find_symbols(&params.query).into_iter().filter_map(|s| {
                #[allow(deprecated)] // `deprecated` has no default to fall back on
                Some(SymbolInformation {
                    name: s.name,
                    kind: symbol_kind(s.kind),
                    tags: None,
                    deprecated: None,
                    location: location(&s.path, s.range)?,
                    container_name: Some(s.feature),
                })
            });
            Some(WorkspaceSymbolResponse::Flat(symbols.collect()))
        })
        .await
    }

    async fn completion(&self, params: CompletionParams) -> Result<Option<CompletionResponse>> {
        let pp = params.text_document_position;
        let Some(p) = path_of(&pp.text_document.uri) else {
            return Ok(None);
        };
        self.answer("textDocument/completion", |st| {
            // The server filters; ask again on every keystroke (research R3).
            Some(CompletionResponse::List(CompletionList {
                is_incomplete: true,
                items: st.ws.completion(&p, pp.position, st.label_details),
            }))
        })
        .await
    }

    async fn completion_resolve(&self, item: CompletionItem) -> Result<CompletionItem> {
        self.answer("completionItem/resolve", |st| st.ws.completion_resolve(item))
            .await
    }
}

pub async fn run_stdio() {
    let (service, socket) = LspService::new(|client| Backend {
        client,
        state: Arc::default(),
        published: Arc::default(),
    });
    Server::new(tokio::io::stdin(), tokio::io::stdout(), socket)
        .serve(service)
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_turns_a_panic_into_an_internal_error() {
        assert_eq!(guard(|| 7), Ok(7));
        assert_eq!(guard(|| -> () { panic!("static") }), Err("static".into()));
        let n = 3;
        assert_eq!(guard(|| -> () { panic!("formatted {n}") }), Err("formatted 3".into()));
        let e = internal_error("textDocument/hover");
        assert_eq!(e.code.code(), -32603);
        assert_eq!(e.message, "speckit-ls internal error in textDocument/hover");
    }

    #[test]
    fn guard_leaves_a_poisoned_lock_usable() {
        let state = RwLock::new(State::default());
        let spec = Path::new("/r/specs/001-a/spec.md");
        write(&state).ws.update(spec, "- **FR-001**: x\n");
        let panicked = guard(|| {
            let _held = write(&state);
            panic!("in a handler");
        });
        assert!(panicked.is_err() && state.is_poisoned());
        assert_eq!(read(&state).ws.text(spec), Some("- **FR-001**: x\n"));
        write(&state).ws.update(spec, "- **FR-002**: y\n");
        assert_eq!(read(&state).ws.text(spec), Some("- **FR-002**: y\n"));
    }

    fn temp_root() -> PathBuf {
        let d = std::env::temp_dir().join(format!("speckit-ls-adopt-{}", std::process::id()));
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
