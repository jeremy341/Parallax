// One tab's page: who may open it, then its list.
import type { Search } from "@/lib/queue";
import { pageDesk } from "@/lib/server";
import type { Show } from "@/lib/types";
import { QueueView } from "./QueueView";

export interface QueuePageProps {
  params: Promise<{ program: string }>;
  searchParams: Promise<Search>;
}

export async function QueuePage({ params, searchParams, id, show }: QueuePageProps & { id: string; show: Show }) {
  const [{ program }, search] = await Promise.all([params, searchParams]);
  const desk = await pageDesk(program, id);
  if (!desk) return null;
  return <QueueView desk={desk} show={show} search={search} />;
}
