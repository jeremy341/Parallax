"use server";

import { cookies } from "next/headers";
import { redirect } from "next/navigation";

/** Demo mode has no accounts: a cookie stands for being signed out. */
export async function demoSignOut(out: boolean) {
  if (process.env.REVIEW_DEMO !== "1") return;
  const jar = await cookies();
  if (out) jar.set("demo_signed_out", "1", { path: "/review", sameSite: "lax", httpOnly: true });
  else jar.delete({ name: "demo_signed_out", path: "/review" });
  redirect("/");
}
