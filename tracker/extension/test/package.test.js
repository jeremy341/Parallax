import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const extension = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const python = process.platform === 'win32' ? 'python' : 'python3';
const cargo = readFileSync(resolve(extension, '../Cargo.toml'), 'utf8');
const releaseVersion = cargo.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
assert.ok(releaseVersion, 'tracker workspace declares its release version');

test('Chrome and Firefox packages use the workspace version and contain runtime files only', () => {
  const output = mkdtempSync(join(tmpdir(), 'parallax-extension-package-'));
  try {
    for (const target of ['chrome', 'firefox']) {
      execFileSync(python, ['tools/package.py', target, '--output-dir', output], { cwd: extension, stdio: 'pipe' });
      const directory = join(output, target);
      const manifest = JSON.parse(readFileSync(join(directory, 'manifest.json'), 'utf8'));
      assert.equal(manifest.manifest_version, 3);
      assert.equal(manifest.version, releaseVersion);
      assert.match(readFileSync(join(directory, 'version.js'), 'utf8'), new RegExp(`EXTENSION_VERSION = '${releaseVersion}'`));
      if (target === 'chrome') assert.equal(manifest.minimum_chrome_version, '116');
      if (target === 'firefox') assert.equal(manifest.browser_specific_settings.gecko.strict_min_version, '140.0');

      const archive = join(output, `parallax-${target}-${releaseVersion}.zip`);
      assert.ok(existsSync(archive), `${target} archive exists`);
      const contents = JSON.parse(execFileSync(python, [
        '-c',
        'import json,sys,zipfile; z=zipfile.ZipFile(sys.argv[1]); print(json.dumps({"entries":z.namelist(),"manifest":json.loads(z.read("manifest.json")),"version":z.read("version.js").decode()}))',
        archive,
      ], { encoding: 'utf8' }));
      const { entries } = contents;
      assert.ok(entries.includes('manifest.json'));
      assert.ok(entries.includes('icons/icon-16.png'));
      assert.ok(entries.includes('popup.html'));
      for (const file of ['content.js', 'textparts.js', 'docstext.js']) assert.ok(entries.includes(file), file);
      assert.deepEqual(contents.manifest.host_permissions, ['http://127.0.0.1:24826/*'], 'an update asks for no new access');
      assert.deepEqual(contents.manifest.permissions, ['tabs', 'alarms', 'storage']);
      assert.equal(contents.manifest.content_scripts, undefined);
      assert.equal(contents.manifest.version, releaseVersion, `${target} zip manifest matches the workspace version`);
      assert.match(contents.version, new RegExp(`EXTENSION_VERSION = '${releaseVersion}'`));
      assert.ok(!entries.includes('manifest.chrome.json'));
      assert.ok(!entries.includes('manifest.firefox.json'));
      assert.ok(!entries.includes('package.json'));
      assert.ok(entries.every((entry) => !/(^|\/)(test|tools|node_modules|\.git)(\/|$)/i.test(entry)), 'archive has no development files');
    }
  } finally {
    rmSync(output, { recursive: true, force: true });
  }
});
