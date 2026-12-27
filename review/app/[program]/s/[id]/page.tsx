// One submission's desk: evidence on the left, the decision on the right. Laid out like loadout's review page; see NOTICE.md.
// Opening it claims nothing.
import { notFound } from "next/navigation";
import { ActionsTab } from "@/components/desk/ActionsTab";
import { Callouts } from "@/components/desk/Callouts";
import { Checks } from "@/components/desk/Checks";
import { CommitsTab } from "@/components/desk/CommitsTab";
import { DeskKeys } from "@/components/desk/DeskKeys";
import { DeskState } from "@/components/desk/DeskState";
import { Head, TopRow } from "@/components/desk/Head";
import { Heartbeat } from "@/components/desk/Heartbeat";
import { HistoryTab } from "@/components/desk/HistoryTab";
import { Links } from "@/components/desk/Links";
import { NotesTab } from "@/components/desk/NotesTab";
import { OthersTab } from "@/components/desk/OthersTab";
import { OverviewTab } from "@/components/desk/OverviewTab";
import { PicturesTab } from "@/components/desk/PicturesTab";
import { RepoTab } from "@/components/desk/RepoTab";
import { ReviewPanel } from "@/components/desk/ReviewPanel";
import { Split } from "@/components/desk/Split";
import { Tabs } from "@/components/desk/Tabs";
import { TimeTab } from "@/components/desk/TimeTab";
import { normalize } from "@/lib/desk/normalize";
import { ownList } from "@/lib/desk/rules";
import { loadDesk, signedIn } from "@/lib/server";
import type { Show } from "@/lib/types";

const SHOWS: Show[] = ["waiting", "second_look", "appeal", "mine", "done", "ban_proposed", "fraud"];

export const metadata = { title: "Submission" };

export default async function SubmissionPage({ params, searchParams }: {
  params: Promise<{ program: string; id: string }>;
  searchParams: Promise<{ show?: string }>;
}) {
  const [{ program, id }, search] = await Promise.all([params, searchParams]);
  if (!/^\d{1,15}$/.test(id)) notFound();
  const asked = SHOWS.find((s) => s === search.show);
  const desk = await loadDesk(program);
  // The layout says to sign in.
  if (!desk) return null;
  const read = await signedIn((api) => api.submission(program, Number(id), asked));
  if (!read) return null;
  let w = normalize(read);
  // With no list named, previous and next walk the submission's own.
  const show = asked ?? ownList(w, desk.you);
  // The server's answer to no list is this one, so only another list is read again.
  if (!asked && show !== (desk.you.role === "fraud" ? "fraud" : "waiting")) {
    const again = await signedIn((api) => api.submission(program, Number(id), show));
    if (again) w = normalize(again);
  }
  // The server serves pictures itself; demo mode has no server and draws its own.
  const pictures = process.env.REVIEW_DEMO === "1" ? "/review/demo-picture" : `/api/programs/${encodeURIComponent(program)}/submissions/${w.id}/pictures`;

  return (
    <DeskState key={`${w.id}-${w.round}`} w={w} desk={desk}>
      <div className="dk rv-page-full">
        <TopRow w={w} show={show} />
        <Split>
          <div className="dk-main" role="region" aria-label="Project and evidence" tabIndex={0}>
            <Head w={w} names={desk.names} />
            <Callouts w={w} names={desk.names} />
            <div className="dk-sheet">
              <section className="dk-section">
                {w.description ? <p className="dk-words">{w.description}</p> : <p className="hc-muted">No description.</p>}
                <Links />
              </section>
              <Checks w={w} />
            </div>
            <Tabs label="Evidence" className="dk-sheet dk-proof" tabs={[
              { id: "time", label: "Time", content: <TimeTab /> },
              { id: "commits", label: "Commits", count: w.commits.length + w.commits_more, content: <CommitsTab w={w} /> },
              { id: "repo", label: "Repository", content: <RepoTab w={w} /> },
              { id: "pictures", label: "Pictures", count: w.proof.requests.length, content: <PicturesTab src={pictures} /> },
              { id: "others", label: "Other submissions", count: w.others.length, content: <OthersTab w={w} /> },
              { id: "history", label: "History", content: <HistoryTab w={w} names={desk.names} /> },
            ]} />
          </div>
          <aside className="dk-panel" aria-label="Decision panel">
            <Tabs label="Decision panel" className="dk-side" tabs={[
              { id: "review", label: "Review", content: <ReviewPanel show={show} /> },
              { id: "actions", label: "Actions", content: <ActionsTab /> },
              { id: "overview", label: "Overview", content: <OverviewTab w={w} /> },
              { id: "notes", label: "Notes", count: w.notes.length, content: <NotesTab /> },
            ]} />
          </aside>
        </Split>
      </div>
      <Heartbeat />
      <DeskKeys />
    </DeskState>
  );
}
