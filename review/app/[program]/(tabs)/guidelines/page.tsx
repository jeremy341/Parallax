import { GuidelinesView } from "@/components/records/GuidelinesView";
import { getApi, pageDesk } from "@/lib/server";

export const metadata = { title: "Guidelines" };

export default async function GuidelinesPage({ params }: { params: Promise<{ program: string }> }) {
  const desk = await pageDesk((await params).program, "guidelines");
  if (!desk) return null;
  const guidelines = await (await getApi()).guidelines(desk.slug);
  return <GuidelinesView slug={desk.slug} csrf={desk.csrf} guidelines={guidelines} lead={desk.you.can.lead} reads={desk.you.can.review} />;
}
