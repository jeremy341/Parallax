import { DitherEdge } from "./dither";

export function EmptyState({ title, text }: { title: string; text?: string }) {
  return (
    <div className="ui-empty">
      <DitherEdge rows={6} fill="var(--accent)" flip />
      <p className="ui-label">{title}</p>
      {text && <p className="ui-caption mx-auto mt-1 max-w-[46ch]">{text}</p>}
    </div>
  );
}
