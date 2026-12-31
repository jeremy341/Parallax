/** Base of everything this package throws on purpose. No message or field holds a token, key, secret or request URL. */
export class ParallaxError extends Error {
  override name = "ParallaxError";
}

export interface ApiErrorInit {
  status: number;
  route: string;
  error?: string | undefined;
  code?: string | undefined;
  retryAfter?: number | undefined;
  availableSecs?: number | undefined;
}

/**
 * Parallax answered with a status that is not a success.
 *
 * `error` is the server's own `error` string. On the OAuth endpoints it is a word such as `invalid_grant`.
 * `code` is set by the program API (crates/server/src/submissions/api.rs).
 */
export class ParallaxApiError extends ParallaxError {
  override name = "ParallaxApiError";
  readonly status: number;
  /** Method and route template, such as `GET /api/v1/users/{who}/stats`. */
  readonly route: string;
  readonly error: string | undefined;
  readonly code: string | undefined;
  /** Seconds, from `Retry-After`. Not readable by a browser calling from another origin. */
  readonly retryAfter: number | undefined;
  /** With `code: "no_time"`: the counted seconds that are free to claim. */
  readonly availableSecs: number | undefined;

  constructor(init: ApiErrorInit) {
    super(`${init.route} answered ${init.status}${init.error ? `: ${init.error}` : ""}`);
    this.status = init.status;
    this.route = init.route;
    this.error = init.error;
    this.code = init.code;
    this.retryAfter = init.retryAfter;
    this.availableSecs = init.availableSecs;
  }
}

/** `429`. The SDK never retries by itself: wait `retryAfter` seconds, when it is there. */
export class ParallaxRateLimitError extends ParallaxApiError {
  override name = "ParallaxRateLimitError";
}

/** No answer in time. A write may or may not have happened. */
export class ParallaxTimeoutError extends ParallaxError {
  override name = "ParallaxTimeoutError";
}

/** The request could not be made, the answer could not be read, or it was a redirect (never followed). */
export class ParallaxNetworkError extends ParallaxError {
  override name = "ParallaxNetworkError";
}

export type AuthorizationFailure = "access_denied" | "state_mismatch" | "missing_code" | "refused";

/** The person came back from the consent page without a usable code. */
export class ParallaxAuthorizationError extends ParallaxError {
  override name = "ParallaxAuthorizationError";
  constructor(readonly reason: AuthorizationFailure) {
    super(`authorization failed: ${reason}`);
  }
}

export type WebhookFailure = "missing_header" | "bad_signature" | "stale" | "bad_body";

/** Do not act on the request. Answer it with `401`. */
export class ParallaxWebhookError extends ParallaxError {
  override name = "ParallaxWebhookError";
  constructor(readonly reason: WebhookFailure) {
    super(`webhook refused: ${reason}`);
  }
}
