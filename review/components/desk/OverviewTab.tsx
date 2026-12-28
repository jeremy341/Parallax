// Where it is on its way, and who sent it.
import { date, hours } from "@/lib/format";
import { dayLabel } from "@/lib/desk/time";
import type { Workspace } from "@/lib/types";
import { Facts } from "./parts";

function steps(w: Workspace): [string, "done" | "now" | "later"][] {
  const decided = ["approved", "rejected", "changes"].includes(w.status);
  // A decided one only shows a second look when there is a sign of it.
  const second = w.status === "second_look" || !!w.sent_back || (w.second_look && w.status === "waiting");
  const list: [string, "done" | "now" | "later"][] = [["Sent in", "done"]];
  if (w.status === "withdrawn") return [...list, ["Taken back", "now"]];
  list.push(["First pass", w.status === "waiting" ? "now" : "done"]);
  if (w.status === "ban_proposed") list.push(["Ban decision", "now"]);
  if (second) list.push(["Second look", w.status === "second_look" ? "now" : "later"]);
  list.push(["Decided", decided ? "done" : "later"]);
  if (w.appeal) list.push(["Appeal", "now"]);
  return list;
}

export function OverviewTab({ w }: { w: Workspace }) {
  return (
    <div className="flex flex-col gap-5">
      <ol className="dk-steps">
        {steps(w).map(([label, state]) => (
          <li key={label} data-state={state} aria-current={state === "now" ? "step" : undefined}>{label}</li>
        ))}
      </ol>
      <Facts rows={[
        ["Sent", date(w.submitted_ms)],
        ["Last change", date(w.updated_ms)],
        ["Round", String(w.round)],
        ["Work dates", `${dayLabel(w.from)} to ${dayLabel(w.to)}`],
        ["Approved", w.approved_secs === null ? null : hours(w.approved_secs)],
        ["Their id in the program", w.external_id],
        ["Projects", w.projects.join(", ")],
      ]} />
      <div>
        <h3 className="hc-heading mb-1">Participant</h3>
        <Facts rows={[
          ["Name", w.person.name],
          ["Username", `@${w.person.username}`],
          ["Time zone", w.person.timezone],
          ["Using Parallax since", w.person.joined_ms ? date(w.person.joined_ms) : null],
          ["Computers", w.person.computers === null || w.person.computers === undefined ? null : String(w.person.computers)],
        ]} />
      </div>
    </div>
  );
}
