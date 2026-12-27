-- Headless end-to-end test: nvim --headless -u editors/nvim/test/init.lua -l editors/nvim/test/e2e.lua
local repo = vim.fn.fnamemodify(debug.getinfo(1, 'S').source:sub(2), ':p:h:h:h:h')
local specs = repo .. '/tests/fixtures/specs/001-photo-albums/'
local failures = 0

local function check(name, ok, detail)
  io.stdout:write(('%s %s%s\n'):format(ok and 'ok  ' or 'FAIL', name, ok and '' or (': ' .. vim.inspect(detail))))
  if not ok then failures = failures + 1 end
end

local function find(pattern)
  vim.api.nvim_win_set_cursor(0, { 1, 0 })
  local pos = vim.fn.searchpos('\\V' .. vim.fn.escape(pattern, '\\'), 'cW')
  assert(pos[1] > 0, 'not found: ' .. pattern)
  vim.api.nvim_win_set_cursor(0, { pos[1], pos[2] - 1 })
  return pos[1] - 1
end

local function request(method, params)
  local res = vim.lsp.buf_request_sync(0, method, params, 5000) or {}
  for _, r in pairs(res) do
    if r.result then return r.result end
  end
end

local function at()
  local params = vim.lsp.util.make_position_params(0, 'utf-16')
  return params
end

-- test:nvim and the Dockerfile set NVIM_APPNAME: Neovim's own paths must
-- follow it, and no default (nvim) config may sit on runtimepath.
local appname = vim.env.NVIM_APPNAME
local paths = { config = vim.fn.stdpath('config'), data = vim.fn.stdpath('data'), state = vim.fn.stdpath('state') }
local isolated = appname ~= nil and appname ~= '' and appname ~= 'nvim'
for _, path in pairs(paths) do
  isolated = isolated and vim.fs.basename(path) == appname
end
-- The default app's directories, e.g. ~/.config/nvim and ~/.local/share/nvim.
local default = { vim.fs.dirname(paths.config) .. '/nvim', vim.fs.dirname(paths.data) .. '/nvim' }
for _, dir in ipairs(vim.api.nvim_list_runtime_paths()) do
  for _, d in ipairs(default) do
    if dir == d or vim.startswith(dir, d .. '/') then isolated = false end
  end
end
check(('runs under NVIM_APPNAME=%s, no user config on runtimepath'):format(appname), isolated,
  { NVIM_APPNAME = appname, paths = paths, rtp = vim.api.nvim_list_runtime_paths() })

vim.cmd.edit(specs .. 'tasks.md')
local attached = vim.wait(10000, function() return #vim.lsp.get_clients({ bufnr = 0, name = 'ledger_lsp' }) > 0 end, 50)
check('client attaches to a SpecKit markdown file', attached)

local got_diags = vim.wait(10000, function() return #vim.diagnostic.get(0) >= 4 end, 50)
local codes = {}
for _, d in ipairs(vim.diagnostic.get(0)) do codes[#codes + 1] = d.code end
table.sort(codes)
check('diagnostics: undefined, undefined-parent, ambiguous', got_diags
  and vim.deep_equal(codes, { 'ambiguous', 'undefined', 'undefined-parent', 'undefined-parent' }), codes)

find('FR-001')
local def = request('textDocument/definition', at())
local loc = def and (def[1] or def)
check('definition of FR-001 opens spec.md', loc and loc.uri:match('001%-photo%-albums/spec%.md$') ~= nil, def)

find('US1]')
local hover = request('textDocument/hover', at())
check('hover on [US1] shows the story', hover and hover.contents.value:find('Browse albums', 1, true) ~= nil, hover)

vim.cmd.edit(specs .. 'spec.md')
vim.wait(2000, function() return #vim.lsp.get_clients({ bufnr = 0, name = 'ledger_lsp' }) > 0 end, 50)
find('FR-002')
local p = at()
p.context = { includeDeclaration = false }
local refs = request('textDocument/references', p) or {}
check('references of FR-002 span five files', #refs == 5, refs)

-- The code action (spec 006), as gra runs it: the prompt is in the register.
vim.fn.setreg('"', '')
vim.lsp.buf.code_action({
  filter = function(a) return a.title == 'What could a change here affect?' end,
  apply = true,
})
vim.wait(5000, function() return vim.fn.getreg('"') ~= '' end, 20)
local prompt = vim.fn.getreg('"')
check('the code action copies the prompt for FR-002',
  vim.startswith(prompt, 'What could a change to 001:FR-002 affect?\n')
  and prompt:find('## What cites it', 1, true) ~= nil and prompt:find('## Questions', 1, true) ~= nil, prompt)

-- A path to a contract (spec 008).
vim.cmd.edit(specs .. 'plan.md')
vim.wait(2000, function() return #vim.lsp.get_clients({ bufnr = 0, name = 'ledger_lsp' }) > 0 end, 50)
find('the contract]')
local contract = request('textDocument/definition', at())
local opened = contract and (contract[1] or contract)
check('definition of a contract path opens the contract',
  opened and opened.uri:match('001%-photo%-albums/contracts/albums%.ts$') ~= nil, contract)

-- The citation walk (spec 005), with Neovim's own command and quickfix list.
-- A step leaves the cursor on the citation; `^` moves it to the item that
-- cites, so the next step goes on from there.
local function incoming()
  vim.fn.setqflist({}, 'r', { title = 'none', items = {} })
  vim.lsp.buf.incoming_calls()
  vim.wait(5000, function() return vim.fn.getqflist({ title = 0 }).title == 'LSP call hierarchy' end, 20)
  vim.cmd.cclose()
  local names = {}
  for _, item in ipairs(vim.fn.getqflist()) do names[#names + 1] = item.text end
  return names
end
vim.cmd.edit(repo .. '/tests/walk/specs/001-billing/spec.md')
vim.wait(10000, function() return #vim.lsp.get_clients({ bufnr = 0, name = 'ledger_lsp' }) > 0 end, 50)
find('FR-001**')
local step
local function citing(name)
  for i, n in ipairs(step) do
    if vim.startswith(n, name .. ' ') then return i end
  end
end
-- The first index of this second workspace may still be running.
vim.wait(10000, function()
  step = incoming()
  return citing('002:FR-001') ~= nil
end, 100)
check('what cites 001:FR-001 includes 002:FR-001', citing('002:FR-001') ~= nil, step)
if citing('002:FR-001') then
  vim.cmd('silent cc ' .. citing('002:FR-001'))
  vim.cmd.normal({ '^', bang = true })
  vim.wait(5000, function() return #vim.lsp.get_clients({ bufnr = 0, name = 'ledger_lsp' }) > 0 end, 50)
  step = incoming()
  check('a second step reaches 002:T001', vim.deep_equal(step, { '002:T001 Build the list for FR-001' }), step)
end
-- From a whole feature: the title of its spec.
vim.cmd.edit(repo .. '/tests/walk/specs/003-reports/spec.md')
vim.wait(10000, function() return #vim.lsp.get_clients({ bufnr = 0, name = 'ledger_lsp' }) > 0 end, 50)
vim.api.nvim_win_set_cursor(0, { 1, 0 })
step = incoming()
check('what cites feature 003 is in the other two', #step == 2
  and vim.startswith(step[1], '001:FR-002 ') and vim.endswith(step[1], '→ FR-001')
  and vim.startswith(step[2], '002:T002 ') and vim.endswith(step[2], '→ FR-002'), step)

-- Specs in a repository of their own, behind a link named specs.
local top = vim.uv.fs_realpath(vim.fn.fnamemodify(vim.fn.tempname(), ':h')) .. '/apart'
vim.fn.mkdir(top .. '/app/src', 'p')
vim.fn.mkdir(top .. '/app/.git', 'p')
vim.fn.mkdir(top .. '/plans/specs/001-a', 'p')
vim.fn.writefile({ '- **FR-001**: Stores samples' }, top .. '/plans/specs/001-a/spec.md')
vim.fn.writefile({ '// 001:FR-001' }, top .. '/app/src/main.ts')
vim.uv.fs_symlink('../plans/specs', top .. '/app/specs')
vim.cmd.cd(top .. '/app')
vim.cmd.edit('specs/001-a/spec.md')
vim.wait(10000, function() return #vim.lsp.get_clients({ bufnr = 0, name = 'ledger_lsp' }) > 0 end, 50)
local linked = vim.lsp.get_clients({ bufnr = 0, name = 'ledger_lsp' })[1]
check('a linked spec belongs to the project in the working directory',
  linked and linked.root_dir == top .. '/app', linked and linked.root_dir)
find('FR-001')
local cited = vim.tbl_extend('force', at(), { context = { includeDeclaration = false } })
local apart = {}
vim.wait(10000, function()
  apart = request('textDocument/references', cited) or {}
  return #apart > 0
end, 100)
check('references from a linked spec include the code',
  #apart == 1 and vim.uri_to_fname(apart[1].uri) == top .. '/app/src/main.ts', apart)
vim.cmd.cd(repo)

-- Completion: typed keys only run in Neovim's main loop, which this script
-- holds, so a second Neovim with the same config does the typing over RPC.
local child = vim.fn.jobstart({ vim.v.progpath, '--embed', '--headless', '-u', repo .. '/editors/nvim/test/init.lua' }, { rpc = true })
local function remote(fn, ...) return vim.rpcrequest(child, fn, ...) end
local function remote_lua(code) return remote('nvim_exec_lua', code, {}) end
remote('nvim_command', 'edit ' .. repo .. '/tests/fixtures/specs/002-sharing/spec.md')
local child_attached = vim.wait(10000, function()
  return remote_lua("return #vim.lsp.get_clients({ bufnr = 0, name = 'ledger_lsp' })") > 0
end, 50)
check('completion: client attaches in a second instance', child_attached)
vim.wait(1000, function() return remote_lua("return vim.lsp.get_clients({ bufnr = 0 })[1].initialized") end, 50)
remote('nvim_set_option_value', 'completeopt', 'menu,menuone,noselect', {})
remote('nvim_input', 'GoAlso 001:FR-0')
local menu = vim.wait(5000, function() return remote('nvim_call_function', 'pumvisible', {}) == 1 end, 20)
check('completion menu opens on a typed prefix', menu)
remote('nvim_input', '<C-n><C-y><Esc>')
vim.wait(3000, function() return remote('nvim_get_mode').mode == 'n' end, 20)
local inserted
vim.wait(2000, function()
  inserted = remote('nvim_get_current_line')
  return inserted == 'Also 001:FR-001'
end, 20)
check('accepting the first item inserts 001:FR-001', inserted == 'Also 001:FR-001', inserted)
vim.rpcnotify(child, 'nvim_command', 'qa!')
vim.fn.jobwait({ child }, 2000)

io.stdout:write(failures == 0 and 'PASS\n' or ('FAILED ' .. failures .. '\n'))
vim.cmd(failures == 0 and 'qa!' or 'cq!')
