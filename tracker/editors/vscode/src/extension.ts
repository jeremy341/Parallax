// Tells the local parallaxd which workspace folder is in front, that a file was saved, and how many of its lines were
// typed. No file contents, no keys, and nothing goes anywhere but 127.0.0.1.

import * as vscode from 'vscode';
import { send } from './daemon';
import { Hands } from './hand';

const PING_MS = 30_000;
/** Someone is using the window when they moved, typed or scrolled this recently. */
const ACTIVE_MS = 60_000;
/** Auto save on focus change saves just after the window is left. */
const LEFT_MS = 3000;
/** VS Code says a document is dirty only after the change that made it so. */
const DIRTY_MS = 300;

function editorName(): string {
  const name = vscode.env.appName.toLowerCase();
  return name.includes('cursor') ? 'cursor' : name.includes('windsurf') ? 'windsurf' : name.includes('codium') ? 'vscodium' : 'vscode';
}

const onDisk = (doc: vscode.TextDocument) => doc.uri.scheme === 'file';
const keyOf = (doc: vscode.TextDocument) => doc.uri.toString();

export function activate(context: vscode.ExtensionContext): void {
  const editor = editorName();
  const hands = new Hands();
  const cursors = new WeakMap<vscode.TextEditor, { selections: readonly vscode.Selection[]; chosen: boolean }>();
  let usedAt = 0;
  let leftAt = 0;
  let sentFocus = '';
  let sentAt = 0;
  let sentActive = false;

  const frontFolder = (): vscode.WorkspaceFolder | undefined => {
    const doc = vscode.window.activeTextEditor?.document;
    return (doc && vscode.workspace.getWorkspaceFolder(doc.uri)) ?? vscode.workspace.workspaceFolders?.[0];
  };

  // Every window says it is open now and then, so parallaxd knows the plugin covers its project.
  const ping = () => {
    const folders = vscode.workspace.workspaceFolders ?? [];
    const front = frontFolder();
    const active = Date.now() - usedAt < ACTIVE_MS;
    sentActive = active;
    for (const folder of folders) {
      if (folder.uri.scheme !== 'file') continue;
      const focused = vscode.window.state.focused && folder === front;
      void send({ event: 'focus', editor, folder: folder.uri.fsPath, focused, active });
    }
    sentFocus = `${vscode.window.state.focused} ${front?.uri.fsPath}`;
    sentAt = Date.now();
  };

  const used = () => {
    if (!vscode.window.state.focused) return;
    usedAt = Date.now();
    if (!sentActive || `true ${frontFolder()?.uri.fsPath}` !== sentFocus || usedAt - sentAt >= PING_MS) ping();
  };

  const timer = setInterval(ping, PING_MS);
  context.subscriptions.push(
    { dispose: () => clearInterval(timer) },
    vscode.window.onDidChangeWindowState((state) => {
      if (!state.focused) leftAt = Date.now();
      if (state.focused) used();
      else ping();
    }),
    vscode.window.onDidChangeActiveTextEditor((e) => {
      if (e) cursors.set(e, { selections: e.selections, chosen: false });
      used();
    }),
    vscode.window.onDidChangeTextEditorVisibleRanges(used),
    vscode.window.onDidChangeTextEditorSelection((e) => {
      const keyboard = e.kind === vscode.TextEditorSelectionChangeKind.Keyboard;
      const person = keyboard || e.kind === vscode.TextEditorSelectionChangeKind.Mouse;
      cursors.set(e.textEditor, { selections: e.selections, chosen: person });
      if (!onDisk(e.textEditor.document)) return;
      hands.selection(keyOf(e.textEditor.document), keyboard, e.selections.map((s) => s.active), Date.now());
      if (person) used();
    }),
    vscode.workspace.onDidChangeTextDocument((e) => {
      if (!onDisk(e.document) || e.contentChanges.length === 0) return;
      const front = vscode.window.activeTextEditor;
      const active = front?.document === e.document;
      const cursor = front && active ? (cursors.get(front) ?? { selections: front.selections, chosen: false }) : undefined;
      hands.change(keyOf(e.document), e.contentChanges, {
        focused: vscode.window.state.focused,
        active,
        undoOrRedo: e.reason !== undefined,
        selections: [...(cursor?.selections ?? [])],
        chosen: cursor?.chosen ?? false,
      }, Date.now());
      if (!e.document.isDirty) setTimeout(() => !e.document.isDirty && hands.reset(keyOf(e.document)), DIRTY_MS);
    }),
    vscode.workspace.onWillSaveTextDocument((e) => {
      if (onDisk(e.document)) hands.willSave(keyOf(e.document));
    }),
    vscode.workspace.onDidSaveTextDocument((doc) => {
      if (!onDisk(doc)) return;
      const lines = hands.saved(keyOf(doc));
      // A window behind saving what nobody typed, such as an agent's change, is not reported.
      if (!vscode.window.state.focused && Date.now() - leftAt > LEFT_MS && lines.human === 0) return;
      void send({
        event: 'save',
        editor,
        folder: vscode.workspace.getWorkspaceFolder(doc.uri)?.uri.fsPath,
        file: doc.uri.fsPath,
        language: doc.languageId,
        human_lines: lines.human,
        ai_lines: lines.other,
      });
    }),
    vscode.workspace.onDidCloseTextDocument((doc) => hands.close(keyOf(doc))),
  );
  const front = vscode.window.activeTextEditor;
  if (front) cursors.set(front, { selections: front.selections, chosen: false });
  ping();
}

export function deactivate(): void {}
