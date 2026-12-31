// Parallax's local API, signed the way the parallax command signs (tracker/crates/core/src/local_auth.rs): the secret in
// local-api.secret is never sent, and nothing is sent to whatever cannot show it knows it. Only 127.0.0.1, ever.

import { createHash, createHmac, randomBytes, timingSafeEqual } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { request } from 'node:http';
import { homedir } from 'node:os';
import { join } from 'node:path';

const API_PORT = 24826;
const TIMEOUT_MS = 2000;
const PATH = '/v1/evidence';

export function dataDir(env = process.env, platform = process.platform, home = homedir()): string {
  if (env.PARALLAX_DIR) return env.PARALLAX_DIR;
  if (platform === 'win32') return join(env.LOCALAPPDATA || join(home, 'AppData', 'Local'), 'Parallax');
  if (platform === 'darwin') return join(home, 'Library', 'Application Support', 'Parallax');
  return join(env.XDG_DATA_HOME || join(home, '.local', 'share'), 'parallax');
}

export function mac(secret: string, parts: string[]): string {
  return createHmac('sha256', secret).update(['parallax-local-v1', ...parts].join('\n')).digest('hex');
}

interface Reply { status: number; body: string }

function http(port: number, method: string, path: string, headers: Record<string, string>, body?: string): Promise<Reply> {
  return new Promise((resolve, reject) => {
    const req = request({ host: '127.0.0.1', port, method, path, headers, timeout: TIMEOUT_MS, agent: false }, (res) => {
      let text = '';
      res.setEncoding('utf8');
      res.on('data', (chunk) => {
        text += chunk;
        if (text.length > 4096) req.destroy(new Error('reply too long'));
      });
      res.on('end', () => resolve({ status: res.statusCode ?? 0, body: text }));
      res.on('error', reject);
    });
    req.on('timeout', () => req.destroy(new Error('timed out')));
    req.on('error', reject);
    req.end(body);
  });
}

/** Sends one report. False when parallaxd is not there, is older, or could not show it is this account's. */
export async function send(report: object, env = process.env): Promise<boolean> {
  try {
    const secret = (await readFile(join(dataDir(env), 'local-api.secret'), 'utf8')).trim();
    if (!secret) return false;
    // For trying the plugin against a parallaxd that is not the running one.
    const port = Number(env.PARALLAX_API_PORT) || API_PORT;
    const clientNonce = randomBytes(24).toString('base64url');
    const hello = await http(port, 'GET', '/v1/challenge', { 'X-Parallax-Client-Nonce': clientNonce });
    if (hello.status !== 200) return false;
    const { nonce, proof } = JSON.parse(hello.body);
    if (typeof nonce !== 'string' || !/^[A-Za-z0-9._-]{16,128}$/.test(nonce) || typeof proof !== 'string') return false;
    const expected = mac(secret, ['server', clientNonce, nonce]);
    if (proof.length !== expected.length || !timingSafeEqual(Buffer.from(proof), Buffer.from(expected))) return false;
    const body = JSON.stringify(report);
    const digest = createHash('sha256').update(body).digest('hex');
    const reply = await http(port, 'POST', PATH, {
      'Content-Type': 'application/json',
      'Content-Length': String(Buffer.byteLength(body)),
      'X-Parallax-Nonce': nonce,
      'X-Parallax-Client-Nonce': clientNonce,
      'X-Parallax-Auth': `${digest}.${mac(secret, ['request', nonce, clientNonce, 'POST', PATH, digest])}`,
    }, body);
    return reply.status === 200;
  } catch {
    return false;
  }
}
