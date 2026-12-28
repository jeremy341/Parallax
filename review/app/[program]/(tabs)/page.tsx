import { redirect } from "next/navigation";
import { QueueView } from "@/components/queue/QueueView";
import { programHref } from "@/lib/nav";
import type { Search } from "@/lib/queue";
import { loadDesk } from "@/lib/server";

export const metadata = { title: "Needs review" };

export default async function NeedsReview({ params, searchParams }: { params: Promise<{ program: string }>; searchParams: Promise<Search> }) {
  const [{ program }, search] = await Promise.all([params, searchParams]);
  const desk = await loadDesk(program);
  if (!desk) return null;
  // A fraud reviewer has one list; it is their first page.
  if (desk.you.role === "fraud") redirect(programHref(desk.slug, "fraud-reviews"));
  return <QueueView desk={desk} show={search.show === "mine" ? "mine" : "waiting"} search={search} />;
}
