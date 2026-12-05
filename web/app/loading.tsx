export default function Loading() {
  return (
    <div className="space-y-4 py-6">
      <div className="h-7 w-64 animate-pulse rounded-md bg-muted/70" />
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-5">
        {Array.from({ length: 5 }).map((_, i) => (
          <div key={i} className="h-24 animate-pulse rounded-lg border border-border bg-card/70" />
        ))}
      </div>
      <div className="h-80 animate-pulse rounded-lg border border-border bg-card/60" />
    </div>
  );
}
