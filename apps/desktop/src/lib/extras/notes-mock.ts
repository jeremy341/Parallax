// The browser's stand-in for the notes. It keeps them while the page is open.
import { mockState } from '../data/local-mock';
import type { Note, Notes } from './types';

let notes: Note[] | null = null;

function all(): Note[] {
	if (notes) return notes;
	const state = mockState();
	if (state === 'empty' || state === 'local-empty') return (notes = []);
	const today = new Date();
	const at = (ago: number, hour: number, minute: number) => new Date(today.getFullYear(), today.getMonth(), today.getDate() - ago, hour, minute).getTime();
	return (notes = [
		{ id: 1, at_ms: at(1, 16, 5), project: 'sample-game', text: 'Doors open when the key is picked up. Sound still missing.' },
		{ id: 2, at_ms: at(0, 9, 2), project: 'sample-site', text: 'Plan: fix the menu on small screens, then the sign-up text.' },
		{ id: 3, at_ms: at(0, 9, 40), project: null, text: 'Ask about the jam deadline.' }
	]);
}

const answer = (): Notes => ({ notes: [...all()].sort((a, b) => a.at_ms - b.at_ms), projects: ['sample-game', 'sample-site'] });

export const mockNotes = {
	list: answer,
	add(text: string, project: string | null): Notes {
		const id = Math.max(0, ...all().map((n) => n.id)) + 1;
		notes = [...all(), { id, at_ms: Date.now(), project, text: text.trim() }];
		return answer();
	},
	delete(id: number): Notes {
		notes = all().filter((n) => n.id !== id);
		return answer();
	}
};
