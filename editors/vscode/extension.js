const fs = require("fs");
const path = require("path");
const vscode = require("vscode");

function logoPath() {
  const beside = path.join(__dirname, "charcoal-logo.txt");
  return fs.existsSync(beside) ? beside : path.join(__dirname, "..", "charcoal-logo.txt");
}

const LOGO = fs.readFileSync(logoPath(), "utf8");
const EXTENSION_ID = "charcoal-lang.charcoal-language";

let client;
let statusBar;

function config() {
  return vscode.workspace.getConfiguration("charcoal");
}

function charcoalPath() {
  return config().get("path", "charcoal");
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
    const serverOptions = { command: charcoalPath(), args: ["lsp"] };
    const clientOptions = {
      documentSelector: [{ scheme: "file", language: "charcoal" }],
      synchronize: {
        fileEvents: vscode.workspace.createFileSystemWatcher("**/*.coal"),
      },
    };
    client = new LanguageClient(
      "charcoal",
      "CharCoal Language Server",
      serverOptions,
      clientOptions,
    );
    await client.start();
    statusBar.tooltip = "CharCoal language server: running";
  } catch (error) {
    client = undefined;
    statusBar.tooltip = "CharCoal language server: unavailable";
    vscode.window.showWarningMessage(
      `CharCoal language server unavailable: ${error.message}`,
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
    "charcoalLogo",
    "CharCoal",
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
  <h1>CharCoal</h1>
  <pre>${escapeHtml(LOGO)}</pre>
  <p>Version ${escapeHtml(version)} · Rust VM · WebAssembly · LSP · DAP</p>
</body>
</html>`;
}

function activeCharcoalFile() {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.languageId !== "charcoal") {
    vscode.window.showWarningMessage("Open a CharCoal (.coal) file first.");
    return undefined;
  }
  return editor.document.uri.fsPath;
}

async function runInTerminal(title, args) {
  const file = activeCharcoalFile();
  if (!file) {
    return;
  }
  const editor = vscode.window.activeTextEditor;
  if (editor) {
    await editor.document.save();
  }
  const terminal = vscode.window.createTerminal(title);
  terminal.show();
  terminal.sendText(`${quote(charcoalPath())} ${args} ${quote(file)}`);
}

async function restartLanguageServer() {
  await stopClient();
  await startClient();
  vscode.window.showInformationMessage("CharCoal language server restarted.");
}

function activate(context) {
  context.subscriptions.push(
    vscode.debug.registerDebugAdapterDescriptorFactory("charcoal", {
      createDebugAdapterDescriptor() {
        return new vscode.DebugAdapterExecutable(charcoalPath(), ["dap"]);
      },
    }),
  );

  statusBar = vscode.window.createStatusBarItem(
    vscode.StatusBarAlignment.Left,
    100,
  );
  statusBar.text = "$(flame) CharCoal";
  statusBar.command = "charcoal.showLogo";
  statusBar.tooltip = "CharCoal";
  statusBar.show();
  context.subscriptions.push(statusBar);

  context.subscriptions.push(
    vscode.commands.registerCommand("charcoal.showLogo", showLogo),
    vscode.commands.registerCommand("charcoal.runFile", () =>
      runInTerminal("CharCoal Run", "run"),
    ),
    vscode.commands.registerCommand("charcoal.checkFile", () =>
      runInTerminal("CharCoal Check", "check"),
    ),
    vscode.commands.registerCommand(
      "charcoal.restartLanguageServer",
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
