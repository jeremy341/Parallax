// The parts a ring or a treemap draws: the largest names in their own colours, and the rest together.
import { OTHER_COLOUR, TOP_SLICES, topAndRest, type Total } from './analytics';
import { UNKNOWN_COLOUR, brandColour, inkOn, type BrandKind } from './brand';
import { unreported } from './format';

/** Time with no name: a light neutral, darker than "Other" so the two can be told apart. */
const NO_NAME_COLOUR = 'color-mix(in srgb, var(--muted) 45%, var(--cat-other))';

/** A language, app or system is drawn in the colour people know it by. */
export const colourOf = (kind: BrandKind, name: string, label: string) => (name === '' ? NO_NAME_COLOUR : (brandColour(kind, label) ?? UNKNOWN_COLOUR));

export function ringParts(totals: readonly Total[], kind: BrandKind, label: (n: string) => string) {
	const { shown, rest } = topAndRest(totals, TOP_SLICES);
	const parts = shown.map((t) => ({ id: t.name, label: label(t.name), seconds: t.counted_s, colour: colourOf(kind, t.name, label(t.name)) }));
	return rest > 0 ? [...parts, { id: ' rest', label: 'Other', seconds: rest, colour: OTHER_COLOUR }] : parts;
}

/** Past this many languages the rest share one box, so the others stay big enough to name. */
const BOXES = 7;
export function mapParts(totals: readonly Total[]) {
	const { shown, rest } = topAndRest(totals, BOXES);
	const parts = shown.map((t) => {
		const colour = colourOf('language', t.name, t.name);
		return { id: t.name, label: unreported(t.name), seconds: t.counted_s, colour, ink: t.name === '' ? 'var(--ink)' : inkOn(colour) };
	});
	return rest > 0 ? [...parts, { id: ' rest', label: 'Other', seconds: rest, colour: OTHER_COLOUR, ink: 'var(--ink)' }] : parts;
}

/** A report's named totals in the shape the helpers above read. */
export const asTotals = (list: readonly { name: string; seconds: number }[]): Total[] => list.map((t) => ({ name: t.name, counted_s: t.seconds, agent_s: 0 }));
