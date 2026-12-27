// The api for the request being served, and what every program page needs.
import { cookies, headers } from "next/headers";
import { notFound } from "next/navigation";
import { cache } from "react";
import { ApiError, chosenSend, createApi, sessionCookie, type Api } from "./api";
import type { Desk } from "./types";

export const getApi = cache(async (): Promise<Api> => {
  const [jar, head] = await Promise.all([cookies(), headers()]);
  // In demo mode there is no session; a cookie stands for being signed out.
  const demoOut = process.env.REVIEW_DEMO === "1" && jar.get("demo_signed_out") ? "out" : null;
  const cookie = demoOut ?? sessionCookie((name) => jar.get(name)?.value);
  return createApi(await chosenSend(), { cookie, origin: head.get("origin") });
});

/** The answer, or null when the visitor is signed out. A 404 shows the not-found page. */
export async function signedIn<T>(read: (api: Api) => Promise<T>): Promise<T | null> {
  try {
    return await read(await getApi());
  } catch (error) {
    if (error instanceof ApiError && error.status === 401) return null;
    if (error instanceof ApiError && error.status === 404) notFound();
    throw error;
  }
}

/** The shell of a program's pages, read once a request. */
export const loadDesk = cache((slug: string): Promise<Desk | null> => signedIn((api) => api.desk(slug)));
