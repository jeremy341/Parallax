"use server";

import type { Api } from "../api";
import { getApi } from "../server";
import { run } from "./run";

export async function next(...args: Parameters<Api["next"]>) {
  return run((api) => api.next(...args));
}
export async function claim(...args: Parameters<Api["claim"]>) {
  return run((api) => api.claim(...args));
}
export async function release(...args: Parameters<Api["release"]>) {
  return run((api) => api.release(...args));
}
export async function decide(...args: Parameters<Api["decide"]>) {
  return run((api) => api.decide(...args));
}
export async function second(...args: Parameters<Api["second"]>) {
  return run((api) => api.second(...args));
}
export async function note(...args: Parameters<Api["note"]>) {
  return run((api) => api.note(...args));
}
export async function recheck(...args: Parameters<Api["recheck"]>) {
  return run((api) => api.recheck(...args));
}
export async function reopen(...args: Parameters<Api["reopen"]>) {
  return run((api) => api.reopen(...args));
}
export async function proof(...args: Parameters<Api["proof"]>) {
  return run((api) => api.proof(...args));
}
export async function ban(...args: Parameters<Api["ban"]>) {
  return run((api) => api.ban(...args));
}
export async function banDrop(...args: Parameters<Api["banDrop"]>) {
  return run((api) => api.banDrop(...args));
}
export async function hold(...args: Parameters<Api["hold"]>) {
  return run((api) => api.hold(...args));
}
export async function unhold(...args: Parameters<Api["unhold"]>) {
  return run((api) => api.unhold(...args));
}
export async function fraud(...args: Parameters<Api["fraud"]>) {
  return run((api) => api.fraud(...args));
}

/** Keeps a claim alive. It changes nothing on screen, so no page is read again. */
export async function renew(program: string, id: number, csrf: string): Promise<void> {
  try {
    await (await getApi()).claim(program, id, { csrf });
  } catch {
    // Someone took it over, or the server is away: the next action says so.
  }
}
