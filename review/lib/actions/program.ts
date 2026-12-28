"use server";

import type { Api } from "../api";
import { run } from "./run";

export async function createProgram(...args: Parameters<Api["createProgram"]>) {
  return run((api) => api.createProgram(...args));
}
export async function join(...args: Parameters<Api["join"]>) {
  return run((api) => api.join(...args));
}
