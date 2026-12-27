// Runs inside the VS Code extension host. Throws on the first failed check.
import * as assert from 'assert';
import * as path from 'path';
import * as vscode from 'vscode';

const repo = process.env.SPECKIT_LS_REPO!;
const specs = path.join(repo, 'tests/fixtures/specs/001-photo-albums');

async function waitFor<T>(what: string, f: () => T | undefined | Promise<T | undefined>, ms = 20000): Promise<T> {
  const end = Date.now() + ms;
  for (;;) {
    const v = await f();
    if (v) {
      return v;
    }
    if (Date.now() > end) {
      throw new Error(`timed out waiting for ${what}`);
    }
    await new Promise((r) => setTimeout(r, 100));
  }
}

function positionOf(doc: vscode.TextDocument, needle: string): vscode.Position {
  const offset = doc.getText().indexOf(needle);
  assert.ok(offset >= 0, `${needle} not found`);
  return doc.positionAt(offset);
}

export async function run(): Promise<void> {
  const tasks = await vscode.workspace.openTextDocument(path.join(specs, 'tasks.md'));
  await vscode.window.showTextDocument(tasks);

  const diags = await waitFor('diagnostics', () => {
    const d = vscode.languages.getDiagnostics(tasks.uri);
    return d.length >= 4 ? d : undefined;
  });
  const codes = diags.map((d) => String(d.code)).sort();
  assert.deepStrictEqual(codes, ['ambiguous', 'undefined', 'undefined-parent', 'undefined-parent']);
  console.log('ok   diagnostics', codes.join(', '));

  const defs = await vscode.commands.executeCommand<vscode.Location[]>(
    'vscode.executeDefinitionProvider', tasks.uri, positionOf(tasks, 'FR-001'));
  assert.ok(defs.some((l) => l.uri.fsPath === path.join(specs, 'spec.md')), JSON.stringify(defs));
  console.log('ok   definition');

  const hovers = await vscode.commands.executeCommand<vscode.Hover[]>(
    'vscode.executeHoverProvider', tasks.uri, positionOf(tasks, 'US1]'));
  const text = hovers.flatMap((h) => h.contents.map((c) => (typeof c === 'string' ? c : c.value))).join('\n');
  assert.ok(text.includes('Browse albums'), text);
  console.log('ok   hover');

  const spec = await vscode.workspace.openTextDocument(path.join(specs, 'spec.md'));
  const refs = await vscode.commands.executeCommand<vscode.Location[]>(
    'vscode.executeReferenceProvider', spec.uri, positionOf(spec, 'FR-002'));
  // Five citations plus the declaration (VS Code asks with includeDeclaration).
  assert.strictEqual(refs.length, 6, JSON.stringify(refs.map((r) => r.uri.fsPath)));
  console.log('ok   references');

  // A path to a contract (spec 008).
  const plan = await vscode.workspace.openTextDocument(path.join(specs, 'plan.md'));
  const contract = await vscode.commands.executeCommand<vscode.Location[]>(
    'vscode.executeDefinitionProvider', plan.uri, positionOf(plan, 'the contract]'));
  assert.deepStrictEqual(contract.map((l) => l.uri.fsPath), [path.join(specs, 'contracts', 'albums.ts')]);
  console.log('ok   definition of a contract');

  const symbols = await vscode.commands.executeCommand<vscode.SymbolInformation[]>(
    'vscode.executeWorkspaceSymbolProvider', '001:FR-002');
  assert.ok(symbols.some((s) => s.name === '001:FR-002' && s.location.uri.fsPath === spec.uri.fsPath),
    JSON.stringify(symbols));
  console.log('ok   symbol');

  // The code action (spec 006): picking it copies the prompt.
  const at = positionOf(spec, 'FR-002');
  const actions = await vscode.commands.executeCommand<vscode.CodeAction[]>(
    'vscode.executeCodeActionProvider', spec.uri, new vscode.Range(at, at));
  const ask = actions.find((a) => a.title === 'What could a change here affect?');
  assert.ok(ask?.command, JSON.stringify(actions));
  await vscode.env.clipboard.writeText('');
  await vscode.commands.executeCommand(ask.command.command, ...(ask.command.arguments ?? []));
  const prompt = await vscode.env.clipboard.readText();
  assert.ok(prompt.startsWith('What could a change to 001:FR-002 affect?\n') && prompt.includes('## Questions'), prompt);
  console.log('ok   code action copies the prompt');

  // The citation walk (spec 005): what cites a requirement, then what cites
  // that. The names are the only thing asked for on the way.
  const [start] = await vscode.commands.executeCommand<vscode.CallHierarchyItem[]>(
    'vscode.prepareCallHierarchy', spec.uri, positionOf(spec, 'FR-002'));
  const citing = async (item: vscode.CallHierarchyItem, name: string) => {
    const calls = await vscode.commands.executeCommand<vscode.CallHierarchyIncomingCall[]>(
      'vscode.provideIncomingCalls', item);
    const call = calls.find((c) => c.from.name.startsWith(name));
    assert.ok(call, `${name} not in ${JSON.stringify(calls.map((c) => c.from.name))}`);
    return call.from;
  };
  const task = await citing(start, '001:T002 ');
  await citing(task, 'code/sample.ts');
  console.log('ok   citation walk of two steps');

  // From a whole feature: the title of its spec.
  const [feature] = await vscode.commands.executeCommand<vscode.CallHierarchyItem[]>(
    'vscode.prepareCallHierarchy', spec.uri, new vscode.Position(0, 0));
  assert.ok(feature.name.startsWith('001-photo-albums'), feature.name);
  const outside = await vscode.commands.executeCommand<vscode.CallHierarchyIncomingCall[]>(
    'vscode.provideIncomingCalls', feature);
  const names = outside.map((c) => c.from.name);
  assert.ok(names.length > 0 && names.every((n) => n.includes('→') && !n.startsWith('001')), JSON.stringify(names));
  console.log('ok   citation walk from a feature');

  // Completion through the editor's own suggest widget: type a prefix,
  // open the widget, accept the first item. The edit is never saved.
  const sharing = await vscode.workspace.openTextDocument(path.join(repo, 'tests/fixtures/specs/002-sharing/spec.md'));
  const editor = await vscode.window.showTextDocument(sharing);
  const line = sharing.lineCount;
  await editor.edit((e) => e.insert(new vscode.Position(line - 1, sharing.lineAt(line - 1).text.length), '\nAlso 001:FR-0'));
  const end = sharing.lineAt(line).range.end;
  editor.selection = new vscode.Selection(end, end);
  const list = await waitFor('completion items', async () => {
    const l = await vscode.commands.executeCommand<vscode.CompletionList>(
      'vscode.executeCompletionItemProvider', sharing.uri, end);
    const labels = l.items.map((i) => (typeof i.label === 'string' ? i.label : i.label.label));
    return labels.includes('001:FR-001') ? l : undefined;
  });
  console.log('ok   completion offers', list.items.length, 'items');
  const inserted = await waitFor('an accepted suggestion', async () => {
    await vscode.commands.executeCommand('editor.action.triggerSuggest');
    await new Promise((r) => setTimeout(r, 500));
    await vscode.commands.executeCommand('acceptSelectedSuggestion');
    const text = sharing.lineAt(line).text;
    return text !== 'Also 001:FR-0' ? text : undefined;
  });
  assert.strictEqual(inserted, 'Also 001:FR-001');
  console.log('ok   accepting the first suggestion inserts', inserted);
  await vscode.commands.executeCommand('workbench.action.revertAndCloseActiveEditor');
}
