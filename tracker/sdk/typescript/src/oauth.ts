// Connecting an account: authorization code flow with PKCE.
// crates/server/src/web/connect.rs (the consent page) and api/connect.rs (token, revoke).
import { ParallaxAuthorizationError, ParallaxError } from "./errors.js";
import { checkCredential, Transport, type ClientOptions, type RequestOptions } from "./http.js";
import type { Scope, TokenResponse } from "./types.js";

const b64url = (bytes: Uint8Array) =>
  btoa(String.fromCharCode(...bytes)).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
const random = () => b64url(crypto.getRandomValues(new Uint8Array(32)));

// crates/core/src/pkce.rs: S256 of the verifier, base64url without padding.
export async function pkceChallenge(verifier: string): Promise<string> {
  return b64url(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(verifier))));
}

export interface Authorization {
  /**
   * Send the person here. They press Authorize or Cancel. If they are connected at this address and allowed all you ask,
   * they come straight back with a code.
   */
  url: string;
  /** Keep both in this person's own session until they come back. */
  state: string;
  codeVerifier: string;
}

/**
 * Reads the query the person came back with and returns the code.
 * `expectedState` is the one `authorize` gave for this same person.
 */
export function readCallback(callback: string | URL | URLSearchParams, expectedState: string): string {
  const query = callback instanceof URLSearchParams
    ? callback
    // A request's path and query is enough, hence the placeholder base.
    : new URL(callback, "https://callback.invalid").searchParams;
  if (!expectedState || query.get("state") !== expectedState) throw new ParallaxAuthorizationError("state_mismatch");
  const error = query.get("error");
  if (error !== null) throw new ParallaxAuthorizationError(error === "access_denied" ? "access_denied" : "refused");
  const code = query.get("code");
  if (!code) throw new ParallaxAuthorizationError("missing_code");
  return code;
}

export interface OAuthOptions extends ClientOptions {
  /** The program's short name. */
  clientId: string;
  /** `pls_...`, on a server only. Without it PKCE alone proves the app. */
  clientSecret?: string;
}

export class OAuthClient {
  readonly #transport: Transport;
  readonly #clientId: string;
  readonly #clientSecret: string | undefined;

  constructor(options: OAuthOptions) {
    this.#transport = new Transport(options);
    if (!options.clientId) throw new ParallaxError("clientId is required");
    this.#clientId = options.clientId;
    this.#clientSecret = options.clientSecret === undefined
      ? undefined
      : checkCredential(options.clientSecret, "pls_", "clientSecret");
  }

  // GET /oauth/authorize: web/connect.rs (page). For a person's browser, not something to fetch.
  async authorize(input: { redirectUri: string; scopes?: Scope[] }): Promise<Authorization> {
    const state = random();
    const codeVerifier = random();
    const url = new URL(`${this.#transport.baseUrl}/oauth/authorize`);
    url.search = new URLSearchParams({
      response_type: "code",
      client_id: this.#clientId,
      redirect_uri: input.redirectUri,
      // Without one the server gives `profile`.
      ...(input.scopes?.length && { scope: input.scopes.join(" ") }),
      state,
      code_challenge: await pkceChallenge(codeVerifier),
      code_challenge_method: "S256",
    }).toString();
    return { url: url.href, state, codeVerifier };
  }

  /** The secret in HTTP Basic when there is one, else the client id in the form. */
  #form(route: string, fields: Record<string, string>, secrets: string[], options: RequestOptions | undefined) {
    let authorization: string | undefined;
    const form = new URLSearchParams(fields);
    if (this.#clientSecret === undefined) {
      form.set("client_id", this.#clientId);
    } else {
      // RFC 6749 2.3.1, as api/connect.rs (client) reads it.
      authorization = `Basic ${btoa(`${encodeURIComponent(this.#clientId)}:${encodeURIComponent(this.#clientSecret)}`)}`;
      secrets = [...secrets, this.#clientSecret];
    }
    return this.#transport.send({
      method: "POST",
      route,
      path: route,
      authorization,
      body: { type: "application/x-www-form-urlencoded", text: form.toString() },
      secrets,
    }, options);
  }

  // POST /oauth/token: api/connect.rs (token). A code works once, within 60 seconds. Never repeat this call: a second
  // trade of one code can end the connection.
  async exchangeCode(
    input: { code: string; redirectUri: string; codeVerifier: string }, options?: RequestOptions,
  ): Promise<TokenResponse> {
    const { data } = await this.#form("/oauth/token", {
      grant_type: "authorization_code",
      code: input.code,
      redirect_uri: input.redirectUri,
      code_verifier: input.codeVerifier,
    }, [input.code, input.codeVerifier], options);
    return data as TokenResponse;
  }

  // POST /oauth/revoke: api/connect.rs (revoke). Ends every token of the connection. A token that means nothing is a
  // success. Another program's token, or a wrong client, throws `403 unauthorized_client`.
  async revoke(token: string, options?: RequestOptions): Promise<void> {
    await this.#form("/oauth/revoke", { token }, [token], options);
  }
}
