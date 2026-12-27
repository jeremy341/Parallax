import Link from "next/link";
import { NewProgram } from "@/components/HomeForms";
import { Account } from "@/components/shell/Account";
import { TopBar } from "@/components/shell/TopBar";
import { SignedOut } from "@/components/SignedOut";
import { Badge, Card, EmptyState, PageHeader, Table } from "@/components/ui";
import { count } from "@/lib/format";
import { programHref } from "@/lib/nav";
import { signedIn } from "@/lib/server";
import { ROLE_LABEL } from "@/lib/roles";

export default async function Home() {
  const home = await signedIn((api) => api.home());
  if (!home) return <SignedOut />;
  return (
    <>
      <TopBar end={<Account bar user={home.user} csrf={home.csrf} demo={process.env.REVIEW_DEMO === "1"} />} />
      <main id="main" className="rv-page" style={{ maxWidth: 1024 }}>
        <PageHeader title="Your programs" description={`Signed in as ${home.user.name ?? home.user.username}.`} />
        <div className="grid items-start gap-6 md:grid-cols-[minmax(0,1fr)_320px]">
          <Card flush>
            {home.programs.length ? (
              <Table headers={["Program", "Your role", "Waiting"]}>
                {home.programs.map((p) => (
                  <tr key={p.slug}>
                    <td>
                      <Link className="font-semibold hover:underline" href={programHref(p.slug)}>{p.name}</Link>{" "}
                      {!p.verified && <Badge>Not verified</Badge>}
                    </td>
                    <td>{ROLE_LABEL[p.role]}</td>
                    <td>{count(p.waiting)}</td>
                  </tr>
                ))}
              </Table>
            ) : (
              <EmptyState title="No programs yet">Make one, or open an invite link a lead sent you.</EmptyState>
            )}
          </Card>
          <Card>
            <h2 className="hc-heading mb-3">New program</h2>
            {home.can_create ? <NewProgram csrf={home.csrf} /> : <p className="hc-muted">You can't make more programs.</p>}
          </Card>
        </div>
      </main>
    </>
  );
}
