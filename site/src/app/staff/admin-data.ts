import { withRequestTimeout } from "../request-timeout.ts";

export type AdminTab = "overview" | "users" | "staff" | "programs" | "audit";

export function beginAdminMutation(active: Set<string>, key: string): boolean {
  if (active.size > 0) return false;
  active.add(key);
  return true;
}

export const ADMIN_TABS: { id: AdminTab; label: string }[] = [
  { id: "overview", label: "Overview" },
  { id: "users", label: "Users" },
  { id: "staff", label: "Staff" },
  { id: "programs", label: "Programs" },
  { id: "audit", label: "Audit log" },
];

export interface AdminUser {
  username: string;
  displayName: string;
  slackId: string;
  trust: string;
  created: string;
  role: string;
  canChangeRole: boolean;
}

export interface AdminProgramKey {
  prefix: string;
  name: string;
  createdAt: string;
  lastUsedAt: string;
  revokedAt: string;
}

export interface AdminProgram {
  slug: string;
  name: string;
  createdAt: string;
  verified: boolean;
  leads: string;
  keys: AdminProgramKey[];
}

export interface AdminAuditEntry {
  at: string;
  actor: string;
  action: string;
  target: string;
  detail: unknown;
  detailText: string;
}

export interface AdminSnapshot {
  csrf: string;
  roles: string[];
  overview: {
    accounts: string;
    linkedDevices: string;
    recentDevices: string;
    programs: string;
  };
  users: AdminUser[];
  staff: AdminUser[];
  programs: AdminProgram[];
  audit: AdminAuditEntry[];
}

export interface NewKeyReveal {
  program: string;
  prefix: string;
  key: string;
}

function text(element: Element | null): string {
  return element?.textContent?.trim() ?? "";
}

function readUsers(table: HTMLTableElement | null): AdminUser[] {
  return Array.from(table?.querySelectorAll("tbody tr") ?? []).flatMap((row) => {
    const cells = Array.from(row.querySelectorAll(":scope > td"));
    const account = cells[0];
    const roleControl = cells[4]?.querySelector<HTMLSelectElement>('select[name="role"]');
    const username = text(account?.querySelector('a[href^="/@"]') ?? null);
    if (!username) return [];
    return [{
      username,
      displayName: text(account?.querySelector(".muted") ?? null),
      slackId: text(cells[1] ?? null) || "—",
      trust: text(cells[2] ?? null) || "unknown",
      created: text(cells[3] ?? null) || "—",
      role: roleControl?.value || text(cells[4] ?? null) || "user",
      canChangeRole: roleControl !== null,
    }];
  });
}

/** The line under a program's name on /admin: "Created … UTC · Verified · Leads: a b". */
export function programLine(line: string) {
  const [created = "", verified = "", leads = ""] = line.split("·").map((part) => part.trim());
  return {
    createdAt: created.replace(/^Created\s+/, "").replace(/\s+UTC$/, ""),
    verified: verified === "Verified",
    leads: leads.replace(/^Leads:\s*/, "").replace(/\s+/g, " "),
  };
}

function readPrograms(root: Element): AdminProgram[] {
  return Array.from(root.querySelectorAll<HTMLElement>("#programs .prog")).map((card) => {
    const heading = card.querySelector("h3");
    const slug = text(heading?.querySelector("code") ?? null);
    const name = heading?.firstChild?.textContent?.trim() || text(heading).replace(slug, "").trim();
    const about = programLine(text(card.querySelector("p.small")));
    const keys = Array.from(card.querySelectorAll("table tbody tr")).map((row) => {
      const cells = Array.from(row.querySelectorAll(":scope > td"));
      const action = text(cells[4] ?? null);
      const revokedMatch = action.match(/^revoked\s+(.+)$/i);
      return {
        prefix: text(cells[0]?.querySelector("code") ?? cells[0] ?? null),
        name: text(cells[1] ?? null) || "—",
        createdAt: text(cells[2] ?? null) || "—",
        lastUsedAt: text(cells[3] ?? null) || "Never",
        revokedAt: revokedMatch?.[1] ?? "",
      };
    });
    return { slug, name, ...about, keys };
  }).filter((program) => program.slug.length > 0);
}

function readAudit(root: Element): AdminAuditEntry[] {
  return Array.from(root.querySelectorAll("#audit tbody tr")).map((row) => {
    const cells = Array.from(row.querySelectorAll(":scope > td"));
    const detailText = text(cells[4]?.querySelector("code") ?? cells[4] ?? null);
    let detail: unknown = detailText;
    try {
      detail = JSON.parse(detailText) as unknown;
    } catch {
      // Keep unexpected legacy detail readable as plain text.
    }
    return {
      at: text(cells[0] ?? null),
      actor: text(cells[1] ?? null) || "Unknown",
      action: text(cells[2] ?? null) || "unknown",
      target: text(cells[3] ?? null),
      detail,
      detailText,
    };
  });
}

export function parseAdminDocument(html: string): AdminSnapshot {
  const document = new DOMParser().parseFromString(html, "text/html");
  const root = document.querySelector<HTMLElement>(".parallax-admin");
  if (!root) throw new Error("Admin data could not be read. Refresh the page and try again.");

  const metric = (name: string, fallback = "0") =>
    root.querySelector<HTMLElement>('[data-metric="' + name + '"]')?.textContent?.trim() || fallback;
  const roles = Array.from(root.querySelectorAll<HTMLSelectElement>('select[name="role"] option'))
    .map((option) => option.value || text(option))
    .filter((role, index, list) => role.length > 0 && list.indexOf(role) === index);
  const programs = readPrograms(root);

  return {
    csrf: root.querySelector<HTMLInputElement>('input[name="csrf"]')?.value ?? "",
    roles: roles.length ? roles : ["user", "reviewer", "admin"],
    overview: {
      accounts: metric("accounts"),
      linkedDevices: metric("linked"),
      recentDevices: metric("recent"),
      programs: metric("programs", String(programs.length)),
    },
    users: readUsers(root.querySelector<HTMLTableElement>("#users table")),
    staff: readUsers(root.querySelector<HTMLTableElement>("#staff table")),
    programs,
    audit: readAudit(root),
  };
}

export function parseNewKeyReveal(html: string, program: string): NewKeyReveal | null {
  const document = new DOMParser().parseFromString(html, "text/html");
  const key = text(document.querySelector(".cmd code"));
  if (!key) return null;
  return {
    program,
    prefix: text(document.querySelector(".sub code")),
    key,
  };
}

export async function requestAdminPage(query: string, signal: AbortSignal): Promise<AdminSnapshot> {
  const params = new URLSearchParams();
  if (query) params.set("q", query);
  const serialized = params.toString();
  const suffix = serialized ? "?" + serialized : "";
  return withRequestTimeout(async (requestSignal) => {
    const response = await fetch("/admin" + suffix, {
      credentials: "same-origin",
      cache: "no-store",
      headers: { Accept: "text/html" },
      signal: requestSignal,
    });
    if (!response.ok) {
      throw new Error(response.status === 404
        ? "Admin is unavailable for this account."
        : "Admin could not load. Refresh the page and try again.");
    }
    return parseAdminDocument(await response.text());
  }, 20_000, "Admin could not load. Refresh the page and try again.", signal);
}

export async function postAdminForm(action: string, fields: Record<string, string>): Promise<{ html: string; url: string }> {
  return withRequestTimeout(async (signal) => {
    const response = await fetch(action, {
      method: "POST",
      credentials: "same-origin",
      headers: { Accept: "text/html" },
      signal,
      body: new URLSearchParams(fields),
    });
    const html = await response.text();
    if (!response.ok) {
      throw new Error(response.status === 401 || response.status === 403
        ? "The action was not saved. Your staff access or session may have changed."
        : "The action was not saved. Check the values and try again.");
    }
    return { html, url: response.url };
  }, 20_000, "The action may have saved, but Admin could not confirm it. Refresh before retrying.");
}
