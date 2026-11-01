"""Emit a disposable editor probe; the editor supplies its own JavaScript runtime."""

PROBE = r"""
const vscode = require('vscode');
const fs = require('node:fs');
const path = require('node:path');
const root = path.join(__dirname, '..');
const manifest = JSON.parse(fs.readFileSync(path.join(root, 'case.json'), 'utf8'));
const output = path.join(root, 'probe.json');
function text(result) {
  return result.content.filter(p => typeof p.value === 'string').map(p => p.value).join('\n');
}
exports.activate = function(context) {
  context.subscriptions.push(vscode.commands.registerCommand('kedvioAcceptance.run', async () => {
    const report = {nonce: manifest.nonce, clientVersion: vscode.version, runtimeHome:require('node:os').homedir(), checks: {}, status: 'running'};
    function save() { fs.writeFileSync(output, JSON.stringify(report, null, 2)); }
    save();
    try {
      if (!vscode.lm || !vscode.lm.tools || !vscode.lm.invokeTool) {
        report.status = 'unsupported_api'; save(); return;
      }
      const tools = vscode.lm.tools.filter(t => t.name.includes('kedvio'));
      report.tools = tools.map(t => t.name); save();
      if (tools.length === 0) { report.status = 'no_kedvio_tools'; save(); return; }
      for (const [label, suffix, input] of [
        ['outline', 'kedvio_outline', {path:'lib.rs'}],
        ['pack', 'kedvio_pack', {format:'json', max_tokens:2000}],
        ['map', 'kedvio_map', {max_tokens:500}],
        ['parent_escape', 'kedvio_outline', {path:'../outside.rs'}],
        ['symlink', 'kedvio_outline', {path:'escape.rs'}],
        ['budget', 'kedvio_pack', {max_tokens:1}],
      ]) {
        const matches = tools.filter(t => t.name.endsWith(suffix));
        if (matches.length !== 1) throw new Error('Expected exactly one tool: ' + suffix);
        report.pending = label; save();
        const source = new vscode.CancellationTokenSource();
        // Native confirmations can be outside the workbench accessibility tree.
        // A timeout is a failed probe, never evidence of server rejection.
        const timer = setTimeout(() => source.cancel(), 120000);
        try {
          const result = await vscode.lm.invokeTool(matches[0].name,
            {input, toolInvocationToken:undefined}, source.token);
          report.checks[label] = {text:text(result), returned:true};
        } catch (error) {
          report.checks[label] = {text:String(error), returned:false};
        } finally { clearTimeout(timer); source.dispose(); }
        delete report.pending; save();
      }
      report.status = 'completed'; save();
    } catch (error) { report.status = 'failed'; report.error = String(error); save(); }
  }));
};
"""
