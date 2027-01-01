// Made-up settings for `?demo=1`. `?demo=empty` is an account with nothing set up. Nothing here is sent anywhere.
import type { Endpoint } from "./account-access";
import type { SettingsData } from "./settings-api";

const empty = () => typeof window !== "undefined" && new URLSearchParams(window.location.search).get("demo") === "empty";

export function sampleSettings(): SettingsData {
  const none = empty();
  return {
    profile: { username: "sample", display_name: "Sample Person", is_public: false, show_ai_tools: false, hide_projects: false, timezone: "Europe/Berlin", email: null, slack_id: null, verification_status: "verified" },
    timezones: ["Europe/Berlin", "UTC"],
    projects: none ? [] : [
      { id: "sample/game-port", hidden: false, repo_url: "https://example.com/sample/game-port", merged: [] },
      { id: "sample/website", hidden: false, repo_url: null, merged: [] },
    ],
    merge_targets: none ? [] : ["sample/game-port", "sample/website"],
    devices: none ? [] : [{ id: 1, name: "Sample laptop", os: "windows", version: "0.1.19", last_seen: "seen just now", revoked: false }],
    key: none ? null : { prefix: "kp_sample", created: "2 Dec 2026", last_used: "today" },
    self_delete: true,
    tokens: { on: false, public: false },
    token_data: false,
    markdown_reading: false,
  };
}

export const sampleApps = () => empty() ? [] : [{
  id: 1, app: "Sample Program", host: "program.example.com", connected_at: "2026-12-10T12:00:00Z", expires_at: "2027-03-10T12:00:00Z",
  last_read_at: "2026-12-30T09:00:00Z", scopes: ["profile", "read"], verified: true, record_open: false,
}];

export const sampleHackatime = () => ({ connected: false, send: false, imported: null });
export const sampleSharing = () => ({ projects: true, languages: true, activity: true, streak: false, ai_tools: false, links: empty() ? [] : [{ label: "", url: "https://example.com/me", host: "example.com" }] });
export const sampleSlack = () => ({ available: true, linked: null, daily: false, daily_hour: 21 });

export const sampleWebhooks = (): { endpoints: Endpoint[]; limit: number; events: string[] } => ({
  limit: 3,
  events: ["device.connected", "device.retired", "day.summary"],
  endpoints: empty() ? [] : [
    { id: 1, url: "https://example.com/hooks/parallax", host: "example.com", events: ["day.summary"], created_at: "2026-12-12T10:00:00Z", disabled: false, disabled_reason: null, failure_streak: 0, last_status: 204, last_attempt_at: "2027-01-01T06:00:00Z" },
    { id: 2, url: "https://old.example.net/parallax", host: "old.example.net", events: ["device.connected", "device.retired"], created_at: "2026-11-02T10:00:00Z", disabled: false, disabled_reason: null, failure_streak: 3, last_status: 502, last_attempt_at: "2026-12-29T18:20:00Z" },
  ],
});

export const sampleTokens = () => empty() ? [] : [
  { id: 1, name: "Readme script", prefix: "pat_Xk3fQ9ab", created_at: "2026-12-01T15:00:00Z", expires_at: "2027-03-01T15:00:00Z", expired: false, last_used_at: "2026-12-31T08:12:00Z" },
];

const at = (iso: string) => Date.parse(iso) / 1000;
export const sampleActivity = () => ({
  next_before: empty() ? null : 40,
  items: empty() ? [] : [
    { id: 44, at: at("2026-12-31T08:00:00Z"), action: "review.view", summary: "A staff member reviewed your data" },
    { id: 43, at: at("2026-12-12T10:00:00Z"), action: "webhook.create", summary: "Webhook to example.com added" },
    { id: 42, at: at("2026-12-10T12:00:00Z"), action: "app.connect", summary: "You authorized Sample Program to read your hours" },
    { id: 40, at: at("2026-12-01T15:00:00Z"), action: "api_token.create", summary: "API token Readme script created" },
  ],
});
