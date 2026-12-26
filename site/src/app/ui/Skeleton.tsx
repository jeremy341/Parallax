// What a page looks like before its data arrives: its big card, a day strip and two lists, in plain blocks.
export function Skeleton({ className = "" }: { className?: string }) {
  return <div aria-hidden="true" className={`ui-skeleton ${className}`} />;
}

export function PageSkeleton() {
  return (
    <div className="grid gap-3">
      <p className="sr-only" role="status">Loading</p>
      <Skeleton className="h-[34px] w-40 !rounded-[10px]" />
      <Skeleton className="h-[180px]" />
      <Skeleton className="h-[160px]" />
      <div className="two-up">
        <Skeleton className="h-[200px]" />
        <Skeleton className="h-[200px]" />
      </div>
    </div>
  );
}
