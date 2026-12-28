import Link from "next/link";
import { JoinButton } from "@/components/HomeForms";
import { TopBar } from "@/components/shell/TopBar";
import { SignedOut } from "@/components/SignedOut";
import { Card, buttonClass } from "@/components/ui";
import { date } from "@/lib/format";
import { programHref } from "@/lib/nav";
import { getApi, signedIn } from "@/lib/server";
import { ROLE_LABEL } from "@/lib/roles";

export const metadata = { title: "Invite" };

export default async function Join({ params }: { params: Promise<{ code: string }> }) {
  const { code } = await params;
  const invite = await signedIn((api) => api.invitation(code));
  if (!invite) return <SignedOut next={`/review/join/${encodeURIComponent(code)}`} />;
  const home = await (await getApi()).home();
  return (
    <>
      <TopBar />
      <main className="mx-auto max-w-md px-4 py-16">
        <Card className="flex flex-col gap-3 text-center">
          <h1 className="hc-title">{invite.program.name}</h1>
          <p>You are invited as a <strong>{ROLE_LABEL[invite.role].toLowerCase()}</strong>.</p>
          {invite.member ? (
            <>
              <p className="hc-muted">You are already in this program.</p>
              <Link className={buttonClass()} href={programHref(invite.program.slug)}>Open it</Link>
            </>
          ) : (
            <JoinButton code={code} csrf={home.csrf} />
          )}
          <p className="hc-muted text-xs">The link works once, until {date(invite.expires_ms)}.</p>
        </Card>
      </main>
    </>
  );
}
