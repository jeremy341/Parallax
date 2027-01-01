// A project's counted time before each commit and by branch: GET /api/app/project/commits and .../branches.

export interface ProjectCommits {
  name: string;
  commits: { sha: string; at: number; files: number; added: number; removed: number; counted_s: number }[];
  since_last_commit_s: number | null;
  more: boolean;
}

export interface ProjectBranches {
  from: string;
  to: string;
  counted_s: number;
  branches: { branch: string; counted_s: number }[];
  other_branches_s: number;
  no_branch_s: number;
}

/** The commit on GitHub, when that is where the project's repository is. */
export const commitUrl = (repo: string | null | undefined, sha: string) =>
  repo?.startsWith("https://github.com/") ? `${repo.replace(/\/+$/, "")}/commit/${sha}` : null;

/** The rows of the branch card: the branches, any beyond the server's fifty, then the time without one. */
export function branchRows(data: ProjectBranches): { key: string; label: string; value: number }[] {
  const rows = data.branches.map((b) => ({ key: `b:${b.branch}`, label: b.branch, value: b.counted_s }));
  if (data.other_branches_s >= 1) rows.push({ key: "other", label: "Other branches", value: data.other_branches_s });
  if (data.no_branch_s >= 1) rows.push({ key: "none", label: "No branch reported", value: data.no_branch_s });
  return rows;
}
