// A project's counted time cut by commit and by branch. Only for its owner. Neither adds time.
import { useState } from "react";
import { useLoad } from "./api";
import { duration, shortDate, unixDate } from "./format";
import { branchRows, commitUrl, type ProjectBranches, type ProjectCommits } from "./project-time";
import { sampleBranches, sampleCommits } from "./sample";
import { Button } from "./ui/Button";
import { SeriesList } from "./ui/calm";
import { DataTable } from "./ui/DataTable";
import { EmptyState } from "./ui/EmptyState";
import { Widget } from "./ui/Widget";

const loading = <div className="ui-skeleton h-24 !bg-card-2" aria-label="Loading" aria-busy="true" />;
const FIRST = 10;

export function CommitTime({ name, repo }: { name: string; repo: string | null }) {
  const load = useLoad<ProjectCommits>(`/api/app/project/commits?name=${encodeURIComponent(name)}`, sampleCommits);
  const [all, setAll] = useState(false);
  const data = load.state === "ready" ? load.data : undefined;
  return (
    <Widget title="Time per commit" meta="Counted time on this project since the commit before, and at most the week before the commit. Commits add no time.">
      {load.state === "loading" ? loading : !data ? <p className="ui-caption" role="alert">Couldn't load the commits.</p> : data.commits.length === 0 ? (
        <EmptyState title="No commits have been recorded for this project yet" />
      ) : (
        <>
          {data.since_last_commit_s !== null && <p className="mb-2">{duration(data.since_last_commit_s)} counted since the newest commit.</p>}
          <DataTable caption="Counted time before each commit" dense stack>
            <thead>
              <tr><th scope="col">Commit</th><th scope="col">Date</th><th scope="col" className="num">Counted</th><th scope="col" className="num">Files</th><th scope="col" className="num">Added</th><th scope="col" className="num">Removed</th></tr>
            </thead>
            <tbody>
              {data.commits.slice(0, all ? undefined : FIRST).map((c) => {
                const url = commitUrl(repo, c.sha);
                const short = c.sha.slice(0, 7);
                return (
                  <tr key={c.sha}>
                    <th scope="row" className="whitespace-nowrap font-mono text-[13px]">
                      {url ? <a className="underline underline-offset-4" href={url} rel="noreferrer noopener" target="_blank">{short}</a> : short}
                    </th>
                    <td className="whitespace-nowrap text-dim" data-label="Date">{unixDate(c.at)}</td>
                    <td className="num" data-label="Counted">{duration(c.counted_s)}</td>
                    <td className="num" data-label="Files">{c.files.toLocaleString("en-US")}</td>
                    <td className="num" data-label="Added">+{c.added}</td>
                    <td className="num" data-label="Removed">-{c.removed}</td>
                  </tr>
                );
              })}
            </tbody>
          </DataTable>
          {data.commits.length > FIRST && <Button size="sm" className="mt-2" onClick={() => setAll(!all)}>{all ? "Show fewer" : `Show ${data.commits.length} commits`}</Button>}
          {all && data.more && <p className="ui-caption mt-2">Older commits are not listed.</p>}
        </>
      )}
    </Widget>
  );
}

export function BranchTime({ name }: { name: string }) {
  const load = useLoad<ProjectBranches>(`/api/app/project/branches?name=${encodeURIComponent(name)}`, sampleBranches);
  const data = load.state === "ready" ? load.data : undefined;
  return (
    <Widget title="Time per branch" meta={data ? `Counted time, ${shortDate(data.from)} to ${shortDate(data.to)}.` : "Counted time, the last 30 days."}>
      {load.state === "loading" ? loading : !data ? <p className="ui-caption" role="alert">Couldn't load the branches.</p> : (
        <>
          <SeriesList share rows={branchRows(data)} empty="No counted time in the last 30 days." />
          <p className="ui-caption mt-2">Only editor plugins say which branch is open. Time without one includes all AI-agent work done without an editor.</p>
        </>
      )}
    </Widget>
  );
}
