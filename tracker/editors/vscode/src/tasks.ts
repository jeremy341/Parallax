// What an editor task was for. The name is read here and only the kind leaves.

export type Tool = 'test' | 'build' | 'lint' | 'other';
export type Exit = 'ok' | 'failed' | 'stopped';

/** `group` is VS Code's Test or Build group, where the task's author set one. `name` is its label or npm script. */
export function toolOf(group: 'test' | 'build' | undefined, name: string): Tool {
  if (group) return group;
  const word = /\b(tests?|build|compile|typecheck|lint)\b/i.exec(name)?.[1].toLowerCase();
  if (!word) return 'other';
  return word.startsWith('test') ? 'test' : word === 'lint' ? 'lint' : 'build';
}

export function exitOf(code: number | undefined): Exit {
  return code === undefined ? 'stopped' : code === 0 ? 'ok' : 'failed';
}
