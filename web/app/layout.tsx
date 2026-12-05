import "./styles.css";
import { Activity, Building2, LayoutDashboard, Scale } from "lucide-react";
import { usePathname, useRealtime, type LayoutProps } from "northstack";
import { cn } from "@/lib/utils";

export default function RootLayout({ children }: LayoutProps) {
  useRealtime();
  const pathname = usePathname();

  const navItems = [
    { href: "/", label: "Översikt", icon: LayoutDashboard, match: (p: string) => p === "/" },
    { href: "/org", label: "Org Chart", icon: Building2, match: (p: string) => p.startsWith("/org") },
    { href: "/status", label: "Driftstatus", icon: Activity, match: (p: string) => p.startsWith("/status") },
  ];

  return (
    <div className="flex min-h-screen flex-col bg-background text-foreground">
      <header className="sticky top-0 z-30 border-b border-border bg-background/85 backdrop-blur-md">
        <div className="mx-auto flex h-13 max-w-[1380px] items-center justify-between gap-4 px-4 sm:px-6">
          <div className="flex items-center gap-6">
            <a href="/" className="flex items-center gap-2.5 text-sm font-semibold tracking-tight text-foreground">
              <span className="flex h-6 w-6 items-center justify-center rounded-md border border-sky-500/30 bg-sky-500/10 text-sky-400">
                <Scale className="h-3.5 w-3.5" />
              </span>
              <span>Regeringskollen</span>
              <span className="hidden rounded border border-border bg-muted/60 px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wider text-muted-foreground sm:inline-block">
                SE · KPI
              </span>
            </a>

            <nav aria-label="Huvudmeny" className="flex items-center gap-1">
              {navItems.map((item) => {
                const active = item.match(pathname);
                const Icon = item.icon;
                return (
                  <a
                    key={item.href}
                    href={item.href}
                    className={cn(
                      "inline-flex items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs font-medium transition-colors",
                      active
                        ? "bg-accent text-foreground shadow-xs"
                        : "text-muted-foreground hover:bg-accent/50 hover:text-foreground",
                    )}
                  >
                    <Icon className="h-3.5 w-3.5 opacity-80" />
                    {item.label}
                  </a>
                );
              })}
            </nav>
          </div>

          <div className="hidden items-center gap-2 text-[11px] text-muted-foreground md:flex">
            <span className="inline-block h-1.5 w-1.5 rounded-full bg-emerald-400" />
            <span>100 % automatisk öppendataplattform</span>
            <span className="text-border">·</span>
            <span className="font-mono-nums text-muted-foreground/80">RF 12 kap. 2 §</span>
          </div>
        </div>
      </header>

      <main className="mx-auto w-full max-w-[1380px] flex-1 px-4 py-6 sm:px-6">{children}</main>

      <footer className="border-t border-border/80 bg-card/30">
        <div className="mx-auto flex max-w-[1380px] flex-col gap-2 px-4 py-4 text-[11px] text-muted-foreground sm:flex-row sm:items-center sm:justify-between sm:px-6">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <span>Källor:</span>
            <a
              href="https://data.riksdagen.se"
              target="_blank"
              rel="noreferrer"
              className="underline decoration-border underline-offset-2 hover:text-foreground"
            >
              data.riksdagen.se
            </a>
            <a
              href="https://g0v.se"
              target="_blank"
              rel="noreferrer"
              className="underline decoration-border underline-offset-2 hover:text-foreground"
            >
              g0v.se
            </a>
            <a
              href="https://www.regeringen.se"
              target="_blank"
              rel="noreferrer"
              className="underline decoration-border underline-offset-2 hover:text-foreground"
            >
              regeringen.se
            </a>
            <a
              href="https://www.regeringen.se/myndigheter-med-flera/"
              target="_blank"
              rel="noreferrer"
              className="underline decoration-border underline-offset-2 hover:text-foreground"
            >
              SCB / Myndighetsregistret
            </a>
          </div>
          <div className="flex items-center gap-3">
            <span>Neutral sakdata utan subjektiva betyg.</span>
            <a href="/status" className="text-foreground/80 hover:text-foreground">
              Driftstatus &amp; metodik →
            </a>
          </div>
        </div>
      </footer>
    </div>
  );
}
