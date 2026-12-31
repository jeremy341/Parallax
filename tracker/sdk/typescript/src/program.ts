// The program API: crates/server/src/submissions/api.rs, routed in submissions/mod.rs (api_routes). Server side only:
// the key is a secret, and these routes send no CORS headers.
import { Claims, People, readKey, type Send } from "./data.js";
import { ParallaxError } from "./errors.js";
import { checkCredential, Transport, type Call, type ClientOptions, type RequestOptions } from "./http.js";
import { ProgramReads } from "./read.js";
import type { NewSubmission, ProgramKey, Submission, SubmissionStatus } from "./types.js";

const ROOT = "/api/v1/program/submissions";
/** The most one list answer holds (`LISTED` in submissions/api.rs). */
const PAGE = 500;

export interface ListQuery {
  status?: SubmissionStatus;
  /** Updated at or after this time, in milliseconds. */
  since_ms?: number;
  /** Ids above this one. */
  after_id?: number;
  external_id?: string;
}

const json = (value: unknown) => ({ type: "application/json", text: JSON.stringify(value) });

function idPath(id: number, rest = ""): string {
  if (!Number.isSafeInteger(id) || id < 1) throw new ParallaxError("a submission id is a positive whole number");
  return `${ROOT}/${id}${rest}`;
}

export class Submissions {
  readonly #transport: Transport;
  readonly #key: string;

  /** @internal */
  constructor(transport: Transport, key: string) {
    this.#transport = transport;
    this.#key = key;
  }

  #send(call: Omit<Call, "authorization" | "secrets">, options: RequestOptions | undefined) {
    return this.#transport.send({ ...call, authorization: `Bearer ${this.#key}`, secrets: [this.#key] }, options);
  }

  // POST /api/v1/program/submissions: submissions/api.rs (send_body). 201 when stored, 200 for a repeat.
  async send(input: NewSubmission, options?: RequestOptions): Promise<{ submission: Submission; repeat: boolean }> {
    const { status, data } = await this.#send({ method: "POST", route: ROOT, path: ROOT, body: json(input) }, options);
    return { submission: data as Submission, repeat: status === 200 };
  }

  // GET /api/v1/program/submissions: submissions/api.rs (list_body). At most 500, lowest id first.
  async list(query: ListQuery = {}, options?: RequestOptions): Promise<Submission[]> {
    const { data } = await this.#send({
      method: "GET",
      route: ROOT,
      path: ROOT,
      query: {
        status: query.status,
        since_ms: query.since_ms,
        after_id: query.after_id,
        external_id: query.external_id,
      },
    }, options);
    return (data as { submissions: Submission[] }).submissions;
  }

  /** Every match, page after page. `signal` and `timeoutMs` apply to each page. */
  async *all(query: Omit<ListQuery, "after_id"> = {}, options?: RequestOptions): AsyncGenerator<Submission, void, undefined> {
    let after: number | undefined;
    for (;;) {
      const page = await this.list(after === undefined ? query : { ...query, after_id: after }, options);
      yield* page;
      const last = page.at(-1);
      if (page.length < PAGE || !last) return;
      after = last.id;
    }
  }

  // GET /api/v1/program/submissions/{id}: submissions/api.rs (one_body)
  async get(id: number, options?: RequestOptions): Promise<Submission> {
    const { data } = await this.#send({ method: "GET", route: `${ROOT}/{id}`, path: idPath(id) }, options);
    return data as Submission;
  }

  // POST /api/v1/program/submissions/{id}/withdraw: submissions/api.rs (withdraw_body). The body is `{}`.
  async withdraw(id: number, options?: RequestOptions): Promise<Submission> {
    const { data } = await this.#send(
      { method: "POST", route: `${ROOT}/{id}/withdraw`, path: idPath(id, "/withdraw"), body: json({}) }, options);
    return data as Submission;
  }

  // POST /api/v1/program/submissions/{id}/appeal: submissions/api.rs (appeal_body)
  async appeal(id: number, text: string, options?: RequestOptions): Promise<Submission> {
    const { data } = await this.#send(
      { method: "POST", route: `${ROOT}/{id}/appeal`, path: idPath(id, "/appeal"), body: json({ text }) }, options);
    return data as Submission;
  }
}

/** A program key (`kp_`): participants' time and evidence, claims, the leaderboard and the program's submissions. */
export class ProgramClient extends ProgramReads {
  readonly submissions: Submissions;
  readonly people: People;
  readonly claims: Claims;
  readonly #send: Send;

  constructor(options: ClientOptions & { key: string }) {
    const key = checkCredential(options.key, "kp_", "key");
    const transport = new Transport(options);
    super(transport, key);
    this.submissions = new Submissions(transport, key);
    this.#send = (call, request) => transport.send({ ...call, authorization: `Bearer ${key}`, secrets: [key] }, request);
    this.people = new People(this.#send);
    this.claims = new Claims(this.#send);
  }

  /** What the key is, what it can read and how often. */
  key(options?: RequestOptions): Promise<ProgramKey> {
    return readKey(this.#send, options);
  }
}
