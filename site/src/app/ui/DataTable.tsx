// The dashboard's table: numbers right-aligned (class "num"), row hover, and a sortable column heading.
import type { ReactNode } from "react";

/** `stack`: on a phone each row is a block and each cell is named by its `data-label`, so nothing is cut off. */
export function DataTable({ caption, dense, stack, children }: { caption: string; dense?: boolean; stack?: boolean; children: ReactNode }) {
  return (
    <div className="ui-table-wrap ui-scroll" role="region" aria-label={`${caption}, scrollable`} tabIndex={0}>
      <table className={`ui-table ${dense ? "ui-table-dense" : ""}${stack ? " ui-table-stack" : ""}`}>
        <caption className="sr-only">{caption}</caption>
        {children}
      </table>
    </div>
  );
}

/** `dir` undefined: the table is not sorted by this column. */
export function SortHeader({ label, dir, onSort }: { label: string; dir: "asc" | "desc" | undefined; onSort: () => void }) {
  return (
    <th scope="col" className="num" aria-sort={dir === "asc" ? "ascending" : dir === "desc" ? "descending" : "none"}>
      <button type="button" className="ui-sort" onClick={onSort}>
        {label}
        <span aria-hidden="true" className="inline-block w-2">{dir === "asc" ? "↑" : dir === "desc" ? "↓" : ""}</span>
      </button>
    </th>
  );
}
