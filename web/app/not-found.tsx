export default function NotFound() {
  return (
    <div className="mx-auto max-w-lg py-16 text-center">
      <p className="text-sm font-medium text-primary">404</p>
      <h1 className="mt-2 text-3xl font-semibold tracking-tight">Sidan hittades inte</h1>
      <p className="mt-3 text-muted-foreground">Sidan finns inte, eller har flyttat.</p>
      <div className="mt-8 flex justify-center gap-3 text-sm">
        <a href="/" className="rounded-full bg-primary px-5 py-2.5 font-medium text-primary-foreground hover:opacity-90">
          Till startsidan
        </a>
        <a href="/lagforslag" className="rounded-full border border-border px-5 py-2.5 font-medium hover:border-foreground/30">
          Sök lagförslag
        </a>
      </div>
    </div>
  );
}
