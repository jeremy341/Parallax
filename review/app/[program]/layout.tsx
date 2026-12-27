// The frame of a program's pages: slim top bar, sidebar, and the page beside it. Laid out like loadout's reviewer layout.
import type { ReactNode } from "react";
import { Account } from "@/components/shell/Account";
import { RailProvider, RailToggle } from "@/components/shell/rail";
import { Search } from "@/components/shell/Search";
import { Sidebar } from "@/components/shell/Sidebar";
import { TopBar } from "@/components/shell/TopBar";
import { SignedOut } from "@/components/SignedOut";
import { programHref } from "@/lib/nav";
import { loadDesk } from "@/lib/server";

export default async function ProgramLayout({ children, params }: { children: ReactNode; params: Promise<{ program: string }> }) {
  const { program } = await params;
  const desk = await loadDesk(program);
  if (!desk) return <SignedOut next={`/review${programHref(program)}`} />;
  const account = <Account user={desk.you} csrf={desk.csrf} demo={process.env.REVIEW_DEMO === "1"} />;
  return (
    <RailProvider>
      <a className="rv-skip" href="#main">Skip to content</a>
      <TopBar start={<RailToggle />} middle={<Search slug={desk.slug} you={desk.you} />} />
      <div className="rv-body">
        <Sidebar slug={desk.slug} name={desk.name} programs={desk.programs} you={desk.you} counts={desk.counts} account={account} />
        <main id="main" tabIndex={-1} className="rv-main rv-page">{children}</main>
      </div>
    </RailProvider>
  );
}
