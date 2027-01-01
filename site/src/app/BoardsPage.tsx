// Friend boards: the list, one board, and the page an invite link opens. A board shows each member's name, counted time
// and streak, and nothing else.
import { useState, type FormEvent, type ReactNode } from "react";
import { BOARD_PERIODS, periodFrom, ranked, type Board, type BoardList, type Invite } from "./boards";
import { boardsHref, isDemo, useLoad, useLocation, useMe } from "./api";
import { duration } from "./format";
import LeaderboardTabs from "./LeaderboardTabs";
import { profileName } from "./profileDisplay";
import { change, said } from "./own";
import { sampleBoard, sampleBoards, sampleInvite } from "./sample";
import { Gate, goTo, navigateWithinApp, Shell } from "./Shell";
import { Button, buttonClass } from "./ui/Button";
import { PageHead } from "./ui/calm";
import { DataTable } from "./ui/DataTable";
import { EmptyState } from "./ui/EmptyState";
import { Widget } from "./ui/Widget";

const SHOWN = "Members see your username, display name, counted time (today, last 7 days, this month) and streak.";
const NOT_SHOWN = "They don't see your projects, languages or times of day.";

/** Sends one change with the page's CSRF token, and keeps what the server said when it refused. */
function useSend() {
  const me = useMe(!isDemo());
  const csrf = me.state === "ready" ? me.data.csrf : "";
  const [problem, setProblem] = useState("");
  const [pending, setPending] = useState(false);
  async function send<T>(path: string, body: object): Promise<T | undefined> {
    setProblem("");
    setPending(true);
    try {
      return await change<T>(`/api/app/boards${path}`, { ...body, csrf });
    } catch (error) {
      setProblem(said(error));
    } finally {
      setPending(false);
    }
  }
  return { send, pending, ready: Boolean(csrf) || isDemo(), problem: problem && <p className="ui-caption mt-2" role="alert">{problem}</p> };
}

export default function BoardsPage() {
  const location = useLocation();
  const params = new URL(location, "http://parallax.local").searchParams;
  const invite = params.get("invite");
  const board = params.get("board");
  return (
    <Shell>
      <div className="grid min-w-0 gap-3">
        <LeaderboardTabs current="friends" />
        {invite !== null ? <InvitePage key={invite} code={invite} />
          : board !== null ? <BoardPage key={board} id={Number(board) || 0} />
          : <ListPage />}
      </div>
    </Shell>
  );
}

function ListPage() {
  const location = useLocation();
  const load = useLoad<BoardList>("/api/app/boards", sampleBoards);
  const { send, pending, ready, problem } = useSend();

  async function make(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const name = String(new FormData(event.currentTarget).get("name") ?? "");
    const made = await send<{ id: number }>("", { name });
    if (made) goTo(boardsHref(`board=${made.id}`, location));
  }

  return (
    <>
      <PageHead title="Friend boards">Compare counted time with people you invite. A private profile can be on one.</PageHead>
      <Gate load={load}>
        {(data) => {
          const made = data.boards.filter((b) => b.owner).length;
          const full = made >= data.max_made || data.boards.length >= data.max_joined;
          return (
            <>
              <Widget title="Your boards">
                {data.boards.length === 0 ? (
                  <EmptyState title="No boards yet" text="Make one and send its link to friends, or open a link a friend sent you." />
                ) : (
                  <ul className="board-list">
                    {data.boards.map((b) => (
                      <li key={b.id}>
                        <a href={boardsHref(`board=${b.id}`, location)} onClick={navigateWithinApp}>
                          <b>{b.name}</b>
                          <span className="ui-caption">{b.members === 1 ? "1 member" : `${b.members} members`} · {b.owner ? "made by you" : `made by ${b.owner_username}`}</span>
                        </a>
                      </li>
                    ))}
                  </ul>
                )}
              </Widget>
              <Widget title="Make a board" meta={`Up to ${data.max_members} members. ${SHOWN}`}>
                {full ? <p className="text-dim">You can make {data.max_made} boards and be on {data.max_joined}. Leave or delete one to make another.</p> : (
                  <form className="flex flex-wrap items-end gap-2" onSubmit={(e) => void make(e)}>
                    <label className="grid min-w-0 gap-1">
                      <span className="ui-caption">Name</span>
                      <input name="name" required maxLength={64} className="ui-control w-64 max-w-full" />
                    </label>
                    <Button type="submit" variant="primary" disabled={pending || !ready}>Make board</Button>
                  </form>
                )}
                {problem}
              </Widget>
            </>
          );
        }}
      </Gate>
    </>
  );
}

function Missing({ title, text }: { title: string; text: string }) {
  const location = useLocation();
  return (
    <section className="ui-widget problem">
      <h1 className="ui-page-title">{title}</h1>
      <p className="problem-line">{text}</p>
      <div className="problem-actions"><a className={buttonClass()} href={boardsHref("", location)} onClick={navigateWithinApp}>Your boards</a></div>
    </section>
  );
}

function InvitePage({ code }: { code: string }) {
  const location = useLocation();
  const load = useLoad<Invite>(`/api/app/boards/invite?code=${encodeURIComponent(code)}`, sampleInvite);
  const { send, pending, ready, problem } = useSend();

  async function join() {
    const done = await send<{ id: number }>("/join", { code });
    if (done) goTo(boardsHref(`board=${done.id}`, location));
  }

  if (load.state === "missing") return <Missing title="This invite doesn't work" text="Ask whoever sent it for a new link." />;
  return (
    <Gate load={load}>
      {(invite) => (
        <>
          <PageHead title={`Join ${invite.name}`} line="Invite">
            Made by {profileName(invite.owner)} (@{invite.owner.username}). {invite.members === 1 ? "1 member" : `${invite.members} members`}.
          </PageHead>
          <Widget title="What members see">
            <div className="grid justify-items-start gap-2">
              <p>{SHOWN}</p>
              <p className="text-dim">{NOT_SHOWN} You see the same about them, and you can leave at any time.</p>
              {invite.joined && invite.id !== null ? (
                <a className={buttonClass("primary")} href={boardsHref(`board=${invite.id}`, location)} onClick={navigateWithinApp}>You're on it. Open the board</a>
              ) : invite.full ? (
                <p role="status">This board is full ({invite.max_members} members).</p>
              ) : (
                <Button variant="primary" disabled={pending || !ready} onClick={() => void join()}>Join board</Button>
              )}
              {problem}
            </div>
          </Widget>
        </>
      )}
    </Gate>
  );
}

function BoardPage({ id }: { id: number }) {
  const location = useLocation();
  const params = new URL(location, "http://parallax.local").searchParams;
  const period = periodFrom(params.get("period"));
  const [revision, setRevision] = useState(0);
  const load = useLoad<Board>(`/api/app/boards/board?id=${id}`, () => sampleBoard(id), true, revision);
  const { send, pending, ready, problem } = useSend();
  const [removed, setRemoved] = useState("");
  const periodHref = (value: string) => boardsHref(`board=${id}&period=${value}`, location);

  async function leave() {
    if (await send("/leave", { id })) goTo(boardsHref("", location));
  }
  async function remove(username: string) {
    if (!(await send("/remove", { id, username }))) return;
    setRemoved(username);
    setRevision((n) => n + 1);
  }

  if (load.state === "missing") return <Missing title="No such board" text="It was deleted, or you are no longer on it." />;
  return (
    <Gate load={load}>
      {(board) => (
        <>
          <PageHead title={board.name} line={board.members.length === 1 ? "1 member" : `${board.members.length} members`} actions={
            <nav className="ui-segmented" aria-label="Period">
              {BOARD_PERIODS.map(([value, label]) => (
                <a key={value} className="ui-segment" aria-current={value === period ? "page" : undefined} href={periodHref(value)} onClick={navigateWithinApp}>{label}</a>
              ))}
            </nav>
          }>Counted time, by UTC dates. Agent runtime is not added.</PageHead>
          <Widget title="Standings">
            {removed && (
              <p className="ui-caption mb-2" role="status">
                Removed {removed}. The invite link still works for them; renew it below to stop that.
              </p>
            )}
            <DataTable caption={`${board.name}: ${BOARD_PERIODS.find(([v]) => v === period)![1].toLowerCase()}`}>
              <thead>
                <tr>
                  <th scope="col">Rank</th><th scope="col">Member</th><th scope="col" className="num">Counted time</th><th scope="col" className="num">Streak</th>
                </tr>
              </thead>
              <tbody>
                {ranked(board.members, period).map(({ member, rank, seconds }) => (
                  <tr key={member.username}>
                    <td className="tabular-nums text-dim">{rank}</td>
                    <th scope="row">
                      {profileName(member)}
                      {(member.me || member.owner) && <small className="ui-caption block font-normal">{[member.me && "You", member.owner && "Made the board"].filter(Boolean).join(" · ")}</small>}
                      {board.owner && !member.me && (
                        <span className="-ml-2 block"><Confirm label="Remove" name={`Remove ${member.username}`} ask="Remove?" disabled={pending || !ready} run={() => void remove(member.username)} /></span>
                      )}
                    </th>
                    <td className="num">{duration(seconds)}</td>
                    <td className="num text-dim">{member.streak_days ? `${member.streak_days}d` : "–"}</td>
                  </tr>
                ))}
              </tbody>
            </DataTable>
            {problem}
          </Widget>
          {board.owner && board.code ? (
            <Manage board={board} code={board.code} changed={() => setRevision((n) => n + 1)} />
          ) : (
            <Widget title="Your membership" meta={SHOWN}>
              <Confirm label="Leave board" ask="Leave this board?" disabled={pending || !ready} run={() => void leave()} />
            </Widget>
          )}
        </>
      )}
    </Gate>
  );
}

/** A button that asks once more, in place. */
function Confirm({ label, name, ask, disabled, run }: { label: ReactNode; name?: string; ask: string; disabled?: boolean; run: () => void }) {
  const [asking, setAsking] = useState(false);
  if (!asking) return <Button size="sm" variant="ghost" aria-label={name} disabled={disabled} onClick={() => setAsking(true)}>{label}</Button>;
  return (
    <span className="inline-flex flex-wrap items-center justify-end gap-1" role="group" aria-label={name ?? ask}>
      <span className="ui-caption">{ask}</span>
      <Button size="sm" variant="primary" autoFocus disabled={disabled} onClick={() => { setAsking(false); run(); }}>Yes</Button>
      <Button size="sm" variant="ghost" onClick={() => setAsking(false)}>No</Button>
    </span>
  );
}

function Manage({ board, code, changed }: { board: Board; code: string; changed: () => void }) {
  const location = useLocation();
  const { send, pending, ready, problem } = useSend();
  const [note, setNote] = useState("");
  const link = `${typeof window === "undefined" ? "" : window.location.origin}/app/boards/?invite=${encodeURIComponent(code)}`;

  async function copy() {
    try {
      await navigator.clipboard.writeText(link);
      setNote("Link copied.");
    } catch {
      setNote("Couldn't copy. Select the link and copy it yourself.");
    }
  }
  async function renew() {
    setNote("");
    if (!(await send("/renew", { id: board.id }))) return;
    setNote("New link made. The old one no longer works.");
    changed();
  }
  async function rename(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setNote("");
    if (!(await send("/rename", { id: board.id, name: String(new FormData(event.currentTarget).get("name") ?? "") }))) return;
    setNote("Renamed.");
    changed();
  }
  async function destroy() {
    if (await send("/delete", { id: board.id })) goTo(boardsHref("", location));
  }

  return (
    <div className="two-up">
      <Widget title="Invite link" meta="Anyone signed in who has this link can join. Send it only to people you want on the board.">
        <label className="grid gap-1">
          <span className="sr-only">Invite link</span>
          <input readOnly value={link} className="ui-control w-full" onFocus={(e) => e.currentTarget.select()} />
        </label>
        <div className="mt-2 flex flex-wrap gap-2">
          <Button variant="primary" onClick={() => void copy()}>Copy link</Button>
          <Confirm label="Renew link" ask="Stop the old link?" disabled={pending || !ready} run={() => void renew()} />
        </div>
        <p className="ui-caption mt-2" role="status">{note}</p>
      </Widget>
      <Widget title="Manage board">
        <form className="flex flex-wrap items-end gap-2" onSubmit={(e) => void rename(e)}>
          <label className="grid min-w-0 gap-1">
            <span className="ui-caption">Name</span>
            <input key={board.name} name="name" required maxLength={64} defaultValue={board.name} className="ui-control w-56 max-w-full" />
          </label>
          <Button type="submit" disabled={pending || !ready}>Rename</Button>
        </form>
        <div className="mt-3"><Confirm label="Delete board" ask="Delete it for everyone?" disabled={pending || !ready} run={() => void destroy()} /></div>
        {problem}
      </Widget>
    </div>
  );
}
