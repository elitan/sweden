export default function NotFound() {
  return (
    <div className="mx-auto max-w-lg rounded-lg border border-border bg-card p-6">
      <p className="font-mono-nums text-xs text-muted-foreground">404</p>
      <h1 className="mt-1 text-base font-semibold text-foreground">Sidan hittades inte</h1>
      <p className="mt-2 text-sm text-muted-foreground">
        Resursen du sökte finns inte i den synkroniserade databasen eller har en annan adress.
      </p>
      <div className="mt-4 flex items-center gap-4 text-xs">
        <a href="/" className="font-medium text-sky-400 hover:underline">
          Översikt →
        </a>
        <a href="/org" className="text-muted-foreground hover:text-foreground">
          Org Chart
        </a>
        <a href="/status" className="text-muted-foreground hover:text-foreground">
          Driftstatus
        </a>
      </div>
    </div>
  );
}
