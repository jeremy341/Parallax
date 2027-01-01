// What each window may call, and what the built pages may load. Run from apps/desktop: node --test tests/*.test.mjs.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import test from 'node:test';

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
const names = (text, pattern) => [...text.matchAll(pattern)].map((m) => m[1]);

const registered = read('../src-tauri/src/lib.rs')
	.split('generate_handler![')[1]
	.split(']')[0]
	.split(',')
	.map((c) => c.trim().split('::').pop())
	.filter(Boolean);
const listed = names(read('../src-tauri/build.rs').split('const COMMANDS')[1].split('];')[0], /"([a-z_]+)"/g);

const folder = '../src-tauri/capabilities/';
const capabilities = readdirSync(new URL(folder, import.meta.url)).map((file) => JSON.parse(read(folder + file)));

/** The commands of this app that a window may call. */
const allowed = (window) =>
	capabilities
		.filter((c) => c.windows.includes(window))
		.flatMap((c) => c.permissions)
		.filter((p) => !p.startsWith('core:'))
		.map((p) => p.replace(/^allow-/, '').replaceAll('-', '_'))
		.sort();

test('every command is named to the build, so that it needs a permission', () => {
	assert.deepEqual([...listed].sort(), [...registered].sort());
});

test('every command the pages call exists, and some window may call it', () => {
	const called = new Set(names(read('../src/lib/ipc.ts'), /\b(?:call|invoke)(?:<[^()]*>)?\('([a-z_]+)'/g));
	assert.ok(called.size > 30, `only ${called.size} calls found in ipc.ts`);
	const anywhere = new Set(['main', 'tray', 'indicator', 'float'].flatMap(allowed));
	for (const command of called) assert.ok(anywhere.has(command), `${command} is not allowed in any window`);
	for (const command of anywhere) assert.ok(registered.includes(command), `${command} is allowed but does not exist`);
});

const indicator = ['app_info', 'daemon_status', 'recording_dismiss', 'recording_pause', 'recording_resume', 'recording_status', 'recording_stop'];
const trayOnly = ['hide_tray_window', 'open_main_window', 'quit_app', 'take_action_error'];

test('the indicator can do no more than steer a running recording', () => {
	assert.deepEqual(allowed('indicator'), indicator);
});

const float = ['alerts_get', 'app_info', 'daemon_status', 'float_set', 'recording_status', 'timer_pause', 'timer_resume', 'timer_skip', 'timer_start', 'timer_state', 'timer_stop'];

test('the floating window can read today and steer the focus timer, and nothing else', () => {
	assert.deepEqual(allowed('float'), float);
});

test('the tray popup can steer the tracker and the recorder, and cannot read a recording', () => {
	const controls = ['daemon_pause', 'daemon_resume', 'daemon_set_tracking', 'daemon_start', 'recording_save'];
	assert.deepEqual(allowed('tray'), [...indicator, ...controls, ...trayOnly].sort());
});

test('the main window can call everything but what belongs to the tray popup', () => {
	assert.deepEqual(allowed('main'), registered.filter((c) => !trayOnly.includes(c)).sort());
});

test('pages may stop listening to events, not only start', () => {
	const shared = capabilities.find((c) => c.identifier === 'default');
	assert.ok(shared.permissions.includes('core:event:allow-listen'));
	assert.ok(shared.permissions.includes('core:event:allow-unlisten'));
});

test('the pages load nothing from anywhere but the app', () => {
	const csp = JSON.parse(read('../src-tauri/tauri.conf.json')).app.security.csp;
	assert.equal(csp['default-src'], "'self'");
	assert.equal(csp['script-src'], "'self'");
	assert.equal(csp['object-src'], "'none'");
	assert.equal(csp['base-uri'], "'none'");
	const sources = Object.entries(csp).flatMap(([directive, value]) => value.split(' ').map((source) => [directive, source]));
	for (const [directive, source] of sources) {
		assert.ok(!['*', 'http:', 'https:', "'unsafe-eval'"].includes(source), `${directive} allows ${source}`);
		// Style attributes only. They carry the stagger of the welcome page and the sizes of the charts.
		if (source === "'unsafe-inline'") assert.equal(directive, 'style-src-attr');
		if (source.startsWith('http')) assert.equal(source, 'http://ipc.localhost');
	}
	// Without these two, commands fall back to a slower way that cannot carry the recorder's pictures as bytes.
	assert.match(csp['connect-src'], /(^| )ipc:( |$)/);
	assert.match(csp['connect-src'], /(^| )http:\/\/ipc\.localhost( |$)/);
});
