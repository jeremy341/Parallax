// The read API: crates/server/src/api/read.rs. Only GET. Dates are sent as written.
import { ParallaxError } from "./errors.js";
import { checkCredential, segment, Transport, type ClientOptions, type Query, type RequestOptions } from "./http.js";
import type {
  Category, Hours, Leaderboard, Me, MyProject, ProjectDetail, ProjectTime, Span, StatsResponse, TokenInfo, TrustFactor,
} from "./types.js";

export interface TotalSecondsQuery {
  /** A date or an ISO 8601 time. `end_date` itself is not included. */
  start_date?: string;
  end_date?: string;
  filter_by_project?: string[];
  filter_by_category?: Category[];
  no_ai_coding?: boolean;
}

export interface StatsQuery extends Omit<TotalSecondsQuery, "filter_by_category"> {
  features?: Array<"languages" | "projects">;
  /** Keep this many languages and projects. */
  limit?: number;
}

export interface WindowQuery {
  /** A date means its midnight UTC. */
  start?: string;
  end?: string;
}

export interface SpansQuery {
  start_date?: string;
  end_date?: string;
  projects?: string[];
}

export interface MyProjectsQuery extends WindowQuery {
  projects?: string[];
  include_archived?: boolean;
}

/** The server splits lists at commas, and reads an empty value as no filter at all. */
function list(values: readonly string[] | undefined, what: string): string | undefined {
  if (values === undefined) return undefined;
  if (values.length === 0 || values.some((v) => v.trim() === "" || v.includes(","))) {
    throw new ParallaxError(`${what} needs at least one name, none empty or holding a comma`);
  }
  return values.join(",");
}

type Get = <T>(route: string, path: string, query: Query | undefined, options: RequestOptions | undefined) => Promise<T>;

function getter(transport: Transport, credential: string | undefined): Get {
  return async <T>(route: string, path: string, query: Query | undefined, options: RequestOptions | undefined) => {
    const { data } = await transport.send(
      {
        method: "GET",
        route,
        path,
        query,
        ...(credential && { authorization: `Bearer ${credential}`, secrets: [credential] }),
      },
      options,
    );
    return data as T;
  };
}

/** One account's time, as far as the caller may see it. */
export class UserReads {
  readonly #get: Get;
  readonly #base: string;

  /** @internal */
  constructor(get: Get, who: string | number) {
    this.#get = get;
    this.#base = `/api/v1/users/${segment(who, "who")}`;
  }

  // GET /api/v1/users/{who}/stats: api/read.rs (stats). A read covers at most 731 days.
  stats(query: StatsQuery = {}, options?: RequestOptions): Promise<StatsResponse> {
    return this.#get("/api/v1/users/{who}/stats", `${this.#base}/stats`, {
      start_date: query.start_date,
      end_date: query.end_date,
      filter_by_project: list(query.filter_by_project, "filter_by_project"),
      features: query.features?.join(","),
      limit: query.limit,
      no_ai_coding: query.no_ai_coding,
    }, options);
  }

  // GET /api/v1/users/{who}/stats?total_seconds=true: api/read.rs (stats)
  async totalSeconds(query: TotalSecondsQuery = {}, options?: RequestOptions): Promise<number> {
    const body = await this.#get<{ total_seconds: number }>("/api/v1/users/{who}/stats", `${this.#base}/stats`, {
      total_seconds: true,
      start_date: query.start_date,
      end_date: query.end_date,
      filter_by_project: list(query.filter_by_project, "filter_by_project"),
      filter_by_category: list(query.filter_by_category, "filter_by_category"),
      no_ai_coding: query.no_ai_coding,
    }, options);
    return body.total_seconds;
  }

  // GET /api/v1/users/{who}/projects: api/read.rs (projects). Without dates, the last 30 days.
  async projectNames(query: WindowQuery = {}, options?: RequestOptions): Promise<string[]> {
    const body = await this.#get<{ projects: string[] }>(
      "/api/v1/users/{who}/projects", `${this.#base}/projects`, { start: query.start, end: query.end }, options);
    return body.projects;
  }

  // GET /api/v1/users/{who}/projects/details: api/read.rs (projects_details). Without dates, the last year.
  async projectDetails(
    query: WindowQuery & { projects?: string[] } = {}, options?: RequestOptions,
  ): Promise<ProjectDetail[]> {
    const body = await this.#get<{ projects: ProjectDetail[] }>(
      "/api/v1/users/{who}/projects/details", `${this.#base}/projects/details`,
      { start: query.start, end: query.end, projects: list(query.projects, "projects") }, options);
    return body.projects;
  }

  // GET /api/v1/users/{who}/project/{name}: api/read.rs (project). 404 when there is nothing.
  project(name: string, query: WindowQuery = {}, options?: RequestOptions): Promise<ProjectDetail> {
    return this.#get("/api/v1/users/{who}/project/{name}", `${this.#base}/project/${segment(name, "name")}`,
      { start: query.start, end: query.end }, options);
  }
}

/** Adds the stretches of time, which strangers are refused (403). */
export class OwnReads extends UserReads {
  readonly #get: Get;
  readonly #path: string;

  /** @internal */
  constructor(get: Get, who: string | number) {
    super(get, who);
    this.#get = get;
    this.#path = `/api/v1/users/${segment(who, "who")}/heartbeats/spans`;
  }

  // GET /api/v1/users/{who}/heartbeats/spans: api/read.rs (heartbeat_spans)
  async spans(query: SpansQuery = {}, options?: RequestOptions): Promise<Span[]> {
    // `project` takes one name as it is; `filter_by_project` is split at commas.
    const one = query.projects?.length === 1 ? query.projects[0] : undefined;
    // A blank value reads as no filter and would answer with every project.
    if (one !== undefined && one.trim() === "") throw new ParallaxError("projects needs a name that is not blank");
    const body = await this.#get<{ spans: Span[] }>("/api/v1/users/{who}/heartbeats/spans", this.#path, {
      start_date: query.start_date,
      end_date: query.end_date,
      project: one,
      filter_by_project: one === undefined ? list(query.projects, "projects") : undefined,
    }, options);
    return body.spans;
  }
}

/** A participant or public account, by id or username. A program key also takes a Slack ID. */
export class NamedReads extends OwnReads {
  readonly #get: Get;
  readonly #path: string;

  /** @internal */
  constructor(get: Get, who: string | number) {
    super(get, who);
    this.#get = get;
    this.#path = `/api/v1/users/${segment(who, "who")}/trust_factor`;
  }

  // GET /api/v1/users/{who}/trust_factor: api/read.rs (trust_factor). It does not resolve `my`.
  trustFactor(options?: RequestOptions): Promise<TrustFactor> {
    return this.#get("/api/v1/users/{who}/trust_factor", this.#path, undefined, options);
  }
}

export interface LeaderboardReads {
  // GET /api/v1/leaderboard/daily: api/read.rs (daily_board). `limit` is 1 to 200.
  daily(query?: { limit?: number }, options?: RequestOptions): Promise<Leaderboard>;
  // GET /api/v1/leaderboard/weekly: api/read.rs (weekly_board)
  weekly(query?: { limit?: number }, options?: RequestOptions): Promise<Leaderboard>;
}

function leaderboards(get: Get): LeaderboardReads {
  const board = (period: "daily" | "weekly") => (query: { limit?: number } = {}, options?: RequestOptions) =>
    get<Leaderboard>(`/api/v1/leaderboard/${period}`, `/api/v1/leaderboard/${period}`, { limit: query.limit }, options);
  return { daily: board("daily"), weekly: board("weekly") };
}

/** Without a credential: public profiles (whole days only) and the leaderboard. */
export class PublicClient {
  readonly #get: Get;
  readonly leaderboard: LeaderboardReads;

  constructor(options: ClientOptions) {
    this.#get = getter(new Transport(options), undefined);
    this.leaderboard = leaderboards(this.#get);
  }

  /** `spans` answers 403 here. */
  user(who: string | number): Omit<NamedReads, "spans"> {
    return new NamedReads(this.#get, who);
  }
}

/** A personal read-only token (`pat_`): its owner's data and nothing else. crates/server/src/api/api_tokens.rs */
export class PersonalClient {
  readonly my: OwnReads;

  constructor(options: ClientOptions & { token: string }) {
    const token = checkCredential(options.token, "pat_", "token");
    this.my = new OwnReads(getter(new Transport(options), token), "my");
  }
}

/** A participant's token from connecting (`app_`). Each read renews it. crates/server/src/connections.rs */
export class AppClient {
  readonly #get: Get;
  /** Needs the `read` scope. */
  readonly my: OwnReads;

  constructor(options: ClientOptions & { token: string }) {
    this.#get = getter(new Transport(options), checkCredential(options.token, "app_", "token"));
    this.my = new OwnReads(this.#get, "my");
  }

  // GET /api/v1/authenticated/me: api/read.rs (my_profile). Scope `profile`.
  me(options?: RequestOptions): Promise<Me> {
    return this.#get("/api/v1/authenticated/me", "/api/v1/authenticated/me", undefined, options);
  }

  // GET /oauth/token/info: api/connect.rs (token_info). Any scope. It counts as a read.
  tokenInfo(options?: RequestOptions): Promise<TokenInfo> {
    return this.#get("/oauth/token/info", "/oauth/token/info", undefined, options);
  }

  // GET /api/v1/authenticated/project_time: api/project_time.rs. Scope `read`. 1 to 50 names, at most 366 days. A day is
  // `YYYY-MM-DD` in UTC with the end day included; Unix seconds leave the end out.
  async projectTime(
    query: { projects: string[]; start_date: string; end_date: string }, options?: RequestOptions,
  ): Promise<ProjectTime> {
    const projects = list(query.projects, "projects");
    return this.#get("/api/v1/authenticated/project_time", "/api/v1/authenticated/project_time",
      { projects, start_date: query.start_date, end_date: query.end_date }, options);
  }

  // GET /api/v1/authenticated/hours: api/read.rs (my_hours). Scope `read`. Whole UTC days, both included.
  hours(query: { start_date?: string; end_date?: string } = {}, options?: RequestOptions): Promise<Hours> {
    return this.#get("/api/v1/authenticated/hours", "/api/v1/authenticated/hours",
      { start_date: query.start_date, end_date: query.end_date }, options);
  }

  // GET /api/v1/authenticated/projects: api/read.rs (my_projects). Scope `read`.
  async projects(query: MyProjectsQuery = {}, options?: RequestOptions): Promise<MyProject[]> {
    const body = await this.#get<{ projects: MyProject[] }>("/api/v1/authenticated/projects", "/api/v1/authenticated/projects", {
      start: query.start,
      end: query.end,
      projects: list(query.projects, "projects"),
      include_archived: query.include_archived,
    }, options);
    return body.projects;
  }

  // GET /api/v1/authenticated/streak: api/read.rs (my_streak). Scope `read`.
  async streak(options?: RequestOptions): Promise<number> {
    const body = await this.#get<{ streak_days: number }>(
      "/api/v1/authenticated/streak", "/api/v1/authenticated/streak", undefined, options);
    return body.streak_days;
  }
}

/** The reads a program key makes. `ProgramClient` in program.ts adds people and claims. */
export class ProgramReads {
  readonly #get: Get;
  readonly leaderboard: LeaderboardReads;

  constructor(transport: Transport, key: string) {
    this.#get = getter(transport, key);
    this.leaderboard = leaderboards(this.#get);
  }

  user(who: string | number): NamedReads {
    return new NamedReads(this.#get, who);
  }

  // GET /api/v1/users/lookup_email/{email}: api/read.rs (lookup_email). Only participants who allowed `profile`.
  lookupEmail(email: string, options?: RequestOptions): Promise<{ user_id: number; email: string }> {
    return this.#get("/api/v1/users/lookup_email/{email}",
      `/api/v1/users/lookup_email/${segment(email, "email")}`, undefined, options);
  }

  // GET /api/v1/users/lookup_slack_uid/{id}: api/read.rs (lookup_slack_uid). The same rule.
  lookupSlackId(slackId: string, options?: RequestOptions): Promise<{ user_id: number; slack_uid: string }> {
    return this.#get("/api/v1/users/lookup_slack_uid/{id}",
      `/api/v1/users/lookup_slack_uid/${segment(slackId, "slackId")}`, undefined, options);
  }
}
