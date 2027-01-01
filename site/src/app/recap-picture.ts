// "Save picture": the recap drawn on a canvas in the browser. Nothing is sent anywhere. Always in the light colours,
// so the file looks the same whatever theme it was made in.
import mark from "../../../brand/parallax-mark.svg?raw";
import { duration } from "./format";
import { columnLabels, pictureColumns, periodTitle, pictureFacts, type Recap } from "./recap";

const WIDTH = 1080;
const HEIGHT = 1350;
const PAD = 72;
const COLOUR = { canvas: "#f5f4f2", card: "#ffffff", ink: "#1b1a18", dim: "#66635e", accent: "#d9702f", track: "#f0eeeb" };

function loadMark(): Promise<HTMLImageElement> {
  const image = new Image();
  // Some browsers draw nothing for an SVG that has no size of its own.
  image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(mark.replace("<svg ", '<svg width="256" height="256" '))}`;
  return image.decode().then(() => image);
}

export async function drawPicture(recap: Recap, username: string, projects: Recap["projects"]): Promise<Blob> {
  const font = (weight: number, size: number) => `${weight} ${size}px "Geist Variable", system-ui, sans-serif`;
  const [logo] = await Promise.all([loadMark(), document.fonts.load(font(600, 40)), document.fonts.load(font(400, 28))]);
  const canvas = document.createElement("canvas");
  canvas.width = WIDTH;
  canvas.height = HEIGHT;
  const c = canvas.getContext("2d");
  if (!c) throw new Error("This browser can't draw the picture.");

  const write = (text: string, x: number, y: number, size: number, weight = 400, colour = COLOUR.ink, max = WIDTH - PAD * 2) => {
    c.font = font(weight, size);
    c.fillStyle = colour;
    let shown = text;
    while (shown.length > 1 && c.measureText(shown).width > max) shown = `${shown.slice(0, -2)}…`;
    c.fillText(shown, x, y);
  };
  const box = (x: number, y: number, w: number, h: number, radius: number, colour: string) => {
    c.fillStyle = colour;
    c.beginPath();
    c.roundRect(x, y, w, h, Math.min(radius, h / 2, w / 2));
    c.fill();
  };

  box(0, 0, WIDTH, HEIGHT, 0, COLOUR.canvas);
  c.drawImage(logo, PAD - 8, 56, 80, 80);
  write("Parallax", PAD + 88, 110, 36, 650);
  c.textAlign = "right";
  write(`@${username}`, WIDTH - PAD, 108, 28, 400, COLOUR.dim, 520);
  c.textAlign = "left";

  write(`${periodTitle(recap)}${recap.running ? ", so far" : ""}`, PAD, 224, 32, 400, COLOUR.dim);
  write(duration(recap.counted_s), PAD, 336, 112, 650);
  write("counted time", PAD, 384, 28, 400, COLOUR.dim);

  pictureFacts(recap).forEach(([label, value], i) => {
    const x = PAD + (i % 2) * 468;
    const y = 456 + Math.floor(i / 2) * 112;
    write(label, x, y, 24, 400, COLOUR.dim, 440);
    write(value, x, y + 44, 36, 600, COLOUR.ink, 440);
  });

  const languages = recap.languages.map((l): [string, number] => [l.name, l.seconds]).slice(0, 5);
  const named = projects.map((p): [string, number] => [p.project, p.counted_s]).slice(0, 5);
  const most_rows = Math.max(languages.length, named.length);
  // The lists end above the footer and the chart takes what is left, so no picture has a hole in it.
  const listTop = HEIGHT - 120 - (most_rows ? 48 + (most_rows - 1) * 46 : 0);
  const columns = pictureColumns(recap);
  const labels = columnLabels(columns, recap.month_seconds !== null);
  const most = Math.max(...columns.map((b) => b.counted_s), 1);
  const chart = { top: 690, height: (most_rows ? listTop - 56 : HEIGHT - 112) - 690 - 56 };
  box(PAD, chart.top - 24, WIDTH - PAD * 2, chart.height + 80, 20, COLOUR.card);
  const step = (WIDTH - PAD * 2 - 48) / columns.length;
  columns.forEach((b, i) => {
    const h = b.counted_s > 0 ? Math.max(4, (b.counted_s / most) * chart.height) : 0;
    const x = PAD + 24 + i * step + step * 0.15;
    box(x, chart.top, step * 0.7, chart.height, 6, COLOUR.track);
    if (h) box(x, chart.top + chart.height - h, step * 0.7, h, 6, COLOUR.accent);
    if (labels[i]) {
      c.textAlign = "center";
      write(labels[i], x + step * 0.35, chart.top + chart.height + 34, 20, 400, COLOUR.dim, 80);
      c.textAlign = "left";
    }
  });

  const list = (title: string, rows: [string, number][], x: number, width: number) => {
    if (!rows.length) return;
    write(title, x, listTop, 24, 400, COLOUR.dim, width);
    rows.forEach(([name, seconds], i) => {
      const y = listTop + 48 + i * 46;
      write(name, x, y, 28, 500, COLOUR.ink, width - 150);
      c.textAlign = "right";
      write(duration(seconds), x + width, y, 26, 400, COLOUR.dim, 140);
      c.textAlign = "left";
    });
  };
  const both = languages.length > 0 && named.length > 0;
  list("Languages", languages, PAD, both ? 440 : 600);
  list("Projects", named, both ? PAD + 496 : PAD, both ? 440 : 600);

  write("Counted time. Agent runtime is not added.", PAD, HEIGHT - 48, 22, 400, COLOUR.dim);

  return new Promise((resolve, reject) => canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error("Couldn't make the picture."))), "image/png"));
}
