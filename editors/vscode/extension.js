const vscode = require("vscode");

function activate(context) {
  context.subscriptions.push(
    vscode.debug.registerDebugAdapterDescriptorFactory("charcoal", {
      createDebugAdapterDescriptor() {
        return new vscode.DebugAdapterExecutable("charcoal", ["dap"]);
      },
    }),
  );
}

function deactivate() {}

module.exports = { activate, deactivate };
