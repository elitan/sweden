import type { ErrorProps } from "northstack";

export default function ErrorPage({ error, retry }: ErrorProps) {
  return (
    <div className="mx-auto max-w-lg rounded-lg border border-rose-500/30 bg-card p-6">
      <h1 className="text-base font-semibold text-foreground">Kunde inte ladda data</h1>
      <p className="mt-2 text-sm text-muted-foreground">{error.message}</p>
      <div className="mt-4 flex items-center gap-3">
        <button
          type="button"
          onClick={retry}
          className="rounded-md bg-primary px-3 py-1.5 text-xs font-medium text-primary-foreground hover:opacity-90"
        >
          Försök igen
        </button>
        <a href="/" className="text-xs text-muted-foreground hover:text-foreground">
          Tillbaka till översikten
        </a>
      </div>
    </div>
  );
}
