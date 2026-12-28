import { RepliesView } from "@/components/program/RepliesView";
import { settingsForm } from "@/lib/settings";
import { PageHeader } from "@/components/ui";
import { getApi, pageDesk } from "@/lib/server";

export const metadata = { title: "Saved replies" };

export default async function RepliesPage({ params }: { params: Promise<{ program: string }> }) {
  const desk = await pageDesk((await params).program, "replies");
  if (!desk) return null;
  const api = await getApi();
  const [replies, settings] = await Promise.all([api.replies(desk.slug), desk.you.can.lead ? api.settings(desk.slug) : null]);
  return (
    <>
      <PageHeader title="Saved replies" description="Words you send often. Type /name and a space in a message to a participant." />
      <RepliesView slug={desk.slug} csrf={desk.csrf} team={replies.team} mine={replies.mine} settings={settings && settingsForm(settings)} />
    </>
  );
}
