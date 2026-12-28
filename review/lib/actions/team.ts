"use server";

import { redirect } from "next/navigation";
import { ApiError, type Api } from "../api";
import { getApi } from "../server";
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
/** Leaving: the page being left is gone, so this goes straight to the list of programs. */
export async function leave(program: string, body: { csrf: string; username: string }) {
  try {
    await (await getApi()).removeMember(program, body);
  } catch (error) {
    if (!(error instanceof ApiError)) throw error;
    return { ok: false as const, status: error.status, error: error.message, code: error.code };
  }
  redirect("/");
}
