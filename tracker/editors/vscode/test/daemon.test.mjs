import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { dataDir, mac, send } from '../out/daemon.js';

const SECRET = 'a-test-secret';
const NONCE = '1.abcdefghijklmnop.tag';

/** Stands where parallaxd would and records what it is told. `secret` is the one it knows. */
async function daemon(secret) {
  const calls = [];
  const server = createServer((req, res) => {
    let body = '';
    req.on('data', (c) => (body += c));
    req.on('end', () => {
      calls.push({ method: req.method, url: req.url, headers: req.headers, body });
      const client = req.headers['x-parallax-client-nonce'];
      res.end(req.url === '/v1/challenge' ? JSON.stringify({ nonce: NONCE, proof: mac(secret, ['server', client, NONCE]) }) : '{}');
    });
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  const dir = await mkdtemp(join(tmpdir(), 'parallax-plugin-'));
  await writeFile(join(dir, 'local-api.secret'), SECRET);
  return { calls, env: { PARALLAX_DIR: dir, PARALLAX_API_PORT: String(server.address().port) }, close: async () => {
    server.close();
    await rm(dir, { recursive: true, force: true });
  } };
}

test('a report is signed and the secret never sent', async () => {
  const d = await daemon(SECRET);
  assert.equal(await send({ event: 'focus' }, d.env), true);
  const [, post] = d.calls;
  const client = post.headers['x-parallax-client-nonce'];
  const digest = createHash('sha256').update(post.body).digest('hex');
  assert.equal(post.headers['x-parallax-auth'], `${digest}.${mac(SECRET, ['request', NONCE, client, 'POST', '/v1/evidence', digest])}`);
  assert.ok(!JSON.stringify(d.calls).includes(SECRET));
  await d.close();
});

test('nothing is sent to whatever cannot show it knows the secret', async () => {
  const d = await daemon('somebody-else');
  assert.equal(await send({ event: 'focus', folder: 'private' }, d.env), false);
  assert.equal(d.calls.length, 1);
  await d.close();
});

test('the data folder is the one parallaxd uses', () => {
  assert.equal(dataDir({ PARALLAX_DIR: '/x' }), '/x');
  assert.equal(dataDir({ LOCALAPPDATA: 'L' }, 'win32', 'h'), join('L', 'Parallax'));
  assert.equal(dataDir({}, 'darwin', 'h'), join('h', 'Library', 'Application Support', 'Parallax'));
  assert.equal(dataDir({}, 'linux', 'h'), join('h', '.local', 'share', 'parallax'));
});
