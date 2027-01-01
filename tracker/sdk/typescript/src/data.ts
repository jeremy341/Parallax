// What a program reads about a person who allowed it: crates/server/src/submissions/data.rs. Proposed, to be agreed.
import { ParallaxError } from "./errors.js";
import type { Call, RequestOptions } from "./http.js";
import type {
  Claim, NewClaim, PeopleLookup, Person, PersonChecks, PersonPictures, PersonTime, PersonTimeline,
  PersonWindows, PictureBytes, ProgramKey,
} from "./types.js";

const ROOT = "/api/v1/program";

export type Send = (call: Omit<Call, "authorization" | "secrets">, options?: RequestOptions) => Promise<{ status: number; data: unknown }>;

export interface DaysQuery {
  /** `YYYY-MM-DD` in the person's time zone. At most 366 days from `start` to `end`. */
  start: string;
  end: string;
  /** At most 50. Left out: every project of theirs that isn't hidden. */
  projects?: string[];
}

function positive(n: number, what: string): number {
  if (!Number.isSafeInteger(n) || n < 1) throw new ParallaxError(`${what} is a positive whole number`);
  return n;
}

const query = (q: DaysQuery) => ({ start: q.start, end: q.end, projects: q.projects?.join(",") });

export class People {
  readonly #send: Send;

  /** @internal */
  constructor(send: Send) {
    this.#send = send;
  }

  async #get(id: number, what: string, q: DaysQuery, options?: RequestOptions): Promise<unknown> {
    const path = `${ROOT}/people/${positive(id, "a person's id")}/${what}`;
    const { data } = await this.#send({ method: "GET", route: `${ROOT}/people/{id}/${what}`, path, query: query(q) }, options);
    return data;
  }

  /** The body carries the email or Slack id, so neither is ever in a URL. */
  async lookup(who: PeopleLookup, options?: RequestOptions): Promise<Person> {
    const route = `${ROOT}/people/lookup`;
    const body = { type: "application/json", text: JSON.stringify(who) };
    return (await this.#send({ method: "POST", route, path: route, body }, options)).data as Person;
  }

  /** Seconds by project. Without `projects`, every project that isn't hidden is listed, also with zero seconds. */
  async time(id: number, q: DaysQuery, options?: RequestOptions): Promise<PersonTime> {
    return (await this.#get(id, "time", q, options)) as PersonTime;
  }

  async timeline(id: number, q: DaysQuery, options?: RequestOptions): Promise<PersonTimeline> {
    return (await this.#get(id, "timeline", q, options)) as PersonTimeline;
  }

  async checks(id: number, q: DaysQuery, options?: RequestOptions): Promise<PersonChecks> {
    return (await this.#get(id, "checks", q, options)) as PersonChecks;
  }

  /** Totals by kind of window. Like the other reads of the record, `not_allowed` while `record_open` is false. */
  async windows(id: number, q: DaysQuery, options?: RequestOptions): Promise<PersonWindows> {
    return (await this.#get(id, "windows", q, options)) as PersonWindows;
  }

  async pictures(id: number, q: DaysQuery, options?: RequestOptions): Promise<PersonPictures> {
    return (await this.#get(id, "pictures", q, options)) as PersonPictures;
  }

  async picture(id: number, request: number, atMs: number, options?: RequestOptions): Promise<PictureBytes> {
    const path = `${ROOT}/people/${positive(id, "a person's id")}/pictures/${positive(request, "a request")}/${positive(atMs, "at_ms")}`;
    const call = { method: "GET" as const, route: `${ROOT}/people/{id}/pictures/{request}/{at_ms}`, path, binary: true };
    return (await this.#send(call, options)).data as PictureBytes;
  }
}

export class Claims {
  readonly #send: Send;

  /** @internal */
  constructor(send: Send) {
    this.#send = send;
  }

  /** `created` is false when the same `external_ref` already held this exact request. */
  async create(input: NewClaim, options?: RequestOptions): Promise<{ claim: Claim; created: boolean }> {
    const route = `${ROOT}/claims`;
    const body = { type: "application/json", text: JSON.stringify(input) };
    const { status, data } = await this.#send({ method: "POST", route, path: route, body }, options);
    return { claim: data as Claim, created: status === 201 };
  }

  async get(id: number, options?: RequestOptions): Promise<Claim> {
    const path = `${ROOT}/claims/${positive(id, "a claim id")}`;
    return (await this.#send({ method: "GET", route: `${ROOT}/claims/{id}`, path }, options)).data as Claim;
  }
}

export async function readKey(send: Send, options?: RequestOptions): Promise<ProgramKey> {
  const route = `${ROOT}/key`;
  return (await send({ method: "GET", route, path: route }, options)).data as ProgramKey;
}
