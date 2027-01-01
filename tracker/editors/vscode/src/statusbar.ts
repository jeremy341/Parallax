// Today's counted time in the status bar, and the commands to open the dashboard, pause and resume. Everything here
// asks parallaxd on this computer.

import * as vscode from 'vscode';
import { ask } from './daemon';
import { dashboardUrl, statusBar, Today } from './today';

const EVERY_MS = 30_000;

export function addStatusBar(context: vscode.ExtensionContext, folder: () => string | undefined): void {
  const item = vscode.window.createStatusBarItem('parallax.today', vscode.StatusBarAlignment.Right, 50);
  item.name = 'Parallax: today';
  item.command = 'parallax.openDashboard';
  const shown = () => vscode.workspace.getConfiguration('parallax').get('statusBar', true);
  let asked: string | undefined;

  const refresh = async () => {
    if (!shown()) return item.hide();
    asked = folder();
    const reply = asked ? await ask('POST', '/v1/today/folder', { folder: asked }) : await ask('GET', '/v1/today');
    // Gone while the app is not running, or is one from before these figures.
    if (!reply?.ok || !shown()) return item.hide();
    const { text, tooltip } = statusBar(reply.body as Today);
    item.text = text;
    item.tooltip = tooltip;
    item.show();
  };

  const control = async (path: string, body: object, done: string) => {
    const reply = await ask('POST', path, body);
    if (!reply) void vscode.window.showWarningMessage('Parallax is not running on this computer.');
    else if (!reply.ok) void vscode.window.showWarningMessage(`Parallax: ${reply.body.error}`);
    else vscode.window.setStatusBarMessage(done, 4000);
    await refresh();
  };

  const timer = setInterval(() => void refresh(), EVERY_MS);
  context.subscriptions.push(
    item,
    { dispose: () => clearInterval(timer) },
    vscode.commands.registerCommand('parallax.openDashboard', async () => {
      const status = await ask('GET', '/v1/status');
      await vscode.env.openExternal(vscode.Uri.parse(dashboardUrl(status?.body.server)));
    }),
    vscode.commands.registerCommand('parallax.pause', () => control('/v1/pause', { minutes: 30 }, 'Parallax paused for 30 minutes')),
    vscode.commands.registerCommand('parallax.resume', () => control('/v1/resume', {}, 'Parallax resumed')),
    vscode.window.onDidChangeActiveTextEditor(() => folder() !== asked && void refresh()),
    vscode.workspace.onDidChangeConfiguration((e) => e.affectsConfiguration('parallax.statusBar') && void refresh()),
    vscode.window.onDidChangeWindowState((state) => state.focused && void refresh()),
  );
  void refresh();
}
