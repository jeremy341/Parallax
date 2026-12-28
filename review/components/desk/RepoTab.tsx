// What GitHub said about the repositories when it was asked.
import { date } from "@/lib/format";
import type { Workspace } from "@/lib/types";
import { Callout, ExternalLink } from "../ui";
import { Facts } from "./parts";

const STATE = {
  waiting: "GitHub has not been asked yet. It takes a minute or two.",
  off: "GitHub checks are turned off on this server.",
  failed: "GitHub could not be reached. Run the checks again later.",
  done: "",
};

export function RepoTab({ w }: { w: Workspace }) {
  const { state, repos } = w.github;
  return (
    <div className="flex flex-col gap-4">
      {STATE[state] && <Callout>{STATE[state]}</Callout>}
      {state === "done" && !repos.length && <p className="hc-muted text-sm">No repository was looked up.</p>}
      {repos.map((repo) => (
        <div key={repo.url} className="flex flex-col gap-2">
          <p className="break-all"><ExternalLink href={repo.url}>{repo.url}</ExternalLink></p>
          {repo.error ? <Callout tone="warning">{repo.error}</Callout> : (
            <Facts rows={[
              ["Made", repo.created_ms ? date(repo.created_ms) : null],
              ["Fork of", repo.fork_of],
              ["README", repo.readme === null ? "Not known" : repo.readme ? "There is one" : "Missing"],
              ["Commits that match", String(repo.matched)],
              ["Differ", String(repo.differ)],
              ["Missing on GitHub", String(repo.missing)],
              ["Not seen on their computers", String(repo.unseen)],
            ]} />
          )}
          {!repo.error && repo.readme && <p className="hc-muted text-sm">Read the README on GitHub: <ExternalLink href={`${repo.url.replace(/\/+$/, "")}#readme`}>open it</ExternalLink>.</p>}
        </div>
      ))}
    </div>
  );
}
