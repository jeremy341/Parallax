"use server";

import type { Api } from "../api";
import { run } from "./run";

export async function invite(...args: Parameters<Api["invite"]>) {
  return run((api) => api.invite(...args));
}
export async function uninvite(...args: Parameters<Api["uninvite"]>) {
  return run((api) => api.uninvite(...args));
}
export async function setRole(...args: Parameters<Api["setRole"]>) {
  return run((api) => api.setRole(...args));
}
export async function setMarkers(...args: Parameters<Api["setMarkers"]>) {
  return run((api) => api.setMarkers(...args));
}
export async function removeMember(...args: Parameters<Api["removeMember"]>) {
  return run((api) => api.removeMember(...args));
}
