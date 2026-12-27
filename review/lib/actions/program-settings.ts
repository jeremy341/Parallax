"use server";

import type { Api } from "../api";
import { run } from "./run";

export async function saveSettings(...args: Parameters<Api["saveSettings"]>) {
  return run((api) => api.saveSettings(...args));
}
export async function saveFields(...args: Parameters<Api["saveFields"]>) {
  return run((api) => api.saveFields(...args));
}
export async function saveMyReplies(...args: Parameters<Api["saveMyReplies"]>) {
  return run((api) => api.saveMyReplies(...args));
}
export async function saveGuidelines(...args: Parameters<Api["saveGuidelines"]>) {
  return run((api) => api.saveGuidelines(...args));
}
export async function readGuidelines(...args: Parameters<Api["readGuidelines"]>) {
  return run((api) => api.readGuidelines(...args));
}
export async function liftBan(...args: Parameters<Api["liftBan"]>) {
  return run((api) => api.liftBan(...args));
}
