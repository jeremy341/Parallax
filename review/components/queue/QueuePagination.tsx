// Adapted from loadout's QueuePagination; see NOTICE.md.
import Form from "next/form";
import { count } from "@/lib/format";
import { PAGE_SIZES } from "@/lib/queue";
import { Pagination } from "../ui";
import { AutoSelect } from "./AutoSelect";

interface Props {
  path: string;
  query: object;
  total: number;
  page: number;
  size: number;
  link: (page: number) => string;
}

export function QueuePagination({ path, query, total, page, size, link }: Props) {
  if (!total) return null;
  const pages = Math.max(1, Math.ceil(total / size));
  return (
    <div className="flex flex-wrap items-center justify-between gap-3">
      <p className="hc-muted text-sm">Showing {count((page - 1) * size + 1)} to {count(Math.min(page * size, total))} of {count(total)}</p>
      {total > PAGE_SIZES[0] && (
        <Form action={path} className="flex items-center gap-2">
          {Object.entries(query).map(([key, value]) => value && key !== "size" && key !== "page" ? <input key={key} type="hidden" name={key} value={String(value)} /> : null)}
          <label className="hc-check hc-muted text-sm">
            Rows per page
            <AutoSelect key={size} name="size" defaultValue={size}>
              {PAGE_SIZES.map((option) => <option key={option}>{option}</option>)}
            </AutoSelect>
          </label>
        </Form>
      )}
      <Pagination page={page} pages={pages} hrefFor={link} />
    </div>
  );
}
