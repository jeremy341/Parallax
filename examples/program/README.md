# Example program

`server.mjs` is a pretend program, "Summer Games", that plugs into Parallax. It is one Node file without dependencies
(Node 20 or newer; the test below needs 22) and keeps everything in memory. It shows:

- connecting a participant with OAuth: `state` tied to a session cookie, the client secret, and PKCE;
- reading their projects and hours with their token;
- sending a submission with the program key, sending it again, and passing on an appeal;
- receiving webhooks: signature over the raw body, age, repeats and order.

A real program would keep sessions and submissions in a database, and serve over `https` with a `Secure` cookie.

## Run it

Start a local Parallax with test sign-ins, as in [Try it locally](../../tracker/docs/review.md#try-it-locally), with
`PARALLAX_LOCAL_WEBHOOKS=1` set as well so it can send webhooks to this computer. The example listens on 8788. Parallax
listens on 8787.

In [Parallax Review](http://127.0.0.1:8787/programs/), as a lead of a program (make one, or use `rev` and Summer Games
from the demo data), under **Developers**:

1. Add the return address `http://127.0.0.1:8788/callback`.
2. Make a client secret and a program key.
3. Add the webhook `http://127.0.0.1:8788/parallax`.

```sh
PARALLAX_URL=http://127.0.0.1:8787 CLIENT_ID=games CLIENT_SECRET=pls_... \
PROGRAM_KEY=kp_... WEBHOOK_SECRET=whsec_... PORT=8788 node examples/program/server.mjs
```

Open <http://127.0.0.1:8788> and press **Connect Parallax**.

## End to end test

`e2e.mjs` creates its own database, migrates and seeds it, starts `parallax-server` and the example, and then works
through connecting, hours, submitting, review with a second look, webhooks, an appeal, "changes", and removing the
program, all over HTTP. It takes about half a minute and removes what it made. It needs Node, a Postgres server, `psql`
and a built `parallax-server`. Ports 8793 and 8794 must be free (`PARALLAX_PORT` and `PROGRAM_PORT` change them).

```sh
node examples/program/e2e.mjs --db postgres://postgres:test@127.0.0.1:55450/postgres \
  --server tracker/target/debug/parallax-server
```

Without `psql` on your computer, use the one in the database's container:
`--psql "docker exec -i parallax-try psql -U postgres"`.
