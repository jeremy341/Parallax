import assert from 'node:assert/strict';
import { test } from 'node:test';

import { classify, isReportableTab } from '../src/classify.js';

test('private and incognito tabs are not reported', () => {
  assert.equal(isReportableTab({ url: 'https://docs.rs/private', incognito: true }), false);
  assert.equal(isReportableTab({ url: 'https://docs.rs/private', incognito: false }), true);
  assert.equal(isReportableTab({ url: 'https://docs.rs/private' }), true);
  assert.equal(isReportableTab(undefined), false);
  assert.equal(isReportableTab({ incognito: false }), false);
});

test('local addresses report their port', () => {
  assert.deepEqual(classify('http://localhost:3000/app'), { kind: 'local', port: 3000 });
  assert.deepEqual(classify('http://127.0.0.1:8080/'), { kind: 'local', port: 8080 });
  assert.deepEqual(classify('http://127.1.2.3:5173/x'), { kind: 'local', port: 5173 });
  assert.deepEqual(classify('http://[::1]:4000/'), { kind: 'local', port: 4000 });
  assert.deepEqual(classify('http://app.localhost:3000/'), { kind: 'local', port: 3000 });
  assert.deepEqual(classify('http://0.0.0.0:8000/'), { kind: 'local', port: 8000 });
  assert.deepEqual(classify('http://localhost/'), { kind: 'local', port: 80 });
  assert.deepEqual(classify('https://localhost/'), { kind: 'local', port: 443 });
  assert.deepEqual(classify('https://LOCALHOST:8443/'), { kind: 'local', port: 8443 });
});

test('file pages and browser pages have no port to look up and count as other', () => {
  assert.deepEqual(classify('file:///home/me/site/index.html'), { kind: 'other' });
  for (const url of ['chrome://extensions', 'about:blank', 'moz-extension://x/popup.html', 'data:text/html,hi', 'blob:https://docs.rs/id', 'view-source:http://localhost:3000', 'ftp://localhost/']) {
    assert.deepEqual(classify(url), { kind: 'other' }, url);
  }
});

test('lookalikes of local hosts are not local', () => {
  for (const url of ['http://localhost.evil.com:3000/', 'http://evil.com/localhost', 'http://127.0.0.1.evil.com/', 'http://notlocalhost:3000/', 'http://128.0.0.1:3000/']) {
    assert.equal(classify(url).kind, 'other', url);
  }
});

test('every other website is other, whatever it is', () => {
  for (const url of [
    'https://docs.rs/serde', 'https://developer.mozilla.org/en-US/docs/Web/API', 'https://claude.ai/code/abc',
    'https://chatgpt.com/codex', 'https://mine.example.com/dashboard', 'https://octo.github.io/cool-app/',
  ]) {
    assert.deepEqual(classify(url), { kind: 'other' }, url);
  }
});

test('results never contain the url', () => {
  for (const url of [
    'https://example.com/secret?token=abc',
    'http://localhost:3000/secret?token=abc',
    'http://user:password@localhost:3000/private?token=secret',
  ]) {
    assert.ok(!JSON.stringify(classify(url)).includes('secret'), url);
    assert.ok(!JSON.stringify(classify(url)).includes('password'), url);
  }
});

test('credentials do not affect the host classification or leave the classifier', () => {
  const url = 'https://user:password@docs.rs/private?token=secret';
  assert.deepEqual(classify(url, { context: true }), { kind: 'docs' });
  assert.doesNotMatch(JSON.stringify(classify(url, { context: true })), /user|password|private|secret/);
});

test('IDN and homograph hosts do not match approved documentation hosts', () => {
  const greekOmicron = `https://d\u03bfcs.rs/`;
  for (const url of [greekOmicron, 'https://docs.rs.evil.example/', 'https://docs-rs.example/']) {
    assert.deepEqual(classify(url, { context: true }), { kind: 'other' }, url);
  }
});

test('invalid and out-of-range ports fail closed', () => {
  for (const url of ['http://localhost:65536/', 'http://localhost:not-a-port/']) {
    assert.deepEqual(classify(url), { kind: 'other' }, url);
  }
});

test('a broken url still classifies', () => {
  assert.deepEqual(classify(''), { kind: 'other' });
  assert.deepEqual(classify('not a url'), { kind: 'other' });
});
