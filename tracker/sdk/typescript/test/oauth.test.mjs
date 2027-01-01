// Flow and words from tests/connections.rs and api/connect.rs.
import assert from "node:assert/strict";
import test from "node:test";
import { OAuthClient, ParallaxApiError, ParallaxAuthorizationError, pkceChallenge, readCallback } from "../dist/index.js";
import { serving } from "./fake.mjs";

const BACK = "https://games.example/callback";

test("the PKCE challenge matches the RFC 7636 example, as in crates/core/src/pkce.rs", async () => {
  assert.equal(await pkceChallenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
});

test("authorize builds the consent link with fresh state and S256", async () => {
  const oauth = new OAuthClient({ baseUrl: "https://parallax.example", clientId: "games" });
  const first = await oauth.authorize({ redirectUri: BACK, scopes: ["profile", "read"] });
  const url = new URL(first.url);
  assert.equal(url.pathname, "/oauth/authorize");
  assert.deepEqual(Object.fromEntries(url.searchParams), {
    response_type: "code", client_id: "games", redirect_uri: BACK, scope: "profile read", state: first.state,
    code_challenge: await pkceChallenge(first.codeVerifier), code_challenge_method: "S256",
  });
  assert.match(first.codeVerifier, /^[\w-]{43}$/);
  const second = await oauth.authorize({ redirectUri: BACK });
  assert.notEqual(second.state, first.state);
  assert.notEqual(second.codeVerifier, first.codeVerifier);
  assert.ok(!new URL(second.url).searchParams.has("scope"));
});

test("the callback gives a code only for the right state", () => {
  assert.equal(readCallback(`${BACK}?code=apc_x&state=s1`, "s1"), "apc_x");
  assert.equal(readCallback("/callback?code=apc_x&state=s1", "s1"), "apc_x");
  const reason = (query, state) => {
    try {
      readCallback(new URLSearchParams(query), state);
    } catch (e) {
      assert.ok(e instanceof ParallaxAuthorizationError);
      return e.reason;
    }
    assert.fail("accepted");
  };
  assert.equal(reason("code=apc_x&state=other", "s1"), "state_mismatch");
  assert.equal(reason("code=apc_x", "s1"), "state_mismatch");
  assert.equal(reason("code=apc_x&state=", ""), "state_mismatch");
  assert.equal(reason("error=access_denied&state=s1", "s1"), "access_denied");
  assert.equal(reason("state=s1", "s1"), "missing_code");
});

const token = { access_token: "app_x", token_type: "Bearer", expires_in: 504911232, scope: "read", created_at: 1798000000 };

test("a secret goes in HTTP Basic, not in the form", async (t) => {
  const server = await serving(t, (req) => ({ json: req.path === "/oauth/token" ? token : {} }));
  const oauth = new OAuthClient({ baseUrl: server.baseUrl, clientId: "games", clientSecret: "pls_s" });
  assert.deepEqual(await oauth.exchangeCode({ code: "apc_x", redirectUri: BACK, codeVerifier: "v" }), token);
  await oauth.revoke("app_x");
  const [exchange, revoke] = server.seen;
  assert.equal(exchange.headers.authorization, `Basic ${Buffer.from("games:pls_s").toString("base64")}`);
  assert.equal(exchange.headers["content-type"], "application/x-www-form-urlencoded");
  assert.deepEqual(Object.fromEntries(new URLSearchParams(exchange.body)),
    { grant_type: "authorization_code", code: "apc_x", redirect_uri: BACK, code_verifier: "v" });
  assert.deepEqual([revoke.path, revoke.body], ["/oauth/revoke", "token=app_x"]);
});

test("without a secret the client id goes in the form", async (t) => {
  const server = await serving(t, () => ({ json: token }));
  const oauth = new OAuthClient({ baseUrl: server.baseUrl, clientId: "games" });
  await oauth.exchangeCode({ code: "apc_x", redirectUri: BACK, codeVerifier: "v" });
  assert.equal(server.seen[0].headers.authorization, undefined);
  assert.equal(new URLSearchParams(server.seen[0].body).get("client_id"), "games");
});

// tests/connections.rs: another program's token is refused.
test("revoking another program's token is an error", async (t) => {
  const server = await serving(t, () => ({ status: 403, json: { error: "unauthorized_client" } }));
  const oauth = new OAuthClient({ baseUrl: server.baseUrl, clientId: "games" });
  await assert.rejects(oauth.revoke("app_secrettoken"),
    (e) => e instanceof ParallaxApiError && e.status === 403 && e.error === "unauthorized_client" && !e.message.includes("secrettoken"));
});

test("a refused code is not traded again", async (t) => {
  const server = await serving(t, () => ({ status: 400, json: { error: "invalid_grant" } }));
  const oauth = new OAuthClient({ baseUrl: server.baseUrl, clientId: "games" });
  await assert.rejects(oauth.exchangeCode({ code: "apc_secretcode", redirectUri: BACK, codeVerifier: "verifiervalue" }),
    (e) => e instanceof ParallaxApiError && e.error === "invalid_grant" && !e.message.includes("secretcode"));
  assert.equal(server.seen.length, 1);
});
