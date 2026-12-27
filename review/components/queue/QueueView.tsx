// One list of submissions: filters, table and pages. Every queue tab is this with another `show`.
import Link from "next/link";
import { count } from "@/lib/format";
import { NAV, programHref } from "@/lib/nav";
import { NEEDS_INFO, rowInfo, type RowInfo } from "@/lib/queueInfo";
import { normalize } from "@/lib/desk/normalize";
import { parseQueueQuery, queueHref, type Search } from "@/lib/queue";
import { getApi } from "@/lib/server";
import { ApiError } from "@/lib/api";
import type { Desk, Show } from "@/lib/types";
import { Callout, Card, Count } from "../ui";
import { LiveRefresh } from "./LiveRefresh";
import { QueueFilters } from "./QueueFilters";
import { QueuePagination } from "./QueuePagination";
import { QueueTable } from "./QueueTable";
import { ReviewNext } from "./ReviewNext";

const EMPTY: Record<Show, string> = {
  waiting: "Queue's clear. Nothing is waiting.",
  mine: "You are not holding any right now.",
  done: "Nothing has been reviewed yet.",
  second_look: "Nothing needs a second look.",
  appeal: "No open appeals.",
  ban_proposed: "No ban proposals.",
  fraud: "Nothing to check for fraud.",
};

export async function QueueView({ desk, show, search }: { desk: Desk; show: Show; search: Search }) {
  const query = parseQueueQuery(search);
  const page = NAV.find((item) => item.show === (show === "mine" ? "waiting" : show))!;
  const path = programHref(desk.slug, page.path);
  const kept = { ...query, show: show === "mine" ? "mine" : undefined };

  let queue;
  try {
    queue = await (await getApi()).queue(desk.slug, { ...query, show });
  } catch (error) {
    if (!(error instanceof ApiError) || error.status !== 403) throw error;
    return <Callout tone="warning">{error.message}</Callout>;
  }

  const info: Record<number, RowInfo> = {};
  if (NEEDS_INFO.includes(show)) {
    const api = await getApi();
    await Promise.all(queue.rows.map(async (row) => {
      // A row that cannot be read keeps its empty cells.
      const found = await api.submission(desk.slug, row.id, show).catch(() => null);
      if (found) info[row.id] = rowInfo(normalize(found), show);
    }));
  }

  const filtered = Boolean(query.q || query.flag || query.from || query.to);
  const { review, final } = desk.you.can;
  const takes = show === "second_look" ? final : show === "waiting" || show === "mine" || show === "appeal" ? review : false;
  const unread = review && desk.guidelines.read < desk.guidelines.version;

  return (
    <div className="flex flex-col gap-4">
      {unread && (
        <Callout tone="warning">
          Read the <Link className="hc-link" href={programHref(desk.slug, "guidelines")}>guidelines</Link> before you review.
        </Callout>
      )}
      <Card flush>
        <div className="hc-toolbar">
          {(show === "waiting" || show === "mine") && (
            <nav className="rv-segmented" aria-label="Which submissions">
              <Link href={path} aria-current={show === "waiting" ? "page" : undefined}>Waiting</Link>
              <Link href={`${path}?show=mine`} aria-current={show === "mine" ? "page" : undefined}>
                Yours {(desk.counts.mine ?? 0) > 0 && <Count n={desk.counts.mine!} />}
              </Link>
            </nav>
          )}
          <QueueFilters path={path} query={query} show={kept.show} />
          <div className="ml-auto flex flex-wrap items-center gap-3">
            <span className="hc-muted text-sm">{count(queue.total)} {queue.total === 1 ? "submission" : "submissions"}</span>
            <LiveRefresh />
            {takes && <ReviewNext slug={desk.slug} csrf={desk.csrf} show={show === "mine" ? "waiting" : show} />}
          </div>
        </div>
        <QueueTable slug={desk.slug} show={show} rows={queue.rows} info={info} names={desk.names} now={Date.now()} empty={filtered ? "No submissions match." : EMPTY[show]} />
      </Card>
      <QueuePagination path={path} query={kept} total={queue.total} page={queue.page} size={queue.size} link={(n) => queueHref(path, { ...kept, page: n })} />
    </div>
  );
}
