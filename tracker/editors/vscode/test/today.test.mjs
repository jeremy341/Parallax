import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createHash } from 'node:crypto';
import test from 'node:test';
import { ask, mac } from '../out/daemon.js';
import { dashboardUrl, statusBar } from '../out/today.js';

test('the status bar says today, the project, a pause and off', () => {
  const today = { secs: 8040, folder: { project: 'ada/game', secs: 3600 } };
  assert.deepEqual(statusBar(today, 0), {
    text: '$(clock) 2h 14m',
    tooltip: 'Counted today on this computer: 2h 14m\nada/game: 1h 00m',
  });
  assert.equal(statusBar({ secs: 60, folder: null }, 0).tooltip, 'Counted today on this computer: 1m');
  assert.match(statusBar({ secs: 60, paused_until: 100 }, 0).tooltip, /Paused until/);
  assert.equal(statusBar({ secs: 60, paused_until: 100 }, 200_000).text, '$(clock) 1m');
  assert.equal(statusBar({ secs: 60, tracking_off: true }).text, '$(circle-slash) Parallax off');
});

test('the dashboard is the linked server’s, and only a web address', () => {
  assert.equal(dashboardUrl('https://example.test/'), 'https://example.test/app/');
  assert.equal(dashboardUrl('file:///etc/passwd'), 'https://parallax.dino.icu/app/');
  assert.equal(dashboardUrl(undefined), 'https://parallax.dino.icu/app/');
});

test('an answer is believed only when it is signed', async () => {
  const SECRET = 'a-test-secret';
  const NONCE = '1.abcdefghijklmnop.tag';
  let sign = true;
  const server = createServer((req, res) => {
    const client = req.headers['x-parallax-client-nonce'];
    if (req.url === '/v1/challenge') return res.end(JSON.stringify({ nonce: NONCE, proof: mac(SECRET, ['server', client, NONCE]) }));
    const body = JSON.stringify({ secs: 5 });
    const digest = createHash('sha256').update(body).digest('hex');
    if (sign) res.setHeader('X-Parallax-Proof', mac(SECRET, ['reply', NONCE, client, '200', digest]));
    res.end(body);
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  const dir = await mkdtemp(join(tmpdir(), 'parallax-plugin-'));
  await writeFile(join(dir, 'local-api.secret'), SECRET);
  const env = { PARALLAX_DIR: dir, PARALLAX_API_PORT: String(server.address().port) };
  assert.deepEqual(await ask('GET', '/v1/today', undefined, env), { ok: true, body: { secs: 5 } });
  sign = false;
  assert.equal(await ask('GET', '/v1/today', undefined, env), undefined);
  server.close();
  await rm(dir, { recursive: true, force: true });
});
