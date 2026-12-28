// The heading and tab row shared by the queues and the record pages.
import type { ReactNode } from "react";
import { ReviewTabs } from "@/components/queue/ReviewTabs";
import { PageHeader } from "@/components/ui";
import { loadDesk } from "@/lib/server";

export default async function Tabs({ children, params }: { children: ReactNode; params: Promise<{ program: string }> }) {
  const desk = await loadDesk((await params).program);
  // Signed out: the frame above shows the sign-in page.
  if (!desk) return null;
  return (
    <>
      <PageHeader title="Review" />
      <ReviewTabs slug={desk.slug} you={desk.you} counts={desk.counts} />
      {children}
    </>
  );
}
