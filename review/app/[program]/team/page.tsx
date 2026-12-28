import { TeamView } from "@/components/program/TeamView";
import { PageHeader } from "@/components/ui";
import { getApi, pageDesk } from "@/lib/server";

export const metadata = { title: "Team" };

export default async function TeamPage({ params }: { params: Promise<{ program: string }> }) {
  const desk = await pageDesk((await params).program, "team");
  if (!desk) return null;
  const team = await (await getApi()).team(desk.slug);
  return (
    <>
      <PageHeader title="Team" />
      <TeamView slug={desk.slug} program={desk.name} csrf={desk.csrf} team={team} lead={desk.you.can.lead} names={desk.names} alone={desk.cover?.confirm === false} />
    </>
  );
}
