// Signs the built Windows installer and writes the latest.json that installed apps read from the newest release.
// Run by the desktop workflow from apps/desktop, against a version tag.
import { execSync } from 'node:child_process';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

/** The key id inside a minisign public key or signature, as Tauri stores them: the whole text file in base64. */
export function keyId(base64File) {
	const line = Buffer.from(base64File, 'base64').toString('utf8').split('\n')[1];
	return Buffer.from(line, 'base64').subarray(2, 10).toString('hex');
}

export function manifest({ version, repository, installer, signature, date }) {
	return {
		version,
		pub_date: date,
		platforms: {
			'windows-x86_64': {
				signature,
				url: `https://github.com/${repository}/releases/download/v${version}/${installer}`
			}
		}
	};
}

function main() {
	const config = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8'));
	const pubkey = config.plugins.updater.pubkey;
	if (!pubkey) {
		console.log('::warning::no updater key in tauri.conf.json: this installer will not update itself');
		return;
	}
	if (!process.env.TAURI_SIGNING_PRIVATE_KEY) {
		throw new Error('tauri.conf.json has an updater key, so the secret TAURI_SIGNING_PRIVATE_KEY is required');
	}

	const folder = 'src-tauri/target/release/bundle/nsis';
	const installers = readdirSync(folder).filter((name) => name.endsWith('-setup.exe') && name.includes(`_${config.version}_`));
	if (installers.length !== 1) throw new Error(`expected one installer of ${config.version}, found ${installers.length}`);
	const [installer] = installers;

	execSync(`npm run --silent tauri -- signer sign --app-version ${config.version} "${join(folder, installer)}"`, { stdio: ['ignore', 'ignore', 'inherit'] });
	const signature = readFileSync(join(folder, `${installer}.sig`), 'utf8').trim();
	// A secret that does not belong to the key in the app would make every installed app refuse the update.
	if (keyId(signature) !== keyId(pubkey)) throw new Error('TAURI_SIGNING_PRIVATE_KEY does not match the key in tauri.conf.json');

	const latest = manifest({
		version: config.version,
		repository: process.env.GITHUB_REPOSITORY,
		installer,
		signature,
		date: new Date().toISOString()
	});
	writeFileSync(join(folder, 'latest.json'), JSON.stringify(latest, null, 2) + '\n');
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
