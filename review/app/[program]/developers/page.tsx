import { Addresses } from "@/components/program/developers/Addresses";
import { Client } from "@/components/program/developers/Client";
import { Keys } from "@/components/program/developers/Keys";
import { SubmitLink } from "@/components/program/developers/SubmitLink";
import { Deliveries, Webhooks } from "@/components/program/developers/Webhooks";
import { Callout, PageHeader } from "@/components/ui";
import { count } from "@/lib/format";
import { getApi, pageDesk } from "@/lib/server";

export const metadata = { title: "Developers" };

export default async function DevelopersPage({ params }: { params: Promise<{ program: string }> }) {
  const desk = await pageDesk((await params).program, "developers");
  if (!desk) return null;
  const data = await (await getApi()).developers(desk.slug);
  const props = { slug: desk.slug, csrf: desk.csrf, data };
  return (
    <>
      <PageHeader
        title="Developers"
        description={`${count(data.connected)} ${data.connected === 1 ? "participant" : "participants"} connected`}
        // The docs are the server's own pages, outside this app.
        actions={<a className="hc-link" href="/docs/programs/">Developer docs</a>}
      />
      <div className="rv-column rv-narrow">
        {!desk.verified && <Callout tone="warning">Not verified: your keys read connected participants only. Ask Parallax staff to verify the program.</Callout>}
        <SubmitLink {...props} />
        <Client {...props} />
        <Addresses {...props} />
        <Keys {...props} />
        <Webhooks {...props} />
        <Deliveries {...props} />
      </div>
    </>
  );
}
