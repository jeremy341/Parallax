// The program API: crates/server/src/submissions/data.rs, routed in submissions/mod.rs (api_routes). Server side only:
// the key is a secret, and these routes send no CORS headers.
import { Claims, People, readKey, type Send } from "./data.js";
import { checkCredential, Transport, type ClientOptions, type RequestOptions } from "./http.js";
import { ProgramReads } from "./read.js";
import type { ProgramKey } from "./types.js";

/**
 * A program key (`kp_`): participants' time and evidence, claims, the leaderboard. `people` and `claims` need a verified
 * program, else they throw `403` with the code `not_verified`.
 */
export class ProgramClient extends ProgramReads {
  readonly people: People;
  readonly claims: Claims;
  readonly #send: Send;

  constructor(options: ClientOptions & { key: string }) {
    const key = checkCredential(options.key, "kp_", "key");
    const transport = new Transport(options);
    super(transport, key);
    this.#send = (call, request) => transport.send({ ...call, authorization: `Bearer ${key}`, secrets: [key] }, request);
    this.people = new People(this.#send);
    this.claims = new Claims(this.#send);
  }

  /** What the key is, what it can read and how often. */
  key(options?: RequestOptions): Promise<ProgramKey> {
    return readKey(this.#send, options);
  }
}
