// Parallax's local API, signed the way the parallax command signs (tracker/crates/core/src/local_auth.rs): the secret in
// local-api.secret is never sent, and nothing is sent to whatever cannot show it knows it. Only 127.0.0.1, ever.

import { createHash, createHmac, randomBytes, timingSafeEqual } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { request } from 'node:http';
import { homedir } from 'node:os';
import { join } from 'node:path';

const API_PORT = 24826;
const TIMEOUT_MS = 2000;
const EVIDENCE = '/v1/evidence';

export function dataDir(env = process.env, platform = process.platform, home = homedir()): string {
  if (env.PARALLAX_DIR) return env.PARALLAX_DIR;
  if (platform === 'win32') return join(env.LOCALAPPDATA || join(home, 'AppData', 'Local'), 'Parallax');
  if (platform === 'darwin') return join(home, 'Library', 'Application Support', 'Parallax');
  return join(env.XDG_DATA_HOME || join(home, '.local', 'share'), 'parallax');
}

export function mac(secret: string, parts: string[]): string {
  return createHmac('sha256', secret).update(['parallax-local-v1', ...parts].join('\n')).digest('hex');
}

interface Reply { status: number; body: string; proof?: string }

function http(port: number, method: string, path: string, headers: Record<string, string>, body?: string): Promise<Reply> {
  return new Promise((resolve, reject) => {
    const req = request({ host: '127.0.0.1', port, method, path, headers, timeout: TIMEOUT_MS, agent: false }, (res) => {
      let text = '';
      res.setEncoding('utf8');
      res.on('data', (chunk) => {
        text += chunk;
        if (text.length > 16384) req.destroy(new Error('reply too long'));
      });
      res.on('end', () => resolve({ status: res.statusCode ?? 0, body: text, proof: res.headers['x-parallax-proof'] as string | undefined }));
      res.on('error', reject);
    });
    req.on('timeout', () => req.destroy(new Error('timed out')));
    req.on('error', reject);
    req.end(body);
  });
}

const equal = (a: string, b: string) => a.length === b.length && timingSafeEqual(Buffer.from(a), Buffer.from(b));
const sha256 = (text: string) => createHash('sha256').update(text).digest('hex');

/** One signed call. Nothing when parallaxd is not there, is older, or could not show it is this account's. */
async function signed(method: 'GET' | 'POST', path: string, report: object | undefined, env: NodeJS.ProcessEnv): Promise<{ status: number; body: string; proven: boolean } | undefined> {
  try {
    const secret = (await readFile(join(dataDir(env), 'local-api.secret'), 'utf8')).trim();
    if (!secret) return undefined;
    // For trying the plugin against a parallaxd that is not the running one.
    const port = Number(env.PARALLAX_API_PORT) || API_PORT;
    const clientNonce = randomBytes(24).toString('base64url');
    const hello = await http(port, 'GET', '/v1/challenge', { 'X-Parallax-Client-Nonce': clientNonce });
    if (hello.status !== 200) return undefined;
    const { nonce, proof } = JSON.parse(hello.body);
    if (typeof nonce !== 'string' || !/^[A-Za-z0-9._-]{16,128}$/.test(nonce) || typeof proof !== 'string') return undefined;
    if (!equal(proof, mac(secret, ['server', clientNonce, nonce]))) return undefined;
    const body = report === undefined ? '' : JSON.stringify(report);
    const digest = sha256(body);
    const headers: Record<string, string> = {
      'X-Parallax-Nonce': nonce,
      'X-Parallax-Client-Nonce': clientNonce,
      'X-Parallax-Auth': `${digest}.${mac(secret, ['request', nonce, clientNonce, method, path, digest])}`,
      // A program of this computer, not a browser: what pausing and asking about a folder require.
      'X-Parallax-Client': 'cli',
    };
    if (method === 'POST') {
      headers['Content-Type'] = 'application/json';
      headers['Content-Length'] = String(Buffer.byteLength(body));
    }
    const reply = await http(port, method, path, headers, method === 'POST' ? body : undefined);
    const expected = mac(secret, ['reply', nonce, clientNonce, String(reply.status), sha256(reply.body)]);
    return { status: reply.status, body: reply.body, proven: equal(reply.proof ?? '', expected) };
  } catch {
    return undefined;
  }
}

/** Sends one report. False when it was not taken. */
export async function send(report: object, env = process.env): Promise<boolean> {
  return (await signed('POST', EVIDENCE, report, env))?.status === 200;
}

/** Asks parallaxd something. Only a reply it signed is believed. */
export async function ask(method: 'GET' | 'POST', path: string, body?: object, env = process.env): Promise<{ ok: boolean; body: any } | undefined> {
  const reply = await signed(method, path, body, env);
  if (!reply?.proven) return undefined;
  try {
    return { ok: reply.status === 200, body: JSON.parse(reply.body) };
  } catch {
    return undefined;
  }
}
