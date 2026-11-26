// The tooltip body the charts share.
import { duration } from "../../app/format";

export function Tip({ title, rows }: { title: string; rows: { name: string; colour: string; minutes: number }[] }) {
  return (
    <div className="grid min-w-[180px] gap-[5px] px-3 py-2.5 text-[12px] text-ink">
      <p className="text-subtle">{title}</p>
      {rows.map((row) => (
        <span key={row.name} className="flex items-center gap-[7px]">
          <i className="size-2 flex-none rounded-[3px]" style={{ background: row.colour }} />
          {row.name}
          <b className="ml-auto pl-3 tabular-nums">{duration(row.minutes * 60)}</b>
        </span>
      ))}
    </div>
  );
}
