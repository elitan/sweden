// "/": what is the government doing right now? News first, faces everywhere, details one click away.
import { useState, type FormEvent } from "react";
import { ArrowRight, ArrowUpRight, Search } from "lucide-react";
import { api, navigate, type EventItem, type FeaturedCaseItem, type MinisterBadge, type TopicCount, type WeekDigest } from "northstack";
import { CaseCard } from "./components/cases";
import { TOPIC_META, TopicTag } from "./components/topics";
import {
  STAGE_META,
  STAGE_ORDER,
  eventVerb,
  formatNumberSv,
  formatTimestampSv,
  isDecided,
  relativeDateSv,
  shortDepartmentName,
} from "./components/labels";
import {
  Card,
  EmptyState,
  FaceStack,
  MoreLink,
  Portrait,
  SectionHeader,
} from "./components/ui";

export default function HomePage() {
  const data = api.gov.overview.useQuery(null);
  const { summary, departments, latestEvents, featuredCases, latestSuccessfulSync, week, upcoming, topics } = data;

  const [query, setQuery] = useState("");
  const allMinisters: MinisterBadge[] = departments
    .flatMap((d) => d.ministers)
    .sort((a, b) => Number(Boolean(b.portraitUrl)) - Number(Boolean(a.portraitUrl)));
  const pipeline = summary.overallPipeline;
  const totalOngoing = pipeline.total - pipeline.bet - pipeline.sfs;
  const focus = featuredCases.filter((c) => c.aiSummary).slice(0, 6);
  const updatedAt = latestSuccessfulSync?.finishedAt ?? latestSuccessfulSync?.startedAt;

  function onSearch(e: FormEvent) {
    e.preventDefault();
    const trimmed = query.trim();
    navigate(trimmed ? `/lagforslag?q=${encodeURIComponent(trimmed)}` : "/lagforslag");
  }

  return (
    <div className="space-y-24 sm:space-y-32">
      <title>Regeringskollen — Följ vad Sveriges regering gör</title>

      <section className="flex flex-col items-center text-center">
        <p className="inline-flex items-center gap-2 text-sm text-muted-foreground">
          <span className="relative flex h-2 w-2">
            <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-emerald-400 opacity-60" />
            <span className="relative inline-flex h-2 w-2 rounded-full bg-emerald-500" />
          </span>
          {updatedAt ? `Uppdaterad ${formatTimestampSv(updatedAt)}` : "Öppna data från riksdagen och regeringen"}
        </p>
        <h1 className="mt-5 max-w-4xl text-5xl font-semibold leading-[1.02] tracking-[-0.04em] text-foreground sm:text-7xl lg:text-[5.25rem]">
          Vad gör regeringen just nu?
        </h1>
        <p className="mt-6 max-w-2xl text-lg leading-snug text-muted-foreground sm:text-2xl sm:leading-snug">
          Följ varje förslag från första idé till färdig lag. Enkelt förklarat, med originalkällan ett klick bort.
        </p>

        <form onSubmit={onSearch} className="mt-8 w-full max-w-lg">
          <label className="relative block">
            <span className="sr-only">Sök lagförslag</span>
            <Search className="pointer-events-none absolute left-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Sök lagförslag, t.ex. skatt, bostad eller skola…"
              className="h-12 w-full rounded-full border border-border/80 bg-white pl-11 pr-24 text-base text-foreground shadow-[0_2px_12px_rgba(0,0,0,0.04)] outline-none transition focus:border-primary/50 focus:ring-4 focus:ring-primary/10"
            />
            <button
              type="submit"
              className="absolute right-1.5 top-1/2 -translate-y-1/2 rounded-full bg-foreground px-4 py-2 text-sm font-medium text-white transition hover:bg-primary"
            >
              Sök
            </button>
          </label>
        </form>

        {allMinisters.length > 0 && (
          <a href="/regeringen" className="group mt-8 inline-flex flex-col items-center gap-3 sm:flex-row sm:gap-4">
            <FaceStack people={allMinisters} max={9} size="md" />
            <span className="text-sm text-muted-foreground">
              <span className="font-medium text-primary group-hover:underline">Möt regeringen</span> · {summary.activeMinisters} statsråd
            </span>
          </a>
        )}

        <WeekStrip week={week} totalOngoing={totalOngoing} />
      </section>

      {topics.length > 0 && (
        <section>
          <SectionHeader title="Vad vill du veta mer om?" description="Välj ett ämne och se allt som händer där." />
          <TopicGrid topics={topics} />
        </section>
      )}

      <section className="grid gap-14 lg:grid-cols-[minmax(0,1.7fr)_minmax(0,1fr)] lg:gap-16">
        <aside className="space-y-6 lg:order-last">
          <UpcomingCard items={upcoming} />
          <div className="hidden lg:block">
            <ProcessCard pipeline={pipeline} />
          </div>
        </aside>

        <div>
          <SectionHeader title="Senaste nytt" description="Nya dokument från regeringen och riksdagen." href="/lagforslag" linkLabel="Alla lagförslag" />
          {latestEvents.length === 0 ? (
            <EmptyState>Inga händelser ännu. Data hämtas automatiskt.</EmptyState>
          ) : (
            <ol className="divide-y divide-border">
              {latestEvents.slice(0, 8).map((e) => (
                <EventRow key={e.documentId} event={e} />
              ))}
            </ol>
          )}
        </div>
      </section>

      {focus.length > 0 && (
        <section>
          <SectionHeader title="Lagförslag i fokus" description="Förslag som rör sig just nu, förklarade enkelt." href="/lagforslag" linkLabel="Visa alla" />
          <div className="grid gap-4 md:grid-cols-2 lg:grid-cols-3">
            {focus.map((c) => (
              <CaseCard key={c.id} item={c} />
            ))}
          </div>
        </section>
      )}
    </div>
  );
}

/** "Senaste veckan": three big numbers that each lead to the matching list. */
function WeekStrip({ week, totalOngoing }: { week: WeekDigest; totalOngoing: number }) {
  const period = week.days === 7 ? "Senaste veckan" : "Senaste månaden";
  const third =
    week.inForceSoon > 0
      ? {
          value: week.inForceSoon,
          label: week.inForceSoon === 1 ? "regel börjar gälla snart" : "regler börjar gälla snart",
          href: "/lagforslag?visa=snart",
        }
      : {
          value: totalOngoing,
          label: "förslag på gång totalt",
          href: "/lagforslag?visa=pagang",
        };
  const items = [
    { value: week.newProposals, label: "nya steg från regeringen", href: "/lagforslag?visa=pagang" },
    { value: week.decided, label: "beslut i riksdagen", href: "/lagforslag?visa=beslutade" },
    third,
  ];
  return (
    <div className="mt-16 w-full sm:mt-20">
      <p className="text-xs font-medium uppercase tracking-[0.12em] text-muted-foreground">{period}</p>
      <div className="mx-auto mt-6 grid max-w-4xl grid-cols-3 divide-x divide-border">
        {items.map((it) => (
          <a key={it.label} href={it.href} className="group px-2 sm:px-6">
            <span className="block text-5xl font-semibold tracking-[-0.04em] text-foreground tabular-nums transition-colors group-hover:text-primary sm:text-7xl">
              {formatNumberSv(it.value)}
            </span>
            <span className="mt-2 block text-[13px] leading-snug text-muted-foreground sm:text-base">{it.label}</span>
          </a>
        ))}
      </div>
    </div>
  );
}

function TopicGrid({ topics }: { topics: TopicCount[] }) {
  const rem = topics.length % 4;
  const fullRow = rem === 0;
  const partialSpan = rem === 2 ? "lg:col-span-2" : rem === 1 ? "lg:col-span-3" : "";
  return (
    <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4 lg:gap-4">
      {topics.map((t) => {
        const { label, icon: Icon } = TOPIC_META[t.topic];
        const href = t.active > 0 ? `/lagforslag?amne=${t.topic}&visa=pagang` : `/lagforslag?amne=${t.topic}`;
        return (
          <a
            key={t.topic}
            href={href}
            className="group flex min-h-36 flex-col rounded-3xl bg-surface p-5 transition-all duration-300 hover:-translate-y-0.5 hover:bg-white hover:shadow-[0_12px_40px_rgba(0,0,0,0.08)] sm:min-h-44 sm:p-6"
          >
            <Icon className="h-7 w-7 text-primary" strokeWidth={1.75} />
            <span className="mt-auto pt-6 text-[17px] font-semibold leading-tight tracking-[-0.015em] text-foreground">{label}</span>
            <span className="mt-1 text-[13px] text-muted-foreground tabular-nums">
              {t.active > 0 ? `${t.active} på gång` : `${t.total} förslag`}
            </span>
          </a>
        );
      })}
      {fullRow ? (
        <a
          href="/lagforslag"
          className="group col-span-2 flex items-center justify-between gap-4 rounded-3xl bg-foreground px-6 py-5 text-white transition-all duration-300 hover:-translate-y-0.5 sm:col-span-3 lg:col-span-4"
        >
          <span>
            <span className="block text-[17px] font-semibold leading-tight tracking-[-0.015em]">Alla lagförslag</span>
            <span className="mt-1 block text-[13px] text-white/60">Sök och filtrera bland alla förslag</span>
          </span>
          <ArrowRight className="h-6 w-6 shrink-0 transition-transform group-hover:translate-x-1" strokeWidth={1.75} />
        </a>
      ) : (
        <a
          href="/lagforslag"
          className={`group flex min-h-36 flex-col justify-between rounded-3xl bg-foreground p-5 text-white transition-all duration-300 hover:-translate-y-0.5 sm:min-h-44 sm:p-6 ${partialSpan}`}
        >
          <ArrowRight className="h-7 w-7 shrink-0" strokeWidth={1.75} />
          <span>
            <span className="block text-[17px] font-semibold leading-tight tracking-[-0.015em]">Alla lagförslag</span>
            <span className="mt-1 block text-[13px] text-white/60">Sök och filtrera bland alla förslag</span>
          </span>
        </a>
      )}
    </div>
  );
}

/** "Snart börjar det gälla": what changes, and when – the most practical view for a citizen. */
function UpcomingCard({ items }: { items: FeaturedCaseItem[] }) {
  if (items.length === 0) return null;
  const groups = new Map<string, FeaturedCaseItem[]>();
  for (const c of items.slice(0, 8)) {
    const key = c.inForceDate!;
    groups.set(key, [...(groups.get(key) ?? []), c]);
  }
  return (
    <Card className="p-6 sm:p-7">
      <h2 className="text-xl font-semibold tracking-[-0.02em]">Snart börjar det gälla</h2>
      <p className="mt-1 text-sm text-muted-foreground">Nya regler och när de träder i kraft.</p>
      <ol className="mt-5 space-y-5">
        {[...groups.entries()].map(([date, cases]) => (
          <li key={date} className="grid grid-cols-[3.25rem_1fr] gap-3">
            <DateBadge iso={date} />
            <ul className="space-y-2.5">
              {cases.map((c) => (
                <li key={c.id}>
                  <a href={`/arende/${c.slug}`} className="group block">
                    <span className="line-clamp-2 text-sm font-medium leading-snug text-foreground group-hover:text-primary">
                      {c.aiHeadline || c.title}
                    </span>
                    <span className="mt-1 flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
                      <TopicTag topic={c.topic} link={false} />
                      {isDecided(c.currentStage) ? "Beslutad" : "Föreslaget datum"}
                    </span>
                  </a>
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ol>
      <div className="mt-6">
        <MoreLink href="/lagforslag?visa=snart">Allt som börjar gälla</MoreLink>
      </div>
    </Card>
  );
}

function DateBadge({ iso }: { iso: string }) {
  const [y, m, d] = iso.split("-").map(Number);
  const month = new Date(y!, m! - 1, d!).toLocaleDateString("sv-SE", { month: "short" }).replace(".", "");
  return (
    <span className="flex h-14 w-13 flex-col items-center justify-center rounded-2xl bg-white shadow-[0_1px_2px_rgba(0,0,0,0.06)]">
      <span className="text-[10px] font-semibold uppercase tracking-wider text-primary">{month}</span>
      <span className="text-xl font-semibold leading-none tabular-nums">{d}</span>
      <span className="text-[10px] text-muted-foreground tabular-nums">{y}</span>
    </span>
  );
}

function EventRow({ event: e }: { event: EventItem }) {
  const internal = e.chainSlug ? `/arende/${e.chainSlug}` : null;
  const minister = e.leadMinister;
  return (
    <li>
      <a
        href={internal ?? e.sourceUrl}
        target={internal ? undefined : "_blank"}
        rel={internal ? undefined : "noreferrer"}
        className="group flex gap-4 py-5"
      >
        {minister ? (
          <Portrait name={minister.fullName} url={minister.portraitUrl} size="md" />
        ) : (
          <span className="h-10 w-10 shrink-0 rounded-full bg-accent" />
        )}
        <div className="min-w-0 flex-1">
          <p className="flex flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
            <span className="font-medium text-primary">{eventVerb(e.docType)}</span>
            {e.departmentName && <span>· {shortDepartmentName(e.departmentName)}</span>}
            <span>· {relativeDateSv(e.publishedDate)}</span>
          </p>
          <p className="mt-1 font-medium leading-snug text-foreground group-hover:text-primary">
            {e.headline || e.title}
            {!internal && <ArrowUpRight className="ml-1 inline h-3.5 w-3.5 text-muted-foreground" />}
          </p>
          {e.headline && <p className="mt-1 line-clamp-1 text-sm text-muted-foreground">{e.title}</p>}
        </div>
      </a>
    </li>
  );
}

function ProcessCard({ pipeline }: { pipeline: Record<string, number> & { total: number } }) {
  const max = Math.max(1, ...STAGE_ORDER.map((s) => pipeline[s] ?? 0));
  return (
    <Card className="p-6 sm:p-7">
      <h2 className="text-xl font-semibold tracking-[-0.02em]">Så blir en idé en lag</h2>
      <p className="mt-1 text-sm text-muted-foreground">Sju steg. Så här många förslag står i varje steg just nu.</p>
      <ol className="mt-5 space-y-2.5">
        {STAGE_ORDER.map((s) => {
          const count = pipeline[s] ?? 0;
          return (
            <li key={s}>
              <a href={`/lagforslag?steg=${s}`} className="group grid grid-cols-[1.25rem_6.5rem_1fr_2rem] items-center gap-2 text-sm">
                <span className="text-xs text-muted-foreground tabular-nums">{STAGE_META[s].step}</span>
                <span className="truncate text-foreground group-hover:text-primary">{STAGE_META[s].title}</span>
                <span className="h-1.5 overflow-hidden rounded-full bg-border/70">
                  <span
                    className={isDecided(s) ? "block h-full rounded-full bg-primary" : "block h-full rounded-full bg-primary/50"}
                    style={{ width: `${Math.max(4, (count / max) * 100)}%` }}
                  />
                </span>
                <span className="text-right text-xs text-muted-foreground tabular-nums">{count}</span>
              </a>
            </li>
          );
        })}
      </ol>
      <div className="mt-6">
        <MoreLink href="/sa-blir-en-lag">Lär dig hur det fungerar</MoreLink>
      </div>
    </Card>
  );
}
