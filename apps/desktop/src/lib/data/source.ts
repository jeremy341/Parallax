// Where the pages get their numbers. The pages talk only to a `DataSource`.
//
// The numbers belong to the server (`/api/app/dashboard`, `/api/app/project`), not to the daemon. How the app signs
// in to those routes is an OPEN decision (a browser session in a webview, or a token-authenticated read path), so
// `httpSource` is a typed stub that says so, and the default source is `mockSource`: clearly labelled sample data.
import { buildSampleDashboard, buildSampleProject, localToday, SCENARIOS, type Scenario } from './mock';
import type { Dashboard, Project } from './types';

export type DataErrorKind =
	| 'not-connected' // the app has no way to read the server yet
	| 'signed-out' // 401
	| 'not-found' // 404
	| 'unreachable' // network, timeout, 5xx
	| 'failed'; // anything else

/** An error with a plain, user-readable message. `kind` lets a page choose the wording and the retry. */
export class DataError extends Error {
	constructor(
		readonly kind: DataErrorKind,
		message: string
	) {
		super(message);
		this.name = 'DataError';
	}
}

export interface DataSource {
	/** 'mock' is sample data and must be marked as such wherever it is shown. */
	readonly kind: 'mock' | 'http';
	/** A short name for the marker, e.g. "Sample data". */
	readonly label: string;
	/** The signed-in user's dashboard: history, today, projects, classes, languages. Rejects with DataError. */
	dashboard(signal?: AbortSignal): Promise<Dashboard>;
	/** One project's page. Rejects with DataError('not-found') when there is none. `name` is the project id. */
	project(name: string, signal?: AbortSignal): Promise<Project>;
}

const wait = (ms: number, signal?: AbortSignal) =>
	new Promise<void>((resolve, reject) => {
		const timer = setTimeout(resolve, ms);
		signal?.addEventListener('abort', () => {
			clearTimeout(timer);
			reject(new DOMException('Aborted', 'AbortError'));
		});
	});

export interface MockOptions {
	/** YYYY-MM-DD. Defaults to the local date. */
	today?: string;
	scenario?: Scenario;
	/** Pretend the request takes this long (ms). */
	latency?: number;
	/** Reject every request with this message, to see the error state. */
	fail?: string;
}

/** Sample data, deterministic for a given date and scenario. */
export function createMockSource(options: MockOptions = {}): DataSource {
	const { scenario = 'full', latency = 250, fail } = options;
	const today = () => options.today ?? localToday();
	const delay = async (signal?: AbortSignal) => {
		await wait(latency, signal);
		if (fail) throw new DataError('unreachable', fail);
	};
	return {
		kind: 'mock',
		label: 'Sample data',
		async dashboard(signal) {
			await delay(signal);
			return buildSampleDashboard(today(), scenario);
		},
		async project(name, signal) {
			await delay(signal);
			const project = buildSampleProject(name, today(), scenario);
			if (!project) throw new DataError('not-found', `There is no sample project called “${name}”.`);
			return project;
		}
	};
}

/** Not connected yet: it throws. Do not implement auth here until the decision is made. */
export const httpSource: DataSource = {
	kind: 'http',
	label: 'Parallax server',
	async dashboard() {
		throw new DataError('not-connected', 'The app is not connected to your Parallax account yet. Sign-in for dashboard data has not been decided.');
	},
	async project() {
		throw new DataError('not-connected', 'The app is not connected to your Parallax account yet. Sign-in for dashboard data has not been decided.');
	}
};

export const mockSource: DataSource = createMockSource();

/** `?sample=empty|no-history|no-agent-times|slow|error` picks a sample state on mockSource (a development aid). */
export function sourceFromQuery(params: URLSearchParams): DataSource {
	const sample = params.get('sample');
	if (sample === 'error') return createMockSource({ fail: 'The sample server is not answering. This is the error state.' });
	if (sample === 'slow') return createMockSource({ latency: 4000 });
	if (sample && (SCENARIOS as string[]).includes(sample)) return createMockSource({ scenario: sample as Scenario });
	return mockSource;
}

let active: DataSource = mockSource;
/** The source the pages use. mockSource until the sign-in decision is made. */
export const getSource = () => active;
export const setSource = (next: DataSource) => {
	active = next;
};
