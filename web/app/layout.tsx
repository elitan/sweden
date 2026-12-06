import "./styles.css";
import { useState } from "react";
import { Menu, X } from "lucide-react";
import { usePathname, useRealtime, type LayoutProps } from "northstack";
import { cn } from "@/lib/utils";

const NAV = [
  { href: "/", label: "Senaste", match: (p: string) => p === "/" },
  { href: "/regeringen", label: "Regeringen", match: (p: string) => p.startsWith("/regeringen") || p.startsWith("/minister") || p.startsWith("/org") },
  { href: "/lagforslag", label: "Lagförslag", match: (p: string) => p.startsWith("/lagforslag") || p.startsWith("/arende") },
  { href: "/sa-blir-en-lag", label: "Så blir en lag", match: (p: string) => p.startsWith("/sa-blir-en-lag") },
  { href: "/om", label: "Om", match: (p: string) => p.startsWith("/om") || p.startsWith("/status") },
];

function Logo() {
  return (
    <a href="/" className="flex items-center gap-2.5 font-semibold tracking-tight text-foreground">
      <span className="relative flex h-7 w-7 items-center justify-center overflow-hidden rounded-lg bg-primary">
        {/* A quiet nod to the flag: a yellow cross on blue. */}
        <span className="absolute left-[38%] top-0 h-full w-[3px] bg-highlight" />
        <span className="absolute left-0 top-1/2 h-[3px] w-full -translate-y-1/2 bg-highlight" />
      </span>
      <span>Regeringskollen</span>
    </a>
  );
}

export default function RootLayout({ children }: LayoutProps) {
  useRealtime();
  const pathname = usePathname();
  const [open, setOpen] = useState(false);

  return (
    <div className="flex min-h-screen flex-col bg-background text-foreground">
      <header className="sticky top-0 z-30 border-b border-border/70 bg-white/80 backdrop-blur-xl">
        <div className="mx-auto flex h-16 max-w-6xl items-center justify-between gap-6 px-5 sm:px-8">
          <Logo />
          <nav aria-label="Huvudmeny" className="hidden items-center gap-1 md:flex">
            {NAV.map((item) => (
              <a
                key={item.href}
                href={item.href}
                aria-current={item.match(pathname) ? "page" : undefined}
                className={cn(
                  "rounded-full px-3.5 py-1.5 text-sm transition-colors",
                  item.match(pathname)
                    ? "bg-accent font-medium text-accent-foreground"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                {item.label}
              </a>
            ))}
          </nav>
          <button
            type="button"
            className="rounded-full p-2 text-foreground md:hidden"
            aria-label={open ? "Stäng meny" : "Öppna meny"}
            aria-expanded={open}
            onClick={() => setOpen((v) => !v)}
          >
            {open ? <X className="h-5 w-5" /> : <Menu className="h-5 w-5" />}
          </button>
        </div>
        {open && (
          <nav aria-label="Mobilmeny" className="border-t border-border bg-white px-5 py-3 md:hidden">
            {NAV.map((item) => (
              <a
                key={item.href}
                href={item.href}
                onClick={() => setOpen(false)}
                className={cn(
                  "block rounded-lg px-3 py-2.5 text-base",
                  item.match(pathname) ? "bg-accent font-medium text-accent-foreground" : "text-foreground",
                )}
              >
                {item.label}
              </a>
            ))}
          </nav>
        )}
      </header>

      <main className="mx-auto w-full max-w-6xl flex-1 px-5 pb-24 pt-10 sm:px-8 sm:pt-14">{children}</main>

      <footer className="border-t border-border bg-surface">
        <div className="mx-auto grid max-w-6xl gap-8 px-5 py-12 text-sm sm:px-8 md:grid-cols-[2fr_1fr_1fr]">
          <div className="max-w-sm">
            <Logo />
            <p className="mt-3 leading-relaxed text-muted-foreground">
              En oberoende, öppen översikt över vad Sveriges regering gör. Allt bygger på offentliga källor och
              uppdateras automatiskt.
            </p>
          </div>
          <div>
            <p className="font-medium text-foreground">Utforska</p>
            <ul className="mt-3 space-y-2 text-muted-foreground">
              {NAV.slice(0, 4).map((n) => (
                <li key={n.href}>
                  <a href={n.href} className="hover:text-foreground">
                    {n.label}
                  </a>
                </li>
              ))}
            </ul>
          </div>
          <div>
            <p className="font-medium text-foreground">Om tjänsten</p>
            <ul className="mt-3 space-y-2 text-muted-foreground">
              <li>
                <a href="/om" className="hover:text-foreground">
                  Om sidan och metod
                </a>
              </li>
              <li>
                <a href="/om#kallor" className="hover:text-foreground">
                  Källor
                </a>
              </li>
              <li>
                <a href="/status" className="hover:text-foreground">
                  Driftstatus
                </a>
              </li>
            </ul>
          </div>
        </div>
      </footer>
    </div>
  );
}
