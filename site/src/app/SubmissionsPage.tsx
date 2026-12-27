import { isDemo, useLocation, useMe } from "./api";
import { Gate, Shell } from "./Shell";
import { useGet } from "./submit/api";
import { SubmissionDetail } from "./submit/SubmissionDetail";
import { SubmissionForm } from "./submit/SubmissionForm";
import { AppLink, appHref, Empty, Loaded, StatusChip } from "./submit/parts";
import { date } from "./submit/time";
import type { SubmissionsHome } from "./submit/types";
import { duration } from "./format";
import { buttonClass } from "./ui/Button";
import { PageHead } from "./ui/calm";
import "./submit/review-flow.css";

const root = "/app/submissions/";

export default function SubmissionsPage() {
  const account = useMe();
  const location = useLocation(root);
  const query = new URL(location, "http://parallax.local").searchParams;
  const id = Number(query.get("id")) || null;
  const creating = query.has("new");
  return (
    <Shell submissionsPage account={account}>
      <Gate load={account}>{({ user, csrf }) => {
        const session = { csrf, account: user.username, timezone: user.timezone, location };
        return (
          <div className="rf-page">
            {id !== null ? <SubmissionDetail key={`${id}${isDemo(location)}`} id={id} editing={query.has("edit")} {...session} />
              : creating ? <SubmissionForm {...session} />
              : <List {...session} />}
          </div>
        );
      }}</Gate>
    </Shell>
  );
}

function List({ location, timezone }: { location: string; timezone: string }) {
  const [load, reload] = useGet<SubmissionsHome>("/api/app/submissions");
  const newHref = appHref(root, location, { new: 1 });
  return <Loaded load={load} retry={reload} back={appHref("/app/", location)}>{(home) => {
    const open = home.enabled && home.programs.length > 0;
    return <>
      <PageHead title="Submissions" actions={open && home.submissions.length > 0 ? <AppLink className={buttonClass("primary")} href={newHref}>New submission</AppLink> : undefined}>
        Send a project to a program. A person reviews it and tells you what they decided.
      </PageHead>
      {!open && <Empty title="No program is open" text="There is nothing to send a project to right now. When a program opens, you can submit here." />}
      {home.submissions.length > 0 ? (
        <ul className="rf-list">
          {home.submissions.map((s) => (
            <li key={s.id}>
              <AppLink className="rf-item" href={appHref(root, location, { id: s.id })}>
                <span className="rf-item-main">
                  <strong>{s.title}</strong>
                  <span className="ui-caption">{s.program.name} · updated {date(s.updated_ms, timezone)}</span>
                </span>
                <span className="rf-item-time">
                  <b>{duration(s.approved_secs ?? s.claimed_secs)}</b>
                  <span className="ui-caption">{s.approved_secs === null ? "claimed" : `approved of ${duration(s.claimed_secs)}`}</span>
                </span>
                <StatusChip status={s.status} />
              </AppLink>
            </li>
          ))}
        </ul>
      ) : open && (
        <Empty title="Nothing sent yet" text="Choose your projects and dates, add a repository and a demo, and send it for review.">
          <AppLink className={buttonClass("primary")} href={newHref}>New submission</AppLink>
        </Empty>
      )}
      <p className="ui-caption"><a className="ui-link" href="/docs/submissions/">How review works</a></p>
    </>;
  }}</Loaded>;
}
