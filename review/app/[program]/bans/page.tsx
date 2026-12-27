import { BansList } from "@/components/program/BansList";
import { PageHeader } from "@/components/ui";
import { getApi, pageDesk } from "@/lib/server";

export const metadata = { title: "Bans" };

export default async function BansPage({ params }: { params: Promise<{ program: string }> }) {
  const desk = await pageDesk((await params).program, "bans");
  if (!desk) return null;
  const { rows } = await (await getApi()).bans(desk.slug);
  return (
    <>
      <PageHeader title="Bans" />
      <BansList slug={desk.slug} csrf={desk.csrf} bans={rows} now={Date.now()} names={desk.names} />
    </>
  );
}
