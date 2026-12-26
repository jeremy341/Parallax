// The website's orange field for the app: the logo in big pixels with an ordered (Bayer) dither, a pixel edge that lets
// the page's own colour into the orange, a stir under the pointer and a ring on a click. The same drawing as
// site/src/components/landing/dither.ts, on a small 2D canvas with no library.
//
// One difference matters here: the app sits open all day beside a tracker, so nothing loops. A frame is only drawn
// while something is still moving (the first appearance, the pointer, a ring, the trail dying away), then it stops.
// Under reduced motion there is one still frame and no pointer effect.
//
// Put it on a canvas inside an element marked `data-dither-host`. An empty box marked `data-dither-mark` in the same
// host says where the logo goes (60 by 40 logo units). The edge takes the page colour from `--bg`.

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

// Dark to light. A face's brightness picks a place on its ramp; the dither mixes the two nearest colours.
const RAMPS = { paper: [DEEP, ORANGE, PAPER], ink: [INK, DEEP, ORANGE], faded: [INK, DEEP, ORANGE] };
// Brightness of each side before the light: front, top, bottom, left, right.
const TONES = { paper: [0.99, 0.74, 0.05, 0.14, 0.04], ink: [0.0, 0.62, 0.2, 0.46, 0.34], faded: [0.26, 0.74, 0.14, 0.42, 0.3] };

// The logo's blocks around its centre, in logo units. `z` is how near each row stands.
const BLOCKS = [
	{ x: -26, y: -16, w: 12, h: 13, z: 3, kind: 'ink' },
	{ x: -12, y: -16, w: 24, h: 13, z: 3, kind: 'paper' },
	{ x: -12, y: 3, w: 24, h: 13, z: -11, kind: 'paper' },
	{ x: 14, y: 3, w: 12, h: 13, z: -11, kind: 'faded' }
] as const;
const DEPTH = 9;
const CAMERA = 150;
// Corners are numbered by bits: x (1), y (2), z (4). Each side lists its corners and its outward normal.
const SIDES = [
	{ corners: [4, 5, 7, 6], normal: [0, 0, 1] },
	{ corners: [0, 1, 5, 4], normal: [0, -1, 0] },
	{ corners: [2, 3, 7, 6], normal: [0, 1, 0] },
	{ corners: [0, 2, 6, 4], normal: [-1, 0, 0] },
	{ corners: [1, 3, 7, 5], normal: [1, 0, 0] }
];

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

/** The viewpoint at rest. */
const REST = { yaw: -0.5, pitch: 0.34 };
/** Set once the intro has played, so coming back to a page does not replay it. */
let played = false;

type Point = [number, number];

export function dither(options: DitherOptions = {}) {
	return (canvas: HTMLCanvasElement) => {
		const host = canvas.closest<HTMLElement>('[data-dither-host]');
		const context = canvas.getContext('2d');
		if (!host || !context) return;

		const still = matchMedia('(prefers-reduced-motion: reduce)');
		const forced = matchMedia('(forced-colors: active)');
		const edge = options.edge ?? 40;

		let cols = 0, rows = 0, cell = 5, unit = 0, centreX = 0, centreY = 0, width = 0, height = 0, ground = 0;
		let image: ImageData, pixels: Uint32Array, heat: Float32Array;
		// Current values ease towards their targets. yaw and pitch are the viewpoint.
		const now = { ...REST, x: 0, y: 0 };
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
			cell = width < 640 ? 4 : 5;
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
			// The layout leaves a box for the mark; the drawing goes where that box is.
			const box = host.querySelector<HTMLElement>('[data-dither-mark]')?.getBoundingClientRect();
			const own = host.getBoundingClientRect();
			unit = box?.width ? box.width / 60 : 0;
			if (box) {
				centreX = box.left - own.left + box.width / 2;
				centreY = box.top - own.top + box.height / 2;
			}
			now.x = centreX - unit * 10;
			now.y = centreY - unit * 12;
			readGround();
		};

		const fill = (quad: Point[], paint: (col: number, row: number, x: number, y: number) => void) => {
			const xs = quad.map((p) => p[0]);
			const ys = quad.map((p) => p[1]);
			const right = Math.min(cols - 1, Math.ceil(Math.max(...xs) / cell));
			const bottom = Math.min(rows - 1, Math.ceil(Math.max(...ys) / cell));
			for (let row = Math.max(0, Math.floor(Math.min(...ys) / cell)); row <= bottom; row++) {
				const y = (row + 0.5) * cell;
				for (let col = Math.max(0, Math.floor(Math.min(...xs) / cell)); col <= right; col++) {
					const x = (col + 0.5) * cell;
					let turn = 0;
					let inside = true;
					for (let e = 0; e < 4 && inside; e++) {
						const [ax, ay] = quad[e];
						const [bx, by] = quad[(e + 1) & 3];
						const cross = (bx - ax) * (y - ay) - (by - ay) * (x - ax);
						if (cross !== 0) {
							if (turn && cross > 0 !== turn > 0) inside = false;
							turn = cross;
						}
					}
					if (inside) paint(col, row, x, y);
				}
			}
		};

		// The mark: each block's eight corners turned to the viewpoint, then its visible sides, far to near.
		const drawMark = (appear: number) => {
			if (!unit) return;
			const cy = Math.cos(now.yaw), sy = Math.sin(now.yaw);
			const cp = Math.cos(now.pitch), sp = Math.sin(now.pitch);
			const turn = (x: number, y: number, z: number) => {
				const z1 = -x * sy + z * cy;
				return [x * cy + z * sy, y * cp - z1 * sp, y * sp + z1 * cp];
			};
			const solids = BLOCKS.map((block) => {
				const turned = Array.from({ length: 8 }, (_, i) =>
					turn(block.x + (i & 1) * block.w, block.y + ((i >> 1) & 1) * block.h, block.z + (i >> 2) * DEPTH)
				);
				const screen: Point[] = turned.map(([px, py, pz]) => {
					const scale = (CAMERA / (CAMERA - pz)) * unit;
					return [centreX + px * scale, centreY + py * scale];
				});
				return { kind: block.kind, turned, screen };
			});

			// Light comes from where the pointer is.
			const lightX = (now.x - centreX) / Math.max(1, width);
			const lightY = (now.y - centreY) / Math.max(1, height);
			const length = Math.hypot(lightX * 2, lightY * 2, 0.8);
			const light = [(lightX * 2) / length, (lightY * 2) / length, 0.8 / length];
			const faces: { quad: Point[]; depth: number; level: number; kind: (typeof BLOCKS)[number]['kind']; front: boolean }[] = [];
			for (const { kind, turned, screen } of solids) {
				SIDES.forEach(({ corners, normal }, i) => {
					const facing = turn(normal[0], normal[1], normal[2]);
					const middle = [0, 1, 2].map((axis) => corners.reduce((sum, c) => sum + turned[c][axis], 0) / 4);
					if (-facing[0] * middle[0] - facing[1] * middle[1] + facing[2] * (CAMERA - middle[2]) <= 0) return;
					const lit = facing[0] * light[0] + facing[1] * light[1] + facing[2] * light[2];
					faces.push({ quad: corners.map((c) => screen[c]), depth: middle[2], level: TONES[kind][i] + (i ? 0.2 * (lit - 0.25) : 0), kind, front: i === 0 });
				});
			}
			faces.sort((a, b) => a.depth - b.depth);

			const reach = unit * 30;
			for (const { quad, level, kind, front } of faces) {
				const ramp = RAMPS[kind];
				fill(quad, (col, row, x, y) => {
					if (appear < 1 && limit(col + 3, row + 5) > appear) return;
					const glow = Math.max(0, 1 - Math.hypot(x - now.x, y - now.y) / reach);
					let value = level + glow * (front ? 0.2 : 0.12);
					// Front faces fade a little away from the light, so the dither shows without turning to noise.
					if (front && kind === 'paper') value -= (1 - glow) * 0.08;
					if (kind === 'ink' && front) value = glow * 0.2;
					const step = Math.max(0, Math.min(0.999, value)) * (ramp.length - 1);
					const low = Math.floor(step);
					pixels[row * cols + col] = step - low > limit(col, row) ? ramp[low + 1] : ramp[low];
				});
			}
		};

		// Under the mark: what the pointer stirred up, and the rings from clicks.
		const drawField = (time: number) => {
			warmest = 0;
			for (let i = 0, row = 0; row < rows; row++) {
				for (let col = 0; col < cols; col++, i++) {
					const warm = heat[i];
					if (warm <= 0.02) continue;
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
				drawMark(appear);
				drawEdge();
			}
			context.putImageData(image, 0, 0);
		};

		/** Where the viewpoint and the light want to be. */
		const goal = () =>
			pointer
				? {
						yaw: -0.22 + Math.max(-0.6, Math.min(0.6, ((pointer.x - centreX) / Math.max(1, width)) * 1.5)),
						pitch: 0.2 + Math.max(-0.4, Math.min(0.4, ((centreY - pointer.y) / Math.max(1, height)) * 1.1)),
						x: pointer.x,
						y: pointer.y
					}
				: { ...REST, x: centreX - unit * 10, y: centreY - unit * 12 };

		const tick = (stamp: number) => {
			frame = undefined;
			// About 30 frames a second is plenty for pixels this size.
			if (stamp - last < 32) return wake();
			last = stamp;
			const time = stamp / 1000;
			const to = goal();
			now.yaw += (to.yaw - now.yaw) * 0.16;
			now.pitch += (to.pitch - now.pitch) * 0.16;
			now.x += (to.x - now.x) * 0.22;
			now.y += (to.y - now.y) * 0.22;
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
			const moving =
				Math.abs(to.yaw - now.yaw) > 0.004 || Math.abs(to.pitch - now.pitch) > 0.004 || Math.hypot(to.x - now.x, to.y - now.y) > 2;
			if (moving || intro || rings.length || warmest > 0.03) wake();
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
