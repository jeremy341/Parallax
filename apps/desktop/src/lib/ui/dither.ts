// The website's orange field for the app: the logo in big pixels, a pixel edge (ordered Bayer dither) that lets the
// page's own colour into the orange, a stir under the pointer and a ring on a click. On a small 2D canvas, no library.
//
// The mark is brand/parallax-mark.svg, seen straight on: its faces are solid and keep the logo's exact proportions, and
// only the extrusion behind them is dithered. The pointer tilts that extrusion a little. One logo unit is a whole number
// of canvas pixels, so the gaps and the line-up of the two long bars survive the pixel grid.
//
// The app sits open all day beside a tracker, so nothing loops. A frame is only drawn while something is still moving
// (the first appearance, the pointer, a ring, the trail dying away), then it stops. Under reduced motion there is one
// still frame and no pointer effect.
//
// Put it on a canvas inside an element marked `data-dither-host`. An empty box marked `data-dither-mark` in the same
// host, 56 by 36 logo units (the mark and room for its tilt), says where the logo goes. The edge takes the page colour
// from `--bg`.

export interface DitherOptions {
	/** Height of the dithered edge along the bottom, in CSS pixels. */
	edge?: number;
	/** The first time in this run of the app, the mark fills in and a ring leaves it. */
	intro?: boolean;
}

// Canvas pixels are little-endian ABGR.
const PAPER = 0xfff6faff;
const ORANGE = 0xff2f70d9;
const DEEP = 0xff12438f;
const INK = 0xff111111;
// The logo's faded block: its ink at 35%, on the orange.
const FADED = 0xff295295;

// The logo's four blocks around its centre, in logo units (the SVG's numbers less 32). All are 13 high.
const HEIGHT = 13;
const BLOCKS = [
	{ x: -26, y: -16, w: 12, kind: 'ink' },
	{ x: -12, y: -16, w: 24, kind: 'paper' },
	{ x: -12, y: 3, w: 24, kind: 'paper' },
	{ x: 14, y: 3, w: 12, kind: 'faded' }
] as const;
// Each block's solid face, then the two faces of its extrusion as [darker, lighter, share of the darker].
const PAINT = {
	paper: { front: PAPER, below: [DEEP, ORANGE, 0.8], beside: [DEEP, ORANGE, 0.45] },
	ink: { front: INK, below: [INK, DEEP, 0.3], beside: [INK, DEEP, 0.6] },
	faded: { front: FADED, below: [DEEP, ORANGE, 0.5], beside: [DEEP, ORANGE, 0.25] }
} as const;

const LIMITS = (() => {
	let bayer = [[0]];
	for (let size = 1; size < 8; size *= 2) {
		bayer = Array.from({ length: size * 2 }, (_, y) =>
			Array.from({ length: size * 2 }, (_, x) => 4 * bayer[y % size][x % size] + [[0, 2], [3, 1]][y < size ? 0 : 1][x < size ? 0 : 1])
		);
	}
	return bayer.flat().map((value) => (value + 0.5) / 64);
})();
const limit = (col: number, row: number) => LIMITS[(row & 7) * 8 + (col & 7)];

/** How far the extrusion reaches at rest, in logo units right and down: a slight tilt. */
const REST = { x: 0.6, y: 1.5 };
/** Set once the intro has played, so coming back to a page does not replay it. */
let played = false;

export function dither(options: DitherOptions = {}) {
	return (canvas: HTMLCanvasElement) => {
		const host = canvas.closest<HTMLElement>('[data-dither-host]');
		const context = canvas.getContext('2d');
		if (!host || !context) return;

		const still = matchMedia('(prefers-reduced-motion: reduce)');
		const forced = matchMedia('(forced-colors: active)');
		const edge = options.edge ?? 40;

		// `per` is the number of canvas pixels in one logo unit, 0 without a mark.
		let cols = 0, rows = 0, cell = 5, per = 0, centreX = 0, centreY = 0, width = 0, height = 0, ground = 0;
		let image: ImageData, pixels: Uint32Array, heat: Float32Array;
		// The extrusion's reach, easing towards where the pointer wants it.
		const now = { ...REST };
		let pointer: { x: number; y: number } | null = null;
		let previous: { x: number; y: number } | null = null;
		let rings: { x: number; y: number; born: number }[] = [];
		let began = 0;
		let warmest = 0;
		let frame: number | undefined;
		let last = 0;
		let intro = !!options.intro && !played && !still.matches;

		const readGround = () => {
			const value = parseInt(getComputedStyle(host).getPropertyValue('--bg').trim().slice(1), 16);
			ground = (0xff000000 | ((value & 0xff) << 16) | (value & 0xff00) | (value >> 16)) >>> 0;
		};

		const size = () => {
			width = host.clientWidth;
			height = host.clientHeight;
			if (!width || !height) return;
			// The layout leaves a box for the mark; the drawing goes where that box is.
			const box = host.querySelector<HTMLElement>('[data-dither-mark]')?.getBoundingClientRect();
			const own = host.getBoundingClientRect();
			cell = width < 640 ? 4 : 5;
			per = 0;
			if (box?.width) {
				centreX = box.left - own.left + box.width / 2;
				centreY = box.top - own.top + box.height / 2;
				// The biggest logo unit that fits and is a whole number of canvas pixels.
				const room = Math.floor(Math.min(box.width / 56, box.height / 36));
				let best = 0;
				for (let dot = 5; dot >= 2; dot--) {
					const count = Math.floor(room / dot);
					if (count * dot > best) {
						best = count * dot;
						cell = dot;
						per = count;
					}
				}
			}
			cols = Math.ceil(width / cell);
			rows = Math.ceil(height / cell);
			canvas.width = cols;
			canvas.height = rows;
			canvas.style.width = `${cols * cell}px`;
			canvas.style.height = `${rows * cell}px`;
			image = context.createImageData(cols, rows);
			pixels = new Uint32Array(image.data.buffer);
			heat = new Float32Array(cols * rows);
			warmest = 0;
			readGround();
		};

		// The mark: every block's extrusion first, then every solid face, so no side ever covers a neighbour.
		const drawMark = (appear: number) => {
			if (!per) return;
			const originCol = Math.round(centreX / cell);
			const originRow = Math.round(centreY / cell);
			// Sideways it stays well inside the two-unit gap.
			const reach = Math.floor(0.6 * per);
			const dx = Math.max(-reach, Math.min(reach, Math.round(now.x * per)));
			const dy = Math.max(1, Math.round(now.y * per));
			const steps = Math.max(Math.abs(dx), dy);
			const put = (col: number, row: number, colour: number) => {
				if (col < 0 || row < 0 || col >= cols || row >= rows) return;
				if (appear < 1 && limit(col + 3, row + 5) > appear) return;
				pixels[row * cols + col] = colour;
			};
			const rects = BLOCKS.map((block) => {
				const left = originCol + block.x * per;
				const top = originRow + block.y * per;
				return { left, top, right: left + block.w * per, bottom: top + HEIGHT * per, paint: PAINT[block.kind] };
			});
			for (const { left, top, right, bottom, paint } of rects) {
				const covers = (col: number, row: number) => col >= left && col < right && row >= top && row < bottom;
				for (let row = top; row < bottom + dy; row++) {
					for (let col = left + Math.min(0, dx); col < right + Math.max(0, dx); col++) {
						if (covers(col, row)) continue;
						let behind = false;
						for (let i = 1; i <= steps && !behind; i++) behind = covers(col - Math.round((dx * i) / steps), row - Math.round((dy * i) / steps));
						if (!behind) continue;
						const across = dx > 0 ? col - right + 1 : dx < 0 ? left - col : 0;
						const down = row - bottom + 1;
						const [dark, light, share] = across > 0 && (down <= 0 || across / Math.abs(dx) > down / dy) ? paint.beside : paint.below;
						put(col, row, limit(col, row) < share ? dark : light);
					}
				}
			}
			for (const { left, top, right, bottom, paint } of rects) {
				for (let row = top; row < bottom; row++) for (let col = left; col < right; col++) put(col, row, paint.front);
			}
		};

		// The two gaps between a small block and its bar stay clean, whatever the pointer stirs up around them.
		const clearGaps = () => {
			if (!per) return;
			const originCol = Math.round(centreX / cell);
			const originRow = Math.round(centreY / cell);
			for (const [x, y] of [[-14, -16], [12, 3]]) {
				for (let row = originRow + y * per; row < originRow + (y + HEIGHT) * per; row++) {
					for (let col = originCol + x * per; col < originCol + (x + 2) * per; col++) {
						if (col >= 0 && row >= 0 && col < cols && row < rows) pixels[row * cols + col] = 0;
					}
				}
			}
		};

		// Under the mark: what the pointer stirred up, and the rings from clicks.
		const drawField = (time: number) => {
			warmest = 0;
			for (let i = 0, row = 0; row < rows; row++) {
				for (let col = 0; col < cols; col++, i++) {
					const warm = heat[i];
					// The faintest trace is dropped, so the last frame is the clean mark.
					if (warm <= 0.04) continue;
					heat[i] = warm * 0.9;
					if (warm > warmest) warmest = warm;
					if (warm * 0.72 > limit(col, row)) pixels[i] = DEEP;
				}
			}
			rings = rings.filter((ring) => time - ring.born < 1.1);
			for (const ring of rings) {
				const age = Math.max(0, (time - ring.born) / 1.1);
				const radius = (1 - (1 - age) ** 2) * Math.max(width, height) * 0.55;
				const thick = 40 * (1 - age) + 8;
				const strength = 0.85 * (1 - age);
				const top = Math.max(0, Math.floor((ring.y - radius - thick) / cell));
				const bottom = Math.min(rows - 1, Math.ceil((ring.y + radius + thick) / cell));
				for (let row = top; row <= bottom; row++) {
					for (let col = 0; col < cols; col++) {
						const near = 1 - Math.abs(Math.hypot((col + 0.5) * cell - ring.x, (row + 0.5) * cell - ring.y) - radius) / thick;
						if (near > 0 && near * strength > limit(col, row)) pixels[row * cols + col] = DEEP;
					}
				}
			}
		};

		// The page's own colour rises into the orange as a dithered wave.
		const drawEdge = () => {
			const start = height - edge;
			for (let row = Math.max(0, Math.floor((start - 16) / cell)); row < rows; row++) {
				const y = (row + 0.5) * cell;
				for (let col = 0; col < cols; col++) {
					const x = (col + 0.5) * cell;
					const wave = edge * 0.13 * Math.sin(x / 120 + 0.6) + edge * 0.07 * Math.sin(x / 47);
					const depth = y > height - 8 ? 1 : Math.max(0, (y - start + wave) / Math.max(1, edge - 6));
					if (depth ** 1.5 > limit(col, row)) pixels[row * cols + col] = ground;
				}
			}
		};

		const draw = (time: number, appear = 1) => {
			if (!cols) return;
			pixels.fill(0);
			if (!forced.matches) {
				drawField(time);
				clearGaps();
				drawMark(appear);
				drawEdge();
			}
			context.putImageData(image, 0, 0);
		};

		/** Where the extrusion wants to reach: towards the side the pointer is on. */
		const goal = () => {
			if (!pointer || !per) return { ...REST };
			const span = per * cell * 30;
			return {
				x: 0.6 * Math.max(-1, Math.min(1, (pointer.x - centreX) / span)),
				y: REST.y + 0.8 * Math.max(-1, Math.min(1, (pointer.y - centreY) / span))
			};
		};

		const tick = (stamp: number) => {
			frame = undefined;
			// About 30 frames a second is plenty for pixels this size.
			if (stamp - last < 32) return wake();
			last = stamp;
			const time = stamp / 1000;
			const to = goal();
			now.x += (to.x - now.x) * 0.16;
			now.y += (to.y - now.y) * 0.16;
			let appear = 1;
			if (intro) {
				if (!began) {
					began = time;
					rings.push({ x: centreX, y: centreY, born: time + 0.08 });
				}
				appear = Math.min(1, (time - began) / 0.6);
				if (appear === 1) intro = false;
				played = true;
			}
			draw(time, appear);
			const moving = Math.hypot(to.x - now.x, to.y - now.y) > 0.08;
			if (moving || intro || rings.length || warmest > 0) wake();
			else Object.assign(now, to);
		};

		function wake() {
			if (frame === undefined && !still.matches && !document.hidden) frame = requestAnimationFrame(tick);
		}

		const rest = () => {
			if (frame !== undefined) cancelAnimationFrame(frame);
			frame = undefined;
			Object.assign(now, goal());
			heat?.fill(0);
			rings = [];
			draw(0);
		};

		const stir = (x: number, y: number) => {
			const radius = 8;
			const from = previous ?? { x, y };
			const steps = Math.max(1, Math.ceil(Math.hypot(x - from.x, y - from.y) / (cell * 3)));
			for (let s = 1; s <= steps; s++) {
				const cx = (from.x + ((x - from.x) * s) / steps) / cell;
				const cy = (from.y + ((y - from.y) * s) / steps) / cell;
				for (let row = Math.max(0, Math.floor(cy - radius)); row <= Math.min(rows - 1, cy + radius); row++) {
					for (let col = Math.max(0, Math.floor(cx - radius)); col <= Math.min(cols - 1, cx + radius); col++) {
						const value = 1 - Math.hypot(col - cx, row - cy) / radius;
						const i = row * cols + col;
						if (value > heat[i]) heat[i] = value;
					}
				}
			}
			previous = { x, y };
		};

		const locate = (event: PointerEvent) => {
			const own = host.getBoundingClientRect();
			return { x: event.clientX - own.left, y: event.clientY - own.top };
		};
		const move = (event: PointerEvent) => {
			if (still.matches || !cols || event.pointerType === 'touch') return;
			pointer = locate(event);
			stir(pointer.x, pointer.y);
			wake();
		};
		const down = (event: PointerEvent) => {
			// Buttons, links and words keep their own click.
			if (still.matches || !cols || (event.target as Element).closest('a, button, input, label, [popover]')) return;
			rings.push({ ...locate(event), born: performance.now() / 1000 });
			wake();
		};
		const leave = () => {
			pointer = null;
			previous = null;
			wake();
		};

		const redraw = () => {
			readGround();
			if (still.matches) rest();
			else {
				draw(last / 1000, intro ? 0 : 1);
				wake();
			}
		};
		const sizes = new ResizeObserver(() => {
			size();
			redraw();
		});
		sizes.observe(host);
		const box = host.querySelector('[data-dither-mark]');
		if (box) sizes.observe(box);
		// The theme is an attribute on <html>.
		const themes = new MutationObserver(redraw);
		themes.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
		still.addEventListener('change', rest);
		forced.addEventListener('change', redraw);
		document.addEventListener('visibilitychange', wake);
		host.addEventListener('pointermove', move);
		host.addEventListener('pointerdown', down);
		host.addEventListener('pointerleave', leave);
		host.addEventListener('pointercancel', leave);

		size();
		if (intro) draw(0, 0);
		else draw(0);
		wake();

		return () => {
			if (frame !== undefined) cancelAnimationFrame(frame);
			sizes.disconnect();
			themes.disconnect();
			still.removeEventListener('change', rest);
			forced.removeEventListener('change', redraw);
			document.removeEventListener('visibilitychange', wake);
			host.removeEventListener('pointermove', move);
			host.removeEventListener('pointerdown', down);
			host.removeEventListener('pointerleave', leave);
			host.removeEventListener('pointercancel', leave);
		};
	};
}
