export default function Loading() {
  return (
    <div className="space-y-8" aria-busy="true" aria-label="Laddar">
      <div className="h-4 w-40 animate-pulse rounded-full bg-muted" />
      <div className="h-12 w-full max-w-xl animate-pulse rounded-2xl bg-muted" />
      <div className="h-5 w-full max-w-2xl animate-pulse rounded-full bg-muted" />
      <div className="grid grid-cols-2 gap-6 pt-6 lg:grid-cols-4">
        {Array.from({ length: 4 }).map((_, i) => (
          <div key={i} className="h-20 animate-pulse rounded-2xl bg-muted" />
        ))}
      </div>
    </div>
  );
}
