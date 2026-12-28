// The colours people already know for languages, apps, editors and systems.
//
// Languages use GitHub's (linguist's languages.yml), except JSON, Lua and PowerShell, whose colours are too dark to see
// on a dark card and are lightened here. Claude, Gemini, Zed, Neovim, VSCodium and Warp use their own mark's colour.
// Apps whose mark is black and white, or whose colour we have no source for, have one picked here to stand apart.

export type BrandKind = 'language' | 'editor' | 'os';

/** "VS Code", "vscode" and "vs-code" are one name. "+" and "#" stay, so C, C++ and C# differ. */
const key = (name: string) => name.toLowerCase().replace(/[^a-z0-9+#]/g, '');

const BRAND: Record<BrandKind, Record<string, string>> = {
	language: {
		typescript: '#3178c6',
		javascript: '#f1e05a',
		python: '#3572a5',
		rust: '#dea584',
		markdown: '#083fa1',
		css: '#663399',
		scss: '#c6538c',
		html: '#e34c26',
		astro: '#ff5a03',
		svelte: '#ff3e00',
		vue: '#41b883',
		json: '#8a8f98',
		yaml: '#cb171e',
		toml: '#9c4221',
		c: '#555555',
		'c++': '#f34b7d',
		'c#': '#7355dd',
		go: '#00add8',
		java: '#b07219',
		kotlin: '#a97bff',
		swift: '#f05138',
		ruby: '#701516',
		php: '#4f5d95',
		lua: '#4f5bd5',
		dart: '#00b4ab',
		zig: '#ec915c',
		gdscript: '#355570',
		shell: '#89e051',
		bash: '#89e051',
		powershell: '#2f6fc7',
		sql: '#e38c00',
		nix: '#7e7eff',
		dockerfile: '#384d54'
	},
	editor: {
		claudecode: '#d97757',
		claudeapp: '#efb8a3',
		t3code: '#d9468f',
		codex: '#10a37f',
		opencode: '#6366f1',
		commandcode: '#eab308',
		githubcopilot: '#8957e5',
		copilotcli: '#b197fc',
		geminicli: '#8e75b2',
		warp: '#01a4ff',
		vscode: '#007acc',
		vscodeinsiders: '#24bfa5',
		vscodium: '#2f80ed',
		cursor: '#64748b',
		neovim: '#57a143',
		vim: '#019733',
		zed: '#084ccf',
		intellijidea: '#fe315d',
		pycharm: '#21d789',
		webstorm: '#07c3f2',
		sublimetext: '#ff9800',
		emacs: '#8f6cc9',
		xcode: '#1575f9',
		androidstudio: '#3ddc84'
	},
	os: {
		windows: '#0078d4',
		linux: '#fcc624',
		macos: '#a2aaad',
		darwin: '#a2aaad'
	}
};

/** For a name with no colour of its own. */
export const UNKNOWN_COLOUR = '#8b8882';

export const brandColour = (kind: BrandKind, name: string): string | undefined => {
	const k = key(name);
	return Object.hasOwn(BRAND[kind], k) ? BRAND[kind][k] : undefined;
};

/** Black or white, whichever reads better on a `#rrggbb` fill (WCAG contrast). */
export function inkOn(fill: string): '#111111' | '#ffffff' {
	const [r, g, b] = [1, 3, 5].map((at) => {
		const c = parseInt(fill.slice(at, at + 2), 16) / 255;
		return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
	});
	const light = 0.2126 * r + 0.7152 * g + 0.0722 * b;
	return 1.05 / (light + 0.05) > (light + 0.05) / 0.0556 ? '#ffffff' : '#111111';
}
