// A local stand-in for Parallax. It records each request and answers what the test gives it.
import { createServer } from "node:http";

export async function fake(answer) {
  const seen = [];
  const server = createServer((req, res) => {
    const chunks = [];
    req.on("data", (c) => chunks.push(c));
    req.on("end", () => {
      const url = new URL(req.url, "http://fake");
      const request = {
        method: req.method, url: req.url, path: url.pathname, query: Object.fromEntries(url.searchParams),
        headers: req.headers, body: Buffer.concat(chunks).toString(),
      };
      seen.push(request);
      const out = answer(request, seen.length);
      if (out === "hang") return;
      const { status = 200, json, text, headers = {} } = out;
      res.writeHead(status, { "content-type": "application/json", ...headers });
      res.end(text ?? JSON.stringify(json));
    });
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  return {
    baseUrl: `http://127.0.0.1:${server.address().port}`,
    seen,
    close: () => new Promise((done) => { server.closeAllConnections(); server.close(done); }),
  };
}

/** A fake that stays up for one test. */
export async function serving(t, answer) {
  const server = await fake(answer);
  t.after(server.close);
  return server;
}
