// The browser's stand-in for snapshots. It captures nothing: its pictures are drawn here and say so.
import { mockState } from '../data/local-mock';
import type { Snapshot, SnapshotSettings } from './types';

const KEYS = ['Ctrl+Alt+F8', 'Ctrl+Shift+F8', 'Alt+F8'];
let settings: SnapshotSettings = { shortcut: null, takes: 'front', intro_seen: false, problem: null, folder: 'C:\\Users\\sample\\AppData\\Local\\app.parallax.desktop\\snapshots', keys: KEYS };
let pending: Snapshot | null = null;
let kept: Snapshot[] | null = null;
let count = 0;

const HOUR = 3_600_000;

function sample(id: string, hoursAgo: number, project: string | null, note: string, commit: [string, string, string] | null): Snapshot {
	return {
		id,
		at_ms: Date.now() - hoursAgo * HOUR,
		project,
		branch: commit?.[0] ?? null,
		commit: commit?.[1] ?? null,
		subject: commit?.[2] ?? null,
		note,
		kind: 'window',
		app: 'Code',
		width: 1280,
		height: 720,
		file: 'png'
	};
}

function all(): Snapshot[] {
	kept ??=
		mockState() === 'empty' || mockState() === 'local-empty'
			? []
			: [
					sample('s3', 2, 'sample-game', 'Jumping works. The camera still snaps on landing.', ['main', '4f2a9c1', 'Let the player double jump']),
					sample('s2', 27, 'sample-site', 'New landing page, before the text is final.', ['redesign', '91bd0e4', 'Hero and footer']),
					sample('s1', 51, 'sample-game', '', ['main', '0c3e7aa', 'First level tiles'])
				];
	return kept;
}

const intro = () => {
	const seen = new URLSearchParams(typeof location === 'undefined' ? '' : location.search).get('intro');
	if (seen === 'seen') settings = { ...settings, intro_seen: true };
};

function draw(label: string): Promise<Blob> {
	const canvas = document.createElement('canvas');
	[canvas.width, canvas.height] = [1280, 720];
	const c = canvas.getContext('2d')!;
	c.fillStyle = '#23262d';
	c.fillRect(0, 0, 1280, 720);
	c.fillStyle = '#31353e';
	for (let i = 0; i < 9; i++) c.fillRect(80, 170 + i * 52, 260 + ((i * 173) % 640), 22);
	c.fillStyle = '#e7e4df';
	c.font = '36px sans-serif';
	c.fillText('Sample picture, nothing was captured', 80, 90);
	c.fillText(label, 80, 136);
	return new Promise((done, failed) => canvas.toBlob((b) => (b ? done(b) : failed(new Error('No picture'))), 'image/png'));
}

export const mockSnapshots = {
	settings: async () => {
		intro();
		return { ...settings };
	},
	setSettings: async (shortcut: string | null, takes: SnapshotSettings['takes'], intro_seen: boolean) => {
		settings = { ...settings, shortcut, takes, intro_seen };
		return { ...settings };
	},
	take: async (source: string) => {
		pending = { ...sample(`new${++count}`, 0, 'sample-game', '', ['main', '4f2a9c1', 'Let the player double jump']), kind: source.startsWith('screen') ? 'screen' : 'window' };
		return { ...pending };
	},
	pending: async () => (pending ? { ...pending } : null),
	pendingPicture: () => draw('Waiting to be kept'),
	keep: async (note: string) => {
		if (!pending) throw new Error('No picture is waiting.');
		const done = { ...pending, note: note.trim() };
		all().unshift(done);
		pending = null;
		return done;
	},
	discard: async () => {
		pending = null;
	},
	list: async () => [...all()],
	picture: (id: string) => draw(id),
	delete: async (id: string) => {
		kept = all().filter((s) => s.id !== id);
	},
	saveCopy: async (id: string) => `C:\\Users\\sample\\Downloads\\parallax-${id}.png`,
	openFolder: async () => {}
};
