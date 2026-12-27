import * as fs from 'fs';
import * as path from 'path';
import * as vscode from 'vscode';
import { LanguageClient, LanguageClientOptions, ServerOptions } from 'vscode-languageclient/node';

let client: LanguageClient | undefined;

/** Setting, then $SPECKIT_LS, then the binary bundled under server/, then PATH. */
function serverPath(context: vscode.ExtensionContext): string {
  const configured = vscode.workspace.getConfiguration('speckit-ls').get<string>('serverPath') || process.env.SPECKIT_LS;
  if (configured) {
    return configured;
  }
  const exe = process.platform === 'win32' ? 'speckit-ls.exe' : 'speckit-ls';
  const bundled = context.asAbsolutePath(path.join('server', exe));
  return fs.existsSync(bundled) ? bundled : exe;
}

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  const command = serverPath(context);
  const serverOptions: ServerOptions = { run: { command }, debug: { command } };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ scheme: 'file', language: 'markdown' }],
    // The code action "What could a change here affect?" answers a prompt for
    // the person's assistant, which only the editor can copy.
    initializationOptions: { copyPrompt: true },
    middleware: {
      executeCommand: async (command, args, next) => {
        const text = await next(command, args);
        if (command !== 'speckit-ls.prompt') {
          return text;
        }
        if (typeof text === 'string') {
          await vscode.env.clipboard.writeText(text);
          void vscode.window.showInformationMessage('Prompt copied. Paste it to your assistant.');
        } else {
          void vscode.window.showWarningMessage('No prompt copied: the item is gone.');
        }
        return text;
      },
    },
    synchronize: { fileEvents: vscode.workspace.createFileSystemWatcher('{**/*.md,**/contracts/**}') },
  };
  client = new LanguageClient('speckit-ls', 'speckit-ls', serverOptions, clientOptions);
  await client.start();
  context.subscriptions.push({ dispose: () => void client?.stop() });
}

export async function deactivate(): Promise<void> {
  await client?.stop();
}
