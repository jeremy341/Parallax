// Sends picture-check pictures for real, with made-up footage: the app's Rust sending code, the tracker's local API on
// a data folder and port of its own, a local server with mock sign-in and its picture folder. Windows. Needs a Postgres
// container (E2E_PG_CONTAINER, E2E_PG_URL) and cargo. Run from apps/desktop: node tests/e2e-proof.mjs
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readdirSync, rmSync } from 'node:fs';
import { createServer, request as httpRequest } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const container = process.env.E2E_PG_CONTAINER ?? 'pl-platform-pg';
const database = 'desktop_e2e';
const databaseUrl = `${process.env.E2E_PG_URL ?? 'postgres://postgres:test@127.0.0.1:55444'}/${database}`;
const SERVER = 'http://127.0.0.1:8791';

const psql = (db, sql) => execFileSync('docker', ['exec', container, 'psql', '-U', 'postgres', '-d', db, '-v', 'ON_ERROR_STOP=1', '-qAtc', sql], { encoding: 'utf8' }).trim();

/** Builds, and returns the program that was built. */
function cargo(dir, args, name) {
	const run = spawnSync('cargo', [...args, '--message-format=json-render-diagnostics'], { cwd: join(root, dir), encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'inherit'] });
	if (run.status !== 0) throw new Error(`cargo failed for ${name}`);
	const out = run.stdout;
	const built = out.split('\n').filter((l) => l.startsWith('{')).map((l) => JSON.parse(l))
		.filter((m) => m.reason === 'compiler-artifact' && m.executable && m.target.name === name);
	if (!built.length) throw new Error(`nothing built for ${name}`);
	return built.at(-1).executable;
}

const serverExe = cargo('tracker', ['build', '-p', 'parallax-server'], 'parallax-server');
const trackerTests = cargo('tracker', ['test', '-p', 'parallax-agent', '--no-run'], 'parallaxd');
const appTests = cargo('apps/desktop/src-tauri', ['test', '--lib', '--no-run'], 'parallax_desktop_lib');

const temp = mkdtempSync(join(tmpdir(), 'parallax-e2e-'));
const dirs = { daemon: join(temp, 'daemon'), proof: join(temp, 'proof') };
Object.values(dirs).forEach((d) => mkdirSync(d));
const children = [];
const start = (program, args, env, stdio) => {
	const child = spawn(program, args, { env: { ...process.env, ...env }, stdio });
	children.push(child);
	return child;
};

// Between the tracker and the server, so that the connection can be broken and what was sent counted.
let allowed = Infinity;
let puts = [];
let requestId = null;
const onServer = (id) => ({
	sent: psql(database, `SELECT sent_at IS NOT NULL FROM proof_requests WHERE id = ${id}`) === 't',
	rows: psql(database, `SELECT at_ms FROM proof_pictures WHERE request_id = ${id} ORDER BY at_ms`).split('\n').filter(Boolean).map(Number),
	files: (() => {
		try {
			return readdirSync(join(dirs.proof, String(id))).map(Number).sort((a, b) => a - b);
		} catch {
			return [];
		}
	})()
});
const proxy = createServer((req, res) => {
	const url = new URL(req.url, 'http://proxy');
	if (url.pathname.startsWith('/__')) {
		let answer = {};
		if (url.pathname === '/__break') {
			allowed = Number(url.searchParams.get('after'));
			puts = [];
		} else if (url.pathname === '/__heal') {
			allowed = Infinity;
			puts = [];
		} else if (url.pathname === '/__puts') answer = { puts };
		else if (url.pathname === '/__server') answer = onServer(Number(url.searchParams.get('id')));
		return res.end(JSON.stringify(answer));
	}
	const picture = req.method === 'PUT' && url.pathname.includes('/pictures/');
	if (allowed <= 0) return req.socket.destroy();
	if (picture) {
		allowed--;
		puts.push(url.pathname);
	}
	const onward = httpRequest(SERVER + req.url, { method: req.method, headers: req.headers }, (answer) => {
		res.writeHead(answer.statusCode, answer.headers);
		answer.pipe(res);
	});
	onward.on('error', () => req.socket.destroy());
	req.pipe(onward);
});

const freePort = () =>
	new Promise((resolve) => {
		const probe = createServer().listen(0, '127.0.0.1', () => {
			const { port } = probe.address();
			probe.close(() => resolve(port));
		});
	});

/** A browser's session: signs in through the mock provider and posts forms. */
async function signIn() {
	const jar = new Map();
	const visit = async (url, form) => {
		const response = await fetch(new URL(url, SERVER), {
			method: form ? 'POST' : 'GET',
			body: form && new URLSearchParams(form),
			redirect: 'manual',
			headers: { cookie: [...jar].map(([k, v]) => `${k}=${v}`).join('; '), ...(form && { origin: SERVER }) }
		});
		for (const cookie of response.headers.getSetCookie()) {
			const [pair] = cookie.split(';');
			jar.set(pair.slice(0, pair.indexOf('=')), pair.slice(pair.indexOf('=') + 1));
		}
		if (response.status >= 400) throw new Error(`${url}: ${response.status} ${await response.text()}`);
		return response;
	};
	const authorize = new URL((await visit('/auth/login')).headers.get('location'), SERVER);
	const back = await visit(authorize.pathname, {
		...Object.fromEntries(authorize.searchParams),
		name: 'Sample Person',
		email: 'sample@example.com',
		verification_status: 'verified'
	});
	await visit(back.headers.get('location'));
	return visit;
}

const heard = (child, pattern) =>
	new Promise((resolve, reject) => {
		createInterface({ input: child.stdout }).on('line', (line) => {
			const found = line.match(pattern);
			if (found) resolve(found[1]);
		});
		child.on('exit', (code) => reject(new Error(`ended with ${code} before ${pattern}`)));
	});

try {
	psql('postgres', `DROP DATABASE IF EXISTS ${database} WITH (FORCE)`);
	psql('postgres', `CREATE DATABASE ${database}`);
	const serverEnv = { DATABASE_URL: databaseUrl, BIND: '127.0.0.1:8791', PUBLIC_URL: SERVER, PARALLAX_AUTH: 'mock', PARALLAX_PROOF_DIR: dirs.proof };
	execFileSync(serverExe, ['migrate'], { env: { ...process.env, ...serverEnv }, stdio: 'ignore' });
	// A server that is already there would be used by mistake.
	await new Promise((resolve, reject) => createServer().once('error', reject).listen(8791, '127.0.0.1', function () {
		this.close(resolve);
	}));
	start(serverExe, ['serve'], serverEnv, 'ignore');
	for (let i = 0; ; i++) {
		if (await fetch(`${SERVER}/auth/login`, { redirect: 'manual' }).catch(() => null)) break;
		if (i > 100) throw new Error('the server did not start');
		await new Promise((r) => setTimeout(r, 100));
	}
	await new Promise((resolve) => proxy.listen(0, '127.0.0.1', resolve));
	const proxyUrl = `http://127.0.0.1:${proxy.address().port}`;

	const port = await freePort();
	const own = { PARALLAX_DIR: dirs.daemon, PARALLAX_E2E_DIR: dirs.daemon, PARALLAX_E2E_PORT: String(port), COMPUTERNAME: 'e2e-computer' };
	const tracker = start(trackerTests, ['--ignored', '--exact', '--nocapture', 'proof_e2e::serve_the_local_api_for_the_desktop_app'],
		{ ...own, PARALLAX_E2E_SERVER: proxyUrl }, ['pipe', 'pipe', 'inherit']);
	const code = heard(tracker, /e2e code (\S+)/);
	const ready = heard(tracker, /(e2e ready)/);
	code.catch(() => {});
	ready.catch(() => {});
	const browse = await signIn();
	const form = await (await browse('/device')).text();
	const csrf = form.match(/name="csrf" value="([^"]+)"/)[1];
	await browse('/device/approve', { code: await code, csrf });
	await ready;
	console.log('server, account and computer are there; the tracker serves port', port);

	// The timing rules would need days of counted time, so the request is put there by hand.
	const from = Math.floor(Date.now() / 1000) - 900;
	requestId = psql(database, `INSERT INTO proof_requests (user_id, device_id, reason, day, start_ts, end_ts, due_ts)
		SELECT user_id, id, 'random', current_date, ${from}, ${from + 600}, ${from + 600 + 7 * 86400} FROM devices RETURNING id`);

	const app = start(appTests, ['--ignored', '--exact', '--nocapture', 'recorder::proof::e2e::pictures_reach_the_server_and_come_back_out'],
		{ ...own, PARALLAX_E2E_PROXY: proxyUrl, PARALLAX_PROOF_DIR: dirs.proof }, 'inherit');
	const status = await new Promise((resolve) => app.on('exit', resolve));
	if (status !== 0) throw new Error(`the app's run failed (${status})`);
	console.log('passed');
} finally {
	for (const child of children.reverse()) child.kill();
	proxy.close();
	proxy.closeAllConnections();
	await new Promise((r) => setTimeout(r, 500));
	try {
		psql('postgres', `DROP DATABASE IF EXISTS ${database} WITH (FORCE)`);
	} finally {
		rmSync(temp, { recursive: true, force: true });
	}
}
