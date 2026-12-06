import type { ErrorProps } from "northstack";

export default function ErrorPage({ error, retry }: ErrorProps) {
  return (
    <div className="mx-auto max-w-lg py-16 text-center">
      <h1 className="text-3xl font-semibold tracking-tight">Något gick fel</h1>
      <p className="mt-3 text-muted-foreground">Vi kunde inte hämta informationen just nu.</p>
      <p className="mt-2 text-xs text-muted-foreground">{error.message}</p>
      <div className="mt-8 flex justify-center gap-3 text-sm">
        <button type="button" onClick={retry} className="rounded-full bg-primary px-5 py-2.5 font-medium text-primary-foreground hover:opacity-90">
          Försök igen
        </button>
        <a href="/" className="rounded-full border border-border px-5 py-2.5 font-medium hover:border-foreground/30">
          Till startsidan
        </a>
      </div>
    </div>
  );
}
