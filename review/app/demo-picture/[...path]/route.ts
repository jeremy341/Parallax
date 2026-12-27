// Demo mode only: a drawn stand-in for a picture check. With a server the desk never asks here.
export async function GET(_request: Request, { params }: { params: Promise<{ path: string[] }> }) {
  const seed = (await params).path.join("-");
  if (process.env.REVIEW_DEMO !== "1") return new Response("Not found.", { status: 404 });
  const n = [...seed].reduce((sum, c) => (sum * 31 + c.charCodeAt(0)) % 9973, 7);
  const lines = Array.from({ length: 11 }, (_, i) => {
    const x = 92 + ((n >> (i % 5)) % 4) * 14;
    return `<rect x="${x}" y="${34 + i * 13}" width="${40 + ((n * (i + 3)) % 150)}" height="6" rx="3" fill="${["#7aa2c4", "#c9a46a", "#8fbf8f", "#b9b6b0"][(n + i) % 4]}"/>`;
  }).join("");
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 200"><rect width="320" height="200" fill="#1d1f23"/><rect width="320" height="20" fill="#2b2e34"/><rect y="20" width="72" height="180" fill="#24272c"/>${lines}<text x="312" y="14" fill="#9b9993" font-family="monospace" font-size="10" text-anchor="end">demo picture</text></svg>`;
  return new Response(svg, { headers: { "content-type": "image/svg+xml", "cache-control": "private, max-age=600" } });
}
