import { QueueView } from "@/components/queue/QueueView";
import type { Search } from "@/lib/queue";
import { loadDesk } from "@/lib/server";

export const metadata = { title: "Needs review" };

export default async function NeedsReview({ params, searchParams }: { params: Promise<{ program: string }>; searchParams: Promise<Search> }) {
  const [{ program }, search] = await Promise.all([params, searchParams]);
  const desk = await loadDesk(program);
  if (!desk) return null;
  // A fraud reviewer has one list; it is their first page.
  const show = desk.you.role === "fraud" ? "fraud" : search.show === "mine" ? "mine" : "waiting";
  return <QueueView desk={desk} show={show} search={search} />;
}
