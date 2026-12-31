/** Agent apps the tracker has a reader for: `sources::all()` in tracker/crates/core/src/sources/mod.rs. The id is
 * what the tracker writes in its log. */
export const AGENTS = [
	['claude-code', 'Claude Code'],
	['codex', 'Codex'],
	['t3-code', 'T3 Code'],
	['opencode', 'OpenCode'],
	['cursor', 'Cursor'],
	['copilot', 'GitHub Copilot'],
	['copilot-cli', 'Copilot CLI'],
	['cline', 'Cline'],
	['roo-code', 'Roo Code'],
	['kilo', 'Kilo'],
	['antigravity', 'Antigravity'],
	['gemini-cli', 'Gemini CLI'],
	['qwen-code', 'Qwen Code'],
	['pi', 'Pi'],
	['omp', 'Oh My Pi'],
	['hermes', 'Hermes'],
	['junie', 'Junie'],
	['warp', 'Warp'],
	['command-code', 'Command Code'],
	['amp', 'Amp'],
	['freebuff', 'Freebuff'],
	['qoder', 'Qoder CLI'],
	['zed', 'Zed agent'],
	['kimi-code', 'Kimi Code'],
	['fx', 'fx'],
	['grok-build', 'Grok Build']
] as const;

export const AGENT_APPS = AGENTS.map(([, name]) => name);

/** The name to print for an id from the log. One this app doesn't know is printed as it is. */
export const agentName = (id: string) => (id === '' ? 'Not reported' : (AGENTS.find(([known]) => known === id)?.[1] ?? id));
