// Runs inside the VS Code extension host. Throws on the first failed check.
import * as assert from 'assert';
import * as path from 'path';
import * as vscode from 'vscode';

const repo = process.env.LEDGER_REPO!;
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
}
