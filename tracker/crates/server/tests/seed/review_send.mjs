// Sends the demo participants' projects in, as the two programs' servers would. Run after review_demo.mjs:
// node review_send.mjs <server URL> <Summer Games key> [<Open Tools key>]
const [server, games, tools] = process.argv.slice(2);
if (!games) throw new Error("give the server's URL and a program key");

const day = (ago) => new Date(Date.now() - ago * 86_400_000).toISOString().slice(0, 10);
const work = [[games, "ada", "ada/orbit"], [games, "bo", "bo/tide"], [games, "cy", "cy/maze"], [games, "dee", "dee/maze"]];
// The same time to a second program: only site staff are told, on the person's review page.
if (tools) work.push([tools, "ada", "ada/orbit"]);

for (const [key, participant, project] of work) {
  const res = await fetch(new URL("/api/v1/program/submissions", server), {
    method: "POST",
    headers: { authorization: `Bearer ${key}`, "content-type": "application/json" },
    body: JSON.stringify({
      external_id: `demo-${participant}`, participant, title: project.split("/")[1], description: "A made-up project.",
      repo_url: `https://github.com/${project}`, demo_url: "https://example.test/demo", projects: [project],
      from: day(13), to: day(1),
    }),
  });
  const out = await res.json();
  console.log(participant, res.status, out.error ?? `id ${out.id}, ${out.claimed_secs} seconds`);
}
