// Small, shared building blocks for the whole site: portraits, stage progress, stats, headers.
import { useState, type ReactNode } from "react";
import { ArrowRight, ArrowUpRight } from "lucide-react";
import type { MinisterBadge, PlainExplainer } from "northstack";
import { cn } from "@/lib/utils";
import {
  PARTY_NAMES,
  STAGE_META,
  STAGE_ORDER,
  initialsFromName,
  partyColor,
  stageIndex,
  type StageKey,
} from "./labels";

const PORTRAIT_SIZES = {
  xs: "h-6 w-6 text-[9px]",
  sm: "h-8 w-8 text-[11px]",
  md: "h-10 w-10 text-xs",
  lg: "h-14 w-14 text-sm",
  xl: "h-24 w-24 text-xl sm:h-28 sm:w-28",
} as const;

export function Portrait({
  name,
  url,
  size = "md",
  className,
}: {
  name: string;
  url: string | null | undefined;
  size?: keyof typeof PORTRAIT_SIZES;
  className?: string;
}) {
  const [failed, setFailed] = useState(false);
  const showImage = url && !failed;
  return (
    <span
      className={cn(
        "relative inline-flex shrink-0 items-center justify-center overflow-hidden rounded-full bg-accent font-semibold text-accent-foreground ring-1 ring-black/5",
        PORTRAIT_SIZES[size],
        className,
      )}
    >
      {showImage ? (
        <img
          src={url}
          alt={name}
          loading="lazy"
          onError={() => setFailed(true)}
          className="h-full w-full object-cover object-top"
        />
      ) : (
        <span aria-label={name}>{initialsFromName(name)}</span>
      )}
    </span>
  );
}

export function FaceStack({
  people,
  max = 8,
  size = "sm",
}: {
  people: Pick<MinisterBadge, "id" | "fullName" | "portraitUrl" | "slug">[];
  max?: number;
  size?: keyof typeof PORTRAIT_SIZES;
}) {
  const shown = people.slice(0, max);
  const rest = people.length - shown.length;
  return (
    <span className="flex items-center -space-x-2">
      {shown.map((p) => (
        <Portrait key={p.id} name={p.fullName} url={p.portraitUrl} size={size} className="ring-2 ring-white" />
      ))}
      {rest > 0 && (
        <span
          className={cn(
            "relative inline-flex items-center justify-center rounded-full bg-muted font-medium text-muted-foreground ring-2 ring-white",
            PORTRAIT_SIZES[size],
          )}
        >
          +{rest}
        </span>
      )}
    </span>
  );
}

export function PartyTag({ party }: { party: string | null | undefined }) {
  if (!party) return null;
  return (
    <span className="inline-flex items-center gap-1.5 text-muted-foreground" title={PARTY_NAMES[party] ?? party}>
      <span className="h-2 w-2 rounded-full" style={{ backgroundColor: partyColor(party) }} />
      {party}
    </span>
  );
}

/** A minister as a clickable row: face, name, title. */
export function MinisterRow({
  minister,
  size = "md",
  subtitle,
}: {
  minister: MinisterBadge;
  size?: keyof typeof PORTRAIT_SIZES;
  subtitle?: ReactNode;
}) {
  return (
    <a href={`/minister/${minister.slug}`} className="group flex min-w-0 items-center gap-3">
      <Portrait name={minister.fullName} url={minister.portraitUrl} size={size} />
      <span className="min-w-0">
        <span className="block truncate text-sm font-medium text-foreground group-hover:text-primary">
          {minister.fullName}
        </span>
        <span className="flex items-center gap-2 truncate text-xs text-muted-foreground">
          {subtitle ?? minister.roleTitle}
          <PartyTag party={minister.party} />
        </span>
      </span>
    </a>
  );
}

/** Seven small segments showing how far a proposal has come. */
export function StageDots({ stage, className }: { stage: StageKey; className?: string }) {
  const current = stageIndex(stage);
  return (
    <span
      className={cn("inline-flex items-center gap-1", className)}
      role="img"
      aria-label={`Steg ${current + 1} av 7: ${STAGE_META[stage].title}`}
    >
      {STAGE_ORDER.map((s, i) => (
        <span
          key={s}
          className={cn(
            "h-1.5 w-4 rounded-full",
            i < current && "bg-primary/70",
            i === current && "bg-primary",
            i > current && "bg-border",
          )}
        />
      ))}
    </span>
  );
}

export function StageText({ stage }: { stage: StageKey }) {
  return (
    <span className="text-xs text-muted-foreground">
      Steg {STAGE_META[stage].step} av 7 · <span className="text-foreground">{STAGE_META[stage].title}</span>
    </span>
  );
}

export function PageIntro({
  eyebrow,
  title,
  lead,
  children,
}: {
  eyebrow?: ReactNode;
  title: ReactNode;
  lead?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <header className="max-w-3xl">
      {eyebrow && <p className="text-sm font-medium text-primary">{eyebrow}</p>}
      <h1 className="mt-3 text-[2.5rem] font-semibold leading-[1.05] tracking-[-0.035em] text-foreground sm:text-6xl">{title}</h1>
      {lead && <p className="mt-5 text-lg leading-snug text-muted-foreground sm:text-xl">{lead}</p>}
      {children}
    </header>
  );
}

export function SectionHeader({
  title,
  description,
  href,
  linkLabel = "Visa alla",
}: {
  title: ReactNode;
  description?: ReactNode;
  href?: string;
  linkLabel?: string;
}) {
  return (
    <div className="mb-7 flex items-end justify-between gap-4">
      <div>
        <h2 className="text-2xl font-semibold tracking-[-0.028em] text-foreground sm:text-[2rem] sm:leading-tight">{title}</h2>
        {description && <p className="mt-1.5 text-base text-muted-foreground">{description}</p>}
      </div>
      {href && <MoreLink href={href}>{linkLabel}</MoreLink>}
    </div>
  );
}

export function MoreLink({ href, children }: { href: string; children: ReactNode }) {
  return (
    <a
      href={href}
      className="group inline-flex shrink-0 items-center gap-1 text-sm font-medium text-primary hover:underline"
    >
      {children}
      <ArrowRight className="h-3.5 w-3.5 transition-transform group-hover:translate-x-0.5" />
    </a>
  );
}

export function SourceLink({ href, children }: { href: string; children: ReactNode }) {
  return (
    <a
      href={href}
      target="_blank"
      rel="noreferrer"
      className="inline-flex items-center gap-0.5 text-sm font-medium text-primary hover:underline"
    >
      {children}
      <ArrowUpRight className="h-3.5 w-3.5" />
    </a>
  );
}

export function Stat({
  value,
  label,
  sub,
  href,
}: {
  value: ReactNode;
  label: ReactNode;
  sub?: ReactNode;
  href?: string;
}) {
  const body = (
    <>
      <div className="text-3xl font-semibold tracking-tight text-foreground tabular-nums sm:text-4xl">{value}</div>
      <div className="mt-1 text-sm font-medium text-foreground">{label}</div>
      {sub && <div className="mt-0.5 text-xs text-muted-foreground">{sub}</div>}
    </>
  );
  return href ? (
    <a href={href} className="block rounded-2xl p-1 transition-opacity hover:opacity-75">
      {body}
    </a>
  ) : (
    <div className="p-1">{body}</div>
  );
}

export function Card({ className, children }: { className?: string; children: ReactNode }) {
  return <div className={cn("rounded-3xl bg-surface", className)}>{children}</div>;
}

export function EmptyState({ children }: { children: ReactNode }) {
  return (
    <div className="rounded-3xl bg-surface px-6 py-12 text-center text-sm text-muted-foreground">
      {children}
    </div>
  );
}

/**
 * "Förklarat enkelt": the same structure for every proposal – in short, the problem today,
 * what the proposal does, what it is expected to lead to, a concrete example and who is affected.
 * Always labelled as a summary and linked to the original.
 */
export function SummaryBlock({
  summary,
  impacts,
  explainer,
  sourceUrl,
}: {
  summary: string;
  impacts?: string[];
  explainer?: PlainExplainer | null;
  sourceUrl?: string | null;
}) {
  return (
    <section className="rounded-3xl bg-surface p-6 sm:p-8">
      <div className="flex flex-wrap items-baseline justify-between gap-3">
        <h2 className="text-xl font-semibold tracking-tight">Förklarat enkelt</h2>
        <span className="text-xs text-muted-foreground">Sammanfattning – originalet gäller</span>
      </div>
      <p className="mt-4 text-lg leading-relaxed text-foreground">{summary}</p>

      {explainer ? (
        <>
          <ol className="mt-8 divide-y divide-border border-y border-border">
            {[
              ["Problemet idag", explainer.problem],
              ["Vad förslaget gör", explainer.proposal],
              ["Vad det väntas leda till", explainer.expectedEffect],
            ].map(([label, text], i) => (
              <li key={label} className="grid gap-2 py-5 sm:grid-cols-[13rem_1fr] sm:gap-6">
                <p className="flex items-start gap-2.5 font-semibold text-foreground">
                  <span className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-primary text-[11px] text-primary-foreground">
                    {i + 1}
                  </span>
                  {label}
                </p>
                <p className="max-w-2xl leading-relaxed text-foreground/85">{text}</p>
              </li>
            ))}
          </ol>
          <div className="mt-8 rounded-2xl border border-highlight/60 bg-highlight/15 p-5">
            <p className="text-xs font-semibold uppercase tracking-wider text-foreground/70">Till exempel</p>
            <p className="mt-1.5 leading-relaxed text-foreground">{explainer.example}</p>
          </div>
          <p className="mt-5 text-sm text-muted-foreground">
            <span className="font-medium text-foreground">Berör främst:</span> {explainer.affected}
          </p>
        </>
      ) : (
        impacts &&
        impacts.length > 0 && (
          <ul className="mt-4 space-y-2">
            {impacts.map((imp) => (
              <li key={imp} className="flex gap-2.5 text-sm leading-relaxed text-foreground/90">
                <span className="mt-2 h-1 w-1 shrink-0 rounded-full bg-primary" />
                {imp}
              </li>
            ))}
          </ul>
        )
      )}

      {sourceUrl && (
        <div className="mt-6 border-t border-border pt-4">
          <SourceLink href={sourceUrl}>Läs originalet</SourceLink>
        </div>
      )}
    </section>
  );
}
