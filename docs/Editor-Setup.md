# Editor Setup

Download `speckit-ls` for your platform from the
[latest release](https://github.com/blehrer/speckit-ls/releases/latest), or `cargo install --git https://github.com/blehrer/speckit-ls`.

## Neovim (0.11+)

speckit-ls uses Neovim's built-in LSP client (`vim.lsp.config` and
`vim.lsp.enable`); no plugin manager or nvim-lspconfig is needed. Pick one:

**1. Config only, no clone.** In `init.lua`:

```lua
vim.lsp.config('speckit_ls', {
  cmd = { 'speckit-ls' },
  filetypes = { 'markdown' },
  root_markers = { '.specify', 'specs', '.git' },
  -- Completion as you type; leave this out if a completion plugin does it.
  on_attach = function(client, bufnr)
    vim.lsp.completion.enable(true, client.id, bufnr, { autotrigger = true })
  end,
})
vim.lsp.enable('speckit_ls')
```

Or copy [`editors/nvim/lsp/speckit_ls.lua`](../editors/nvim/lsp/speckit_ls.lua)
into `~/.config/${NVIM_APPNAME:-nvim}/lsp/` and keep only the `vim.lsp.enable('speckit_ls')`
line: Neovim reads configs from `lsp/` on `runtimepath`.

If a completion plugin (nvim-cmp, blink.cmp) already asks language servers
for items, leave out `on_attach` so the menu does not open twice. With
options 2 and 3, which use the bundled config, override it:
`vim.lsp.config('speckit_ls', { on_attach = function() end })`.

**2. Clone the repo onto `runtimepath`.** In `init.lua`:

```lua
vim.opt.rtp:append('/path/to/speckit-ls/editors/nvim')
```

At startup Neovim sources `plugin/speckit_ls.lua`, which calls
`vim.lsp.enable('speckit_ls')`, and finds the config in `lsp/`. This is the
setup the e2e test uses. Set `vim.g.speckit_ls_cmd` if the binary is not on
`PATH`, and `vim.g.speckit_ls_autostart = false` to call `vim.lsp.enable`
yourself.

**3. A plugin manager.** The runtime files are in `editors/nvim`, not at the
repo root, so add that folder to `runtimepath` and call `vim.lsp.enable`
yourself: a manager may source `plugin/` before your config adds the folder.
With lazy.nvim:

```lua
{ 'blehrer/speckit-ls', config = function(plugin)
    vim.opt.rtp:append(plugin.dir .. '/editors/nvim')
    vim.lsp.enable('speckit_ls')
  end }
```

Default keys work: `K` hovers, `Ctrl-]` jumps to a definition, `grr` lists
references, `]d` moves between diagnostics. Completion opens as you type an
id after `:`, `-` or a digit; `Ctrl-x Ctrl-o` asks for it anywhere.
`:lua vim.lsp.buf.workspace_symbol('FR-003')` lists that id's definitions in
every feature.

`:lua vim.lsp.buf.incoming_calls()` lists what cites the requirement, story,
task or entity at the cursor, and `outgoing_calls()` what it cites
([more below](#follow-citations)). `gra` on one of them offers "What could a
change here affect?" ([more below](#ask-what-a-change-could-affect)). To give
the first two keys:

```lua
vim.keymap.set('n', 'grc', vim.lsp.buf.incoming_calls)
vim.keymap.set('n', 'gro', vim.lsp.buf.outgoing_calls)
```

**Test:** `mise run test:nvim` (headless), or `mise run test:nvim --container`,
which runs the same test inside the VHS image and records the GIF in [the docs index](README.md). The container needs an x86_64 Linux host, since it runs the host's server build; elsewhere, use the headless test.

## VS Code

Install the `.vsix` for your platform from the release. It bundles the
server. To use another binary, set `speckit-ls.serverPath`. "Go to Symbol in
Workspace" (`Ctrl+T`, `Cmd+T` on a Mac) finds a definition by its id.
"Show Call Hierarchy" (`Shift+Alt+H`) opens a tree of what cites the item at
the cursor; the button at its top turns it round to what the item cites
([more below](#follow-citations)). "Quick Fix" (`Ctrl+.`, `Cmd+.` on a Mac)
offers "What could a change here affect?"
([more below](#ask-what-a-change-could-affect)).

**Test:** `mise run test:vscode` launches VS Code on `tests/fixtures` with a
fresh profile and checks diagnostics, definition, hover, references,
accepting a completion, finding a symbol, copying a prompt and a walk of two
steps.

## Specs in a repository of their own

If the code and the specs are two repositories, commit a link named `specs` in
the code's repository that leads to the specs' `specs/` directory:

```sh
ln -s ../plans/specs specs   # app/ and plans/ are cloned side by side
```

![app/specs links to plans/specs; check and find-references join the two](media/specs-link-demo.gif)

- **The link must lead to a directory named `specs`**, not to one of another
  name.
- **`speckit-ls check .`** in the code's repository reports that repository's
  files only. `speckit-ls check specs` reports the specs.
- **Neovim** opens a linked spec by its real path. The bundled config still
  puts it in the code's project if you start Neovim in the code's repository,
  or change to it, first. With option 1 above, copy the bundled config instead
  of the short one.
- **Run commands from the code's repository.** Inside the linked directory
  they see the specs alone, and leave out citations in code.
- **After you update the specs repository** (`git pull`), restart the server
  if only the code's folder is open in the editor: changes on disk outside
  that folder may not reach it.
- **Not in `.gitignore`**: an ignored link is used only if code cites the specs.
- **On Windows**, Git makes links only with `core.symlinks` on. speckit-ls's
  tests of links run on Linux and macOS.

Without a link, a specs repository cloned as `specs/`, inside the code's
repository or beside it, works too.

## Follow citations

Before you change something, ask what cites it, then what cites that. Editors
call this the call hierarchy.

- **Start** on an id, or anywhere in the text of a requirement, story, task,
  checklist item or data-model entity. On a citation, you start at what it
  names.
- **Start on a whole feature** from the title of its `spec.md`, or from the
  number in `003:FR-001`. You get only what is in other features, with the ids
  it touches: `→ FR-001`. This is empty where features seldom write each
  other's number, which is common.
- **Start on a contract** from any path to it, or from the title of a Markdown
  one.
- **Each line is an item**, not a place: the task or requirement that holds
  the citation, or the heading or code file if it is in none. Headings and
  code files end the walk. A [contract](Reference-Syntax.md#contracts) is one
  item, and the walk goes on from it to what names the file.
- **In Neovim**, opening a line of the list puts the cursor on the citation.
  Press `^` before you ask again, to go on from the item that holds it. In a
  contract, press `gg` to go to its title.
- **`(ambiguous)`** marks an item whose citation matches more than one
  definition, such as a bare `FR-007` in a code comment.

The walk knows only what is cited. An empty list does not mean that nothing
depends on the item.

## Ask what a change could affect

Some of what depends on an item never cites it, and judging that takes
reading. The code action "What could a change here affect?" copies a prompt for
your assistant: the item, what cites it, places that may be related, and the
questions to answer. Paste it into an assistant that can read the repository.

![pick the action on a requirement, then paste the prompt](media/prompt-demo.gif)

- **Where:** anywhere in the text of a requirement, story, task, checklist item or
  data-model entity, or on the title of a `spec.md` for the whole feature.
- **When:** only when you ask for actions. It shows no light bulb and adds nothing
  to hover or references. It is not offered until the first index is done.
- **Unsaved edits count**, in every open document.
- **Nothing is sent anywhere.** The prompt goes to the clipboard, and in Neovim
  also to the unnamed register, so `p` pastes it.
- **In Neovim** this needs the bundled config: with option 1 above, copy
  [`speckit_ls.lua`](../editors/nvim/lsp/speckit_ls.lua) instead of the short
  one. A client of your own opts in as the
  [contract](../specs/006-related-places/contracts/related.md#the-editor) says.

From a terminal, `speckit-ls related REF --prompt` prints the same text.
