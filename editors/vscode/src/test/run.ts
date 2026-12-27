// Launches VS Code on tests/fixtures with this extension and runs e2e.ts.
import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { runTests } from '@vscode/test-electron';

async function main(): Promise<void> {
  const extensionDevelopmentPath = path.resolve(__dirname, '../..');
  const repo = path.resolve(extensionDevelopmentPath, '../..');
  // A fresh profile per run, so no setting from an earlier run leaks in.
  const userData = fs.mkdtempSync(path.join(os.tmpdir(), 'speckit-ls-vscode-'));
  await runTests({
    // A locally installed VS Code, where downloading one is not possible.
    vscodeExecutablePath: process.env.VSCODE_EXECUTABLE || undefined,
    extensionDevelopmentPath,
    extensionTestsPath: path.resolve(__dirname, 'e2e'),
    launchArgs: [path.join(repo, 'tests/fixtures'), '--disable-extensions', '--disable-workspace-trust', '--no-sandbox', '--disable-gpu', `--user-data-dir=${userData}`],
    extensionTestsEnv: { SPECKIT_LS_REPO: repo, SPECKIT_LS: process.env.SPECKIT_LS ?? path.join(repo, 'target/release/speckit-ls') },
  });
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
