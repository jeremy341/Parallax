const t = require('node:test');
const assert = require('node:assert/strict');
const { observe } = require('../extension.cjs');

function setup(reply = true) {
  const handlers = {};
  const sub = name => f => (handlers[name] = f, { dispose() {} });
  const uri = (fsPath, scheme = 'file') => ({ fsPath, scheme, toString: () => scheme + ':' + fsPath });
  const doc = (path, scheme) => ({ document: { uri: uri(path, scheme) } });
  class TabInputText { constructor(uri) { this.uri = uri; } }
  const md = doc('/workspace/docs/guide.md');
  const js = doc('/workspace/src/app.js');
  let enabled = false, time = 10000;
  const window = {
    state: { focused: true }, activeTextEditor: md,
    tabGroups: { activeTabGroup: { activeTab: { input: new TabInputText(md.document.uri) } },
      onDidChangeTabs: sub('tabs'), onDidChangeTabGroups: sub('groups') },
    onDidChangeTextEditorSelection: sub('select'), onDidChangeActiveTextEditor: sub('active'),
    onDidChangeWindowState: sub('window'),
  };
  const api = { window, TabInputText, TextEditorSelectionChangeKind: { Keyboard: 1, Mouse: 2, Command: 3 }, workspace: {
    getWorkspaceFolder: u => u.fsPath.startsWith('/workspace/') ? {} : undefined,
    getConfiguration: () => ({ get: () => enabled }),
    onDidChangeConfiguration: sub('config'),
  } };
  const requests = [];
  const observer = observe(api, async (method, body) => { requests.push([method, body]); return reply; }, () => time);
  return { window, md, js, doc, TabInputText, handlers, requests, observer,
    set: value => { enabled = value; handlers.config({ affectsConfiguration: () => true }); },
    selection: (editor, kind) => { time += 501; handlers.select({ textEditor: editor, kind, selections: ['never send'] }); },
    swap: editor => {
      window.activeTextEditor = editor;
      window.tabGroups.activeTabGroup.activeTab.input = new TabInputText(editor.document.uri);
      handlers.active();
    },
  };
}

t.test('opt-in only, and active user selection supplies path without any selection data', async () => {
  const s = setup();
  s.selection(s.md, 1);
  await s.observer.flushed();
  assert.deepEqual(s.requests, []);
  s.set(true);
  s.handlers.tabs();
  s.selection(s.md, 3);
  await s.observer.flushed();
  assert.deepEqual(s.requests, []);
  s.selection(s.md, 1);
  await s.observer.flushed();
  assert.deepEqual(s.requests, [['GET', undefined], ['POST', { path: '/workspace/docs/guide.md' }]]);
  s.swap(s.js);
  s.selection(s.md, 2); // Still open in a split, but no longer active.
  await s.observer.flushed();
  assert.deepEqual(s.requests.slice(2), [['POST', { path: null }]]);
});

t.test('blur, rendered preview, and remote files do not send Markdown paths', async () => {
  const s = setup();
  s.set(true);
  s.selection(s.md, 2);
  await s.observer.flushed();
  s.window.state.focused = false;
  s.handlers.window();
  s.selection(s.md, 2);
  await s.observer.flushed();
  assert.deepEqual(s.requests.at(-1), ['POST', { path: null }]);
  s.window.state.focused = true;
  s.window.tabGroups.activeTabGroup.activeTab.input = {};
  s.handlers.tabs();
  s.selection(s.md, 2);
  const remote = s.doc('/workspace/remote.md', 'vscode-remote');
  s.swap(remote);
  s.selection(remote, 2);
  await s.observer.flushed();
  assert.equal(s.requests.length, 3);
});

t.test('never sends path if daemon cannot confirm the protocol', async () => {
  const s = setup(false);
  s.set(true);
  s.selection(s.md, 1);
  await s.observer.flushed();
  assert.deepEqual(s.requests, [['GET', undefined]]);
});

t.test('reports queued before a switch cannot be sent for a stale pane', async () => {
  const s = setup();
  s.set(true);
  s.selection(s.md, 1);
  s.swap(s.js);
  await s.observer.flushed();
  assert.deepEqual(s.requests, []);
});

t.test('changing split groups clears even when they display the same file', async () => {
  const s = setup();
  s.set(true);
  s.selection(s.md, 1);
  await s.observer.flushed();
  s.window.tabGroups.activeTabGroup.viewColumn = 2;
  s.handlers.groups();
  await s.observer.flushed();
  assert.deepEqual(s.requests.at(-1), ['POST', { path: null }]);
});
