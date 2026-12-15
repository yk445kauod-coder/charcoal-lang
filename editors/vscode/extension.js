const fs = require("fs");
const path = require("path");
const vscode = require("vscode");

function logoPath() {
  const beside = path.join(__dirname, "cortex-logo.txt");
  return fs.existsSync(beside) ? beside : path.join(__dirname, "..", "cortex-logo.txt");
}

const LOGO = fs.readFileSync(logoPath(), "utf8");
const EXTENSION_ID = "cortex-lang.cortex-language";

let client;
let statusBar;

function config() {
  return vscode.workspace.getConfiguration("cortex");
}

function cortexPath() {
  return config().get("path", "cortex");
}

function quote(value) {
  return /\s/.test(value) ? `"${value}"` : value;
}

function escapeHtml(text) {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

async function startClient() {
  if (!config().get("lsp.enabled", true)) {
    return;
  }
  try {
    const { LanguageClient } = require("vscode-languageclient/node");
    const serverOptions = { command: cortexPath(), args: ["lsp"] };
    const clientOptions = {
      documentSelector: [{ scheme: "file", language: "cortex" }],
      synchronize: {
        fileEvents: vscode.workspace.createFileSystemWatcher("**/*.cortex"),
      },
    };
    client = new LanguageClient(
      "cortex",
      "Cortex Language Server",
      serverOptions,
      clientOptions,
    );
    await client.start();
    statusBar.tooltip = "Cortex language server: running";
  } catch (error) {
    client = undefined;
    statusBar.tooltip = "Cortex language server: unavailable";
    vscode.window.showWarningMessage(
      `Cortex language server unavailable: ${error.message}`,
    );
  }
}

async function stopClient() {
  if (client) {
    const running = client;
    client = undefined;
    await running.stop();
  }
}

function showLogo() {
  const panel = vscode.window.createWebviewPanel(
    "cortexLogo",
    "Cortex",
    vscode.ViewColumn.Active,
    { enableScripts: false },
  );
  const version =
    vscode.extensions.getExtension(EXTENSION_ID)?.packageJSON.version ?? "";
  panel.webview.html = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<style>
  body { background: #110f0e; color: #e7e5e4; font-family: system-ui, sans-serif;
         display: flex; flex-direction: column; align-items: center; padding: 40px; }
  pre { color: #fb923c; font-family: "JetBrains Mono", monospace; font-size: 11px;
        line-height: 1.05; direction: ltr; white-space: pre; overflow: hidden; }
  h1 { font-size: 26px; margin: 0 0 6px; }
  p { color: #a8a29e; font-size: 13px; }
</style>
</head>
<body>
  <h1>Cortex</h1>
  <pre>${escapeHtml(LOGO)}</pre>
  <p>Version ${escapeHtml(version)} · Rust VM · WebAssembly · LSP · DAP</p>
</body>
</html>`;
}

function activeCortexFile() {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.languageId !== "cortex") {
    vscode.window.showWarningMessage("Open a Cortex (.cortex) file first.");
    return undefined;
  }
  return editor.document.uri.fsPath;
}

async function runInTerminal(title, args) {
  const file = activeCortexFile();
  if (!file) {
    return;
  }
  const editor = vscode.window.activeTextEditor;
  if (editor) {
    await editor.document.save();
  }
  const terminal = vscode.window.createTerminal(title);
  terminal.show();
  terminal.sendText(`${quote(cortexPath())} ${args} ${quote(file)}`);
}

async function restartLanguageServer() {
  await stopClient();
  await startClient();
  vscode.window.showInformationMessage("Cortex language server restarted.");
}

function activate(context) {
  context.subscriptions.push(
    vscode.debug.registerDebugAdapterDescriptorFactory("cortex", {
      createDebugAdapterDescriptor() {
        return new vscode.DebugAdapterExecutable(cortexPath(), ["dap"]);
      },
    }),
  );

  statusBar = vscode.window.createStatusBarItem(
    vscode.StatusBarAlignment.Left,
    100,
  );
  statusBar.text = "$(flame) Cortex";
  statusBar.command = "cortex.showLogo";
  statusBar.tooltip = "Cortex";
  statusBar.show();
  context.subscriptions.push(statusBar);

  context.subscriptions.push(
    vscode.commands.registerCommand("cortex.showLogo", showLogo),
    vscode.commands.registerCommand("cortex.runFile", () =>
      runInTerminal("Cortex Run", "run"),
    ),
    vscode.commands.registerCommand("cortex.checkFile", () =>
      runInTerminal("Cortex Check", "check"),
    ),
    vscode.commands.registerCommand(
      "cortex.restartLanguageServer",
      restartLanguageServer,
    ),
    { dispose: () => void stopClient() },
  );

  void startClient();
}

function deactivate() {
  return stopClient();
}

module.exports = { activate, deactivate };
