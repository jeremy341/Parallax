// Search, sort, flags and dates, kept in the address. Adapted from loadout's QueueFilters; see NOTICE.md.
import Form from "next/form";
import type { QueueQuery } from "@/lib/types";
import { Button } from "../ui";
import { AutoSelect } from "./AutoSelect";

export function QueueFilters({ path, query, show }: { path: string; query: QueueQuery; show?: string }) {
  return (
    <Form key={JSON.stringify([query, show])} action={path} className="flex min-w-0 flex-wrap items-center gap-2 max-sm:w-full">
      {show && <input type="hidden" name="show" value={show} />}
      {query.size !== 15 && <input type="hidden" name="size" value={query.size} />}
      <input className="hc-input w-44 max-sm:min-w-40 max-sm:flex-1" type="search" name="q" defaultValue={query.q} aria-label="Search submissions" placeholder="Title or name" />
      <Button type="submit" variant="outline" small>Search</Button>
      <AutoSelect name="sort" defaultValue={query.sort ?? ""} aria-label="Sort">
        <option value="">Usual order</option>
        <option value="oldest">Oldest first</option>
        <option value="newest">Newest first</option>
        <option value="hours">Most hours</option>
      </AutoSelect>
      <AutoSelect name="flag" defaultValue={query.flag ?? ""} aria-label="Flags">
        <option value="">All</option>
        <option value="notice">Flagged</option>
        <option value="fraud">Fraud</option>
        <option value="held">On hold</option>
      </AutoSelect>
      <details className="relative" open={Boolean(query.from || query.to)}>
        <summary className="hc-btn hc-btn-outline hc-btn-sm list-none">Dates</summary>
        <div className="mt-2 flex flex-wrap items-center gap-2">
          <label className="hc-check">From <input className="hc-input" type="date" name="from" defaultValue={query.from} /></label>
          <label className="hc-check">To <input className="hc-input" type="date" name="to" defaultValue={query.to} /></label>
          <Button type="submit" variant="outline" small>Apply</Button>
        </div>
      </details>
    </Form>
  );
}
