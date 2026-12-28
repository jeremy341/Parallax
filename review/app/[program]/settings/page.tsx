import { SettingsForm } from "@/components/program/SettingsForm";
import { Badge, PageHeader } from "@/components/ui";
import { getApi, pageDesk } from "@/lib/server";

export const metadata = { title: "Settings" };

export default async function SettingsPage({ params }: { params: Promise<{ program: string }> }) {
  const desk = await pageDesk((await params).program, "settings");
  if (!desk) return null;
  const settings = await (await getApi()).settings(desk.slug);
  return (
    <>
      <PageHeader title="Settings" actions={<Badge tone={settings.verified ? "success" : "neutral"}>{settings.verified ? "Verified program" : "Not verified"}</Badge>} />
      <SettingsForm slug={desk.slug} csrf={desk.csrf} initial={settings} alone={desk.cover?.confirm === false} />
    </>
  );
}
