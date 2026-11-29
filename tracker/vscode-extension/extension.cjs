const http = require('node:http');

const SETTING = 'parallax.activeEditor.enabled';
const ROUTE = '/v1/editor/pane';

function loopback(method, payload) {
  return new Promise(resolve => {
    const body = payload === undefined ? undefined : JSON.stringify(payload);
    const headers = { 'X-Parallax-Client': 'vscode' };
    if (body !== undefined) Object.assign(headers, { 'Content-Type': 'application/json', 'Content-Length': Buffer.byteLength(body) });
    const req = http.request({ hostname: '127.0.0.1', port: 24826, path: ROUTE, method, headers }, res => {
      let text = '';
      res.setEncoding('utf8');
      res.on('data', chunk => {
        text += chunk;
        if (text.length > 512) req.destroy();
      });
      res.on('end', () => {
        if (res.statusCode !== 200) return resolve(false);
        try { resolve(method === 'GET' ? (() => { const info = JSON.parse(text); return info.pane_protocol === 1 && info.enabled === true; })() : true); }
        catch { resolve(false); }
      });
      res.on('error', () => resolve(false));
    });
    req.on('error', () => resolve(false));
    req.setTimeout(350, () => req.destroy());
    req.end(body);
  });
}

function activeMarkdown(vscode, editor) {
  if (!editor || !vscode.window.state.focused || editor !== vscode.window.activeTextEditor) return null;
  const uri = editor.document.uri;
  if (uri.scheme !== 'file' || !vscode.workspace.getWorkspaceFolder(uri)) return null;
  // Preview tabs and other/custom editors are not Markdown text-pane evidence.
  const input = vscode.window.tabGroups.activeTabGroup?.activeTab?.input;
  if (!(input instanceof vscode.TabInputText) || input.uri.toString() !== uri.toString()) return null;
  const leaf = uri.fsPath.split(/[\\/]/).at(-1);
  return /^(?:readme|.+\.(?:md|mdx|markdown))$/i.test(leaf) ? uri.fsPath : null;
}

function observe(vscode, send = loopback, now = Date.now) {
  const enabled = () => vscode.workspace.getConfiguration().get(SETTING) === true;
  let active = null;
  let activeEditor = null;
  let activeColumn = null;
  let reported = null;
  let lastSent = -Infinity;
  let pending = Promise.resolve();
  let queued = 0;
  let generation = 0;
  function queue(path) {
    const queuedAt = now();
    const observed = generation;
    if (path !== null && queued >= 8) return;
    queued += 1;
    pending = pending.then(async () => {
      try {
        if (path === null) {
          if (reported !== null) await send('POST', { path: null });
          reported = null;
        } else if (enabled() && generation === observed && now() - queuedAt < 1200) {
          // Never send a local path until the intended daemon identifies its pane protocol.
          if (!await send('GET')) return;
          if (generation !== observed || !enabled() || now() - queuedAt >= 1200) return;
          reported = path;
          await send('POST', { path });
        }
      } catch { reported = null; }
      finally { queued -= 1; }
    });
  }
  function clear() {
    generation += 1;
    lastSent = -Infinity;
    if (reported !== null || queued > 0) queue(null);
  }
  function refresh() {
    const editor = vscode.window.activeTextEditor;
    const column = vscode.window.tabGroups.activeTabGroup?.viewColumn;
    const next = activeMarkdown(vscode, editor);
    if (next !== active || editor !== activeEditor || column !== activeColumn) {
      active = next;
      activeEditor = editor;
      activeColumn = column;
      clear();
    }
  }
  const subscriptions = [
    vscode.window.onDidChangeTextEditorSelection(event => {
      const { Keyboard, Mouse } = vscode.TextEditorSelectionChangeKind;
      if (!enabled() || (event.kind !== Keyboard && event.kind !== Mouse)) return;
      refresh();
      const path = activeMarkdown(vscode, event.textEditor);
      if (!path || now() - lastSent < 500) return;
      lastSent = now();
      queue(path);
    }),
    vscode.window.onDidChangeActiveTextEditor(refresh),
    vscode.window.tabGroups.onDidChangeTabs(refresh),
    vscode.window.tabGroups.onDidChangeTabGroups(refresh),
    vscode.window.onDidChangeWindowState(refresh),
    vscode.workspace.onDidChangeConfiguration(event => { if (event.affectsConfiguration(SETTING)) clear(); }),
    { dispose: clear },
  ];
  return { subscriptions, flushed: () => pending };
}

function activate(context) {
  context.subscriptions.push(...observe(require('vscode')).subscriptions);
}

module.exports = { activate, activeMarkdown, observe };
