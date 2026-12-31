export interface Box {
	x: number;
	y: number;
	w: number;
	h: number;
}

/**
 * Cuts a `width` by `height` rectangle into one box per value, each with its share of the area and as close to square
 * as the order allows (Bruls, Huizing and van Wijk's squarified treemap). Give the values largest first.
 */
export function squarify(values: readonly number[], width: number, height: number): Box[] {
	const total = values.reduce((n, v) => n + v, 0);
	if (total <= 0 || width <= 0 || height <= 0) return [];
	const areas = values.map((v) => (v * width * height) / total);
	const out: Box[] = [];
	let { x, y, w, h } = { x: 0, y: 0, w: width, h: height };

	// The least square box of a row laid along `side`: 1 is a square.
	const worst = (row: number[], side: number) => {
		const sum = row.reduce((n, a) => n + a, 0);
		return Math.max((side * side * Math.max(...row)) / (sum * sum), (sum * sum) / (side * side * Math.min(...row)));
	};

	for (let i = 0; i < areas.length; ) {
		const side = Math.min(w, h);
		const row = [areas[i++]];
		while (i < areas.length && worst([...row, areas[i]], side) <= worst(row, side)) row.push(areas[i++]);
		const thick = row.reduce((n, a) => n + a, 0) / side;
		const down = w >= h; // a column on the left, or a row along the top
		let along = 0;
		for (const area of row) {
			const length = area / thick;
			out.push(down ? { x, y: y + along, w: thick, h: length } : { x: x + along, y, w: length, h: thick });
			along += length;
		}
		if (down) ({ x, w } = { x: x + thick, w: w - thick });
		else ({ y, h } = { y: y + thick, h: h - thick });
	}
	return out;
}
