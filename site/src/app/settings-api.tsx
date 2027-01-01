import { useCallback, useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { isDemo, type Load } from "./api";
import { sampleSettings } from "./settings-sample";

export interface SettingsProfile {
  username: string; display_name: string; is_public: boolean; show_ai_tools: boolean; hide_projects: boolean;
  timezone: string; email: string | null; slack_id: string | null; verification_status: string | null;
}

export interface SettingsProject { id: string; hidden: boolean; repo_url: string | null; merged: string[] }
export interface SettingsDevice { id: number; name: string; os: string; version: string | null; last_seen: string; revoked: boolean }

export interface SettingsData {
  profile: SettingsProfile;
  timezones: string[];
  projects: SettingsProject[];
  merge_targets: string[];
  devices: SettingsDevice[];
  key: { prefix: string; created: string; last_used: string } | null;
  self_delete: boolean;
  tokens: { on: boolean; public: boolean };
  token_data: boolean;
  markdown_reading?: boolean;
}

export function useSettingsData(enabled: boolean) {
  const [load, setLoad] = useState<Load<SettingsData>>({ state: "loading" });
  const [revision, setRevision] = useState(0);
  const [refreshError, setRefreshError] = useState("");
  const refresh = useCallback(() => {
    setRefreshError("");
    setLoad(current => current.state === "error" ? { state: "loading" } : current);
    setRevision(n => n + 1);
  }, []);
  useEffect(() => {
    if (isDemo()) {
      setLoad({ state: "ready", data: sampleSettings() });
      return;
    }
    if (!enabled) return;
    const controller = new AbortController();
    let active = true;
    const timeout = window.setTimeout(() => controller.abort(), 12_000);
    async function fetchSettings() {
      try {
        const res = await fetch("/api/app/settings", {
          headers: { Accept: "application/json" }, cache: "no-store", credentials: "same-origin", redirect: "error", signal: controller.signal,
        });
        if (res.status === 401) {
          if (active) setLoad({ state: "signed-out" });
          return;
        }
        if (!res.ok || !res.headers.get("content-type")?.includes("application/json")) throw new Error();
        const data = await res.json() as SettingsData;
        if (active) {
          setRefreshError("");
          setLoad({ state: "ready", data });
        }
      } catch {
        if (active) {
          const message = "Couldn't load your settings. Check your connection and try again.";
          setLoad(current => current.state === "ready" ? current : { state: "error", message });
          setRefreshError(message);
        }
      } finally {
        window.clearTimeout(timeout);
      }
    }
    void fetchSettings();
    return () => {
      active = false;
      window.clearTimeout(timeout);
      controller.abort();
    };
  }, [enabled, revision]);
  return { load, refresh, refreshError };
}

interface SettingsResult { message?: string; editor_key?: string; error?: string }

export function SettingsForm({ action, csrf, refresh, confirm, onSaved, children, className = "" }: {
  action: string; csrf: string; refresh: () => void;
  confirm?: string | ((data: FormData) => string | undefined);
  onSaved?: (result: SettingsResult) => void;
  children: (pending: boolean) => ReactNode;
  className?: string;
}) {
  const inFlight = useRef(false);
  const [pending, setPending] = useState(false);
  const [notice, setNotice] = useState<{ text: string; error?: boolean }>();

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (inFlight.current) return;
    if (isDemo()) return setNotice({ text: "Sample data. Nothing is saved." });
    const form = new FormData(event.currentTarget);
    const prompt = typeof confirm === "function" ? confirm(form) : confirm;
    if (prompt && !window.confirm(prompt)) return;
    const body = new URLSearchParams();
    form.forEach((value, key) => { if (typeof value === "string") body.append(key, value); });
    inFlight.current = true;
    setPending(true);
    setNotice(undefined);
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 20_000);
    try {
      const response = await fetch(action, {
        method: "POST", headers: { Accept: "application/json" }, credentials: "same-origin",
        cache: "no-store", redirect: "error", signal: controller.signal, body,
      });
      const isJson = response.headers.get("content-type")?.includes("application/json");
      const result = isJson ? await response.json() as SettingsResult : undefined;
      if (!response.ok || !result) {
        const fallback = response.status === 401 ? "Your session expired. Sign in again and retry." :
          response.status === 403 ? "Couldn't verify this request. Refresh the page and try again." :
          response.status === 429 ? "Too many requests. Wait a moment before trying again." :
          "Couldn't save this setting. Refresh the page and try again.";
        setNotice({ text: response.status < 500 && result?.error || fallback, error: true });
        return;
      }
      setNotice({ text: result.message || "Saved." });
      onSaved?.(result);
      refresh();
    } catch {
      setNotice({ text: "Couldn't confirm the change. Refresh the page to check what saved before retrying.", error: true });
    } finally {
      window.clearTimeout(timer);
      inFlight.current = false;
      setPending(false);
    }
  }
  return <form action={action} method="post" className={className} onSubmit={event => void submit(event)}>
    <input type="hidden" name="csrf" value={csrf} />
    <fieldset className="contents" disabled={pending} aria-busy={pending}>{children(pending)}</fieldset>
    {notice && <p className="ui-caption basis-full whitespace-normal" role={notice.error ? "alert" : "status"}>{notice.text}</p>}
  </form>;
}
