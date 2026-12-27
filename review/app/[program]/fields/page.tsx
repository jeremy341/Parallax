import { FieldsEditor } from "@/components/program/FieldsEditor";
import { PageHeader } from "@/components/ui";
import { getApi, pageDesk } from "@/lib/server";

export const metadata = { title: "Review fields" };

export default async function FieldsPage({ params }: { params: Promise<{ program: string }> }) {
  const desk = await pageDesk((await params).program, "fields");
  if (!desk) return null;
  const settings = await (await getApi()).settings(desk.slug);
  return (
    <>
      <PageHeader title="Review fields" />
      <FieldsEditor slug={desk.slug} csrf={desk.csrf} fields={settings.fields ?? []} />
    </>
  );
}
