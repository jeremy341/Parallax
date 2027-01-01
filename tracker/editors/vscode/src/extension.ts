// Tells the local parallaxd which workspace folder is in front, that a file was saved and how many of its lines were
// typed, and which parts of the file in front are on screen, and shows today's time from it. Text is looked at here and never sent or kept, and nothing
// goes anywhere but 127.0.0.1.

import * as vscode from 'vscode';
import { send } from './daemon';
import { Hands, Touched } from './hand';
import { hunks, Hunk, Stretch } from './review';
import { blocksOnScreen, Reporter, TextReport } from './screen';
import { addStatusBar } from './statusbar';
import { exitOf, toolOf } from './tasks';

const PING_MS = 30_000;
/** Someone is using the window when they moved, typed or scrolled this recently. */
const ACTIVE_MS = 60_000;
/** Auto save on focus change saves just after the window is left. */
const LEFT_MS = 3000;
/** VS Code says a document is dirty only after the change that made it so. */
const DIRTY_MS = 300;
/** A file written just before it was opened is noticed just after. */
const OPENED_MS = 2000;

function editorName(): string {
  const name = vscode.env.appName.toLowerCase();
  return name.includes('cursor') ? 'cursor' : name.includes('windsurf') ? 'windsurf' : name.includes('codium') ? 'vscodium' : 'vscode';
}

/** Schemes whose path is a file of this computer: itself, and git's earlier versions of it. */
const LOCAL_SCHEMES = ['file', 'git'];

interface Diff {
  id: string;
  before: vscode.Uri;
  after: vscode.Uri;
  stretch: Stretch;
  changes: Promise<Hunk[]>;
  /** Where the changed side is, read while the diff is in front. */
  file?: string;
  folder?: string;
}

/** The changed lines of a diff, compared in memory. None when a side can't be read. */
async function compare(before: vscode.Uri, after: vscode.Uri): Promise<Hunk[]> {
  try {
    const [a, b] = await Promise.all([before, after].map(async (uri) => (await vscode.workspace.openTextDocument(uri)).getText().split(/\r?\n/)));
    return hunks(a, b) ?? [];
  } catch {
    return [];
  }
}

const onDisk = (doc: vscode.TextDocument) => doc.uri.scheme === 'file';
const keyOf = (doc: vscode.TextDocument) => doc.uri.toString();
/** Windows names one file in either case. */
const fileKey = (uri: vscode.Uri) => (process.platform === 'win32' ? uri.fsPath.toLowerCase() : uri.fsPath);

/** Says nothing is on screen any more, before the window goes. */
let leaving: (() => Promise<unknown>) | undefined;

export function activate(context: vscode.ExtensionContext): void {
  const editor = editorName();
  const hands = new Hands();
  const cursors = new WeakMap<vscode.TextEditor, { selections: readonly vscode.Selection[]; chosen: boolean }>();
  let usedAt = 0;
  let leftAt = 0;
  let sentFocus = '';
  let sentAt = 0;
  let sentActive = false;

  const folderOf = (uri: vscode.Uri) =>
    vscode.workspace.getWorkspaceFolder(LOCAL_SCHEMES.includes(uri.scheme) ? vscode.Uri.file(uri.fsPath) : uri);

  const frontFolder = (): vscode.WorkspaceFolder | undefined => {
    const doc = vscode.window.activeTextEditor?.document;
    return (doc && folderOf(doc.uri)) ?? vscode.workspace.workspaceFolders?.[0];
  };

  const touched = new Touched();
  const opened = new WeakMap<vscode.TextDocument, number>();

  /** The text in front: the active editor's, when it is a file of this computer and not one side of a diff. */
  const onScreen = (): TextReport => {
    const front = vscode.window.activeTextEditor;
    const tab = vscode.window.tabGroups.activeTabGroup.activeTab?.input;
    if (!vscode.window.state.focused || !front || !onDisk(front.document) || tab instanceof vscode.TabInputTextDiff) {
      return { event: 'text', editor, folder: null, file: null, blocks: [] };
    }
    const doc = front.document;
    const file = fileKey(doc.uri);
    return {
      event: 'text',
      editor,
      folder: vscode.workspace.getWorkspaceFolder(doc.uri)?.uri.fsPath ?? null,
      file: doc.uri.fsPath,
      blocks: blocksOnScreen(
        doc.lineCount,
        front.visibleRanges.map((r) => [r.start.line, r.end.line] as const),
        (line) => doc.lineAt(line).text,
        (line) => touched.has(file, line),
      ),
    };
  };
  const screen = new Reporter(onScreen, (report) => send(report));

  // Agents write files that are not open. Nothing says which lines, so none of such a file counts as read.
  const written = (uri: vscode.Uri) => {
    const file = fileKey(uri);
    const doc = vscode.workspace.textDocuments.find((d) => onDisk(d) && fileKey(d.uri) === file);
    // An open one reloads and says what changed, unless it was opened only just now.
    if (doc && Date.now() - (opened.get(doc) ?? 0) > OPENED_MS) return;
    touched.all(file);
    screen.soon();
  };
  const watcher = vscode.workspace.createFileSystemWatcher('**/*');

  // The diff in front, while the window is focused.
  let diff: Diff | undefined;

  const leaveDiff = () => {
    const left = diff;
    diff = undefined;
    if (!left) return;
    const at = Date.now();
    void left.changes.then((changes) => {
      const seen = left.stretch.end(at, changes);
      if (!seen) return;
      void send({ event: 'review', file: left.file, folder: left.folder, ...seen });
    });
  };

  const showSides = () => {
    if (!diff) return;
    for (const e of vscode.window.visibleTextEditors) {
      if (e.document.uri.toString() === diff.after.toString()) diff.stretch.show(e.visibleRanges.map((r) => [r.start.line, r.end.line]));
    }
  };

  const lookForDiff = () => {
    const input = vscode.window.tabGroups.activeTabGroup.activeTab?.input;
    const open = input instanceof vscode.TabInputTextDiff && vscode.window.state.focused ? input : undefined;
    const id = open && `${open.original} ${open.modified}`;
    if (diff?.id === id) return showSides();
    leaveDiff();
    if (!open || !id) return;
    const file = LOCAL_SCHEMES.includes(open.modified.scheme) ? open.modified.fsPath : undefined;
    // A pull request's view names no local file: the folder in front as it opens is its project.
    const folder = folderOf(open.modified)?.uri ?? (file ? undefined : frontFolder()?.uri);
    diff = {
      id, before: open.original, after: open.modified, stretch: new Stretch(Date.now()), changes: compare(open.original, open.modified),
      file, folder: folder?.scheme === 'file' ? folder.fsPath : undefined,
    };
    showSides();
  };

  /** Scrolling or selecting in either side of the diff in front. */
  const inDiff = (doc: vscode.TextDocument) => {
    const uri = doc.uri.toString();
    if (!diff || (uri !== diff.before.toString() && uri !== diff.after.toString())) return;
    showSides();
    diff.stretch.move(Date.now());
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

  const running = new Map<vscode.TaskExecution, number>();

  const taskStarted = (e: vscode.TaskProcessStartEvent) => {
    // A watcher that stays up is not a run.
    if (!e.execution.task.isBackground) running.set(e.execution, Date.now());
  };

  const taskEnded = (e: vscode.TaskProcessEndEvent) => {
    const started = running.get(e.execution);
    running.delete(e.execution);
    const { task } = e.execution;
    const folder = typeof task.scope === 'object' ? task.scope.uri : frontFolder()?.uri;
    if (started === undefined || folder?.scheme !== 'file') return;
    const group = task.group?.id === vscode.TaskGroup.Test.id ? 'test' : task.group?.id === vscode.TaskGroup.Build.id ? 'build' : undefined;
    const script = task.definition.type === 'npm' ? String(task.definition.script) : task.name;
    const seconds = Math.round((Date.now() - started) / 1000);
    void send({ event: 'run', editor, folder: folder.fsPath, tool: toolOf(group, script), exit: exitOf(e.exitCode), seconds });
  };

  const timer = setInterval(() => {
    ping();
    screen.again();
  }, PING_MS);
  context.subscriptions.push(
    { dispose: () => clearInterval(timer) },
    { dispose: leaveDiff },
    watcher,
    watcher.onDidCreate(written),
    watcher.onDidChange(written),
    vscode.workspace.onDidOpenTextDocument((doc) => opened.set(doc, Date.now())),
    vscode.tasks.onDidStartTaskProcess(taskStarted),
    vscode.tasks.onDidEndTaskProcess(taskEnded),
    vscode.window.tabGroups.onDidChangeTabs(() => (lookForDiff(), screen.soon())),
    vscode.window.tabGroups.onDidChangeTabGroups(() => (lookForDiff(), screen.soon())),
    vscode.window.onDidChangeVisibleTextEditors(showSides),
    vscode.window.onDidChangeWindowState((state) => {
      if (!state.focused) leftAt = Date.now();
      lookForDiff();
      if (state.focused) used();
      else ping();
      // Leaving is said at once, so it cannot arrive after another window's text.
      if (state.focused) screen.soon();
      else screen.now();
    }),
    vscode.window.onDidChangeActiveTextEditor((e) => {
      if (e) cursors.set(e, { selections: e.selections, chosen: false });
      lookForDiff();
      used();
      screen.soon();
    }),
    vscode.window.onDidChangeTextEditorVisibleRanges((e) => {
      screen.soon();
      inDiff(e.textEditor.document);
      // A log scrolling by itself in the output panel is nobody.
      if (LOCAL_SCHEMES.includes(e.textEditor.document.uri.scheme)) used();
    }),
    vscode.window.onDidChangeTextEditorSelection((e) => {
      const keyboard = e.kind === vscode.TextEditorSelectionChangeKind.Keyboard;
      const person = keyboard || e.kind === vscode.TextEditorSelectionChangeKind.Mouse;
      cursors.set(e.textEditor, { selections: e.selections, chosen: person });
      if (person) inDiff(e.textEditor.document);
      if (!onDisk(e.textEditor.document)) return;
      hands.selection(keyOf(e.textEditor.document), keyboard, e.selections.map((s) => s.active), Date.now());
      if (person) used();
    }),
    vscode.workspace.onDidChangeTextDocument((e) => {
      if (!onDisk(e.document) || e.contentChanges.length === 0) return;
      touched.change(fileKey(e.document.uri), e.contentChanges);
      screen.soon();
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
  lookForDiff();
  screen.soon();
  leaving = () => screen.stop();
  addStatusBar(context, () => {
    const uri = frontFolder()?.uri;
    return uri?.scheme === 'file' ? uri.fsPath : undefined;
  });
}

export function deactivate(): Promise<unknown> | undefined {
  return leaving?.();
}
