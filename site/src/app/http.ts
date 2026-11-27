/** Same-origin API requests. Mutations always include the account's CSRF token. */
export class ApiError extends Error {
  constructor(public status: number, message: string) { super(message); }
}

export async function jsonRequest<T>(path: string, init: RequestInit = {}): Promise<T> {
  if (!path.startsWith("/") || path.startsWith("//")) throw new Error("Expected a same-origin API path.");
  const response = await fetch(path, {
    ...init,
    credentials: "same-origin",
    headers: { accept: "application/json", ...init.headers },
  });
  const json = response.headers.get("content-type")?.includes("application/json");
  const body = json ? await response.json() : undefined;
  if (!response.ok) {
    const message = typeof body?.error === "string" ? body.error : response.status === 401 ? "Sign in to continue." : `The server answered ${response.status}.`;
    throw new ApiError(response.status, message);
  }
  if (!json) throw new ApiError(502, "The API is unavailable. Check the server connection.");
  return body as T;
}

export function postJSON<T>(path: string, csrf: string, values: Record<string, unknown> = {}): Promise<T> {
  return jsonRequest<T>(path, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ ...values, csrf }) });
}

export async function postForm(path: string, csrf: string, values: Record<string, string>): Promise<void> {
  const response = await fetch(path, {
    method: "POST", credentials: "same-origin",
    headers: { "content-type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({ ...values, csrf }),
  });
  if (!response.ok) throw new ApiError(response.status, `Could not save this change (${response.status}).`);
  if (response.url.includes("/auth/login")) throw new ApiError(401, "Your session expired. Sign in again.");
}
