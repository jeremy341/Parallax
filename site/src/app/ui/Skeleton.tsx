// What a page looks like before its data arrives: a title, a row of tiles, a chart and a table.
export function Skeleton({ className = "" }: { className?: string }) {
  return <div aria-hidden="true" className={`ui-skeleton ${className}`} />;
}

export function PageSkeleton() {
  return (
    <div className="grid gap-3">
      <p className="sr-only" role="status">Loading</p>
      <Skeleton className="h-[22px] w-44" />
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        {[0, 1, 2, 3].map((i) => <Skeleton key={i} className="h-[86px]" />)}
      </div>
      <Skeleton className="h-[320px] !rounded-[22px]" />
      <Skeleton className="h-[200px] !rounded-[22px]" />
    </div>
  );
}
