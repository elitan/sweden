// "/": what is the government doing right now? News first, faces everywhere, details one click away.
import { ArrowUpRight } from "lucide-react";
import { api, type EventItem, type MinisterBadge } from "northstack";
import { CaseCard } from "./components/cases";
import {
  STAGE_META,
  STAGE_ORDER,
  departmentPlainScope,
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
  PageIntro,
  Portrait,
  SectionHeader,
  Stat,
} from "./components/ui";

export default function HomePage() {
  const data = api.gov.overview.useQuery(null);
  const { summary, departments, latestEvents, featuredCases, latestSuccessfulSync } = data;

  const allMinisters: MinisterBadge[] = departments.flatMap((d) => d.ministers);
  const pipeline = summary.overallPipeline;
  const decided = pipeline.bet + pipeline.sfs;
  const ongoing = pipeline.total - decided;
  const focus = featuredCases.slice(0, 6);
  const updatedAt = latestSuccessfulSync?.finishedAt ?? latestSuccessfulSync?.startedAt;

  return (
    <div className="space-y-20">
      <title>Regeringskollen — Följ vad Sveriges regering gör</title>

      <section>
        <PageIntro
          eyebrow={
            <span className="inline-flex items-center gap-2">
              <span className="relative flex h-2 w-2">
                <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-emerald-400 opacity-60" />
                <span className="relative inline-flex h-2 w-2 rounded-full bg-emerald-500" />
              </span>
              {updatedAt ? `Uppdaterad ${formatTimestampSv(updatedAt)}` : "Öppna data från riksdagen och regeringen"}
            </span>
          }
          title="Vad gör regeringen just nu?"
          lead="Följ regeringens förslag från första idé till färdig lag. Enkelt förklarat, med länk till originalkällan för allt."
        />

        {allMinisters.length > 0 && (
          <a
            href="/regeringen"
            className="group mt-8 inline-flex flex-wrap items-center gap-4 rounded-full border border-border py-2 pl-2 pr-5 transition-colors hover:border-primary/40 hover:bg-accent/40"
          >
            <FaceStack people={allMinisters} max={10} size="md" />
            <span className="text-sm">
              <span className="font-medium text-foreground">Möt regeringen</span>
              <span className="text-muted-foreground">
                {" "}
                · {summary.activeMinisters} statsråd i {summary.activeDepartments} departement
              </span>
            </span>
          </a>
        )}

        <div className="mt-12 grid grid-cols-2 gap-x-6 gap-y-8 border-y border-border py-8 lg:grid-cols-4">
          <Stat value={formatNumberSv(ongoing)} label="Förslag på gång" sub="Från uppdrag till proposition" href="/lagforslag?visa=pagang" />
          <Stat value={formatNumberSv(decided)} label="Beslutade av riksdagen" sub="Röstade eller blivit lag" href="/lagforslag?visa=beslutade" />
          <Stat
            value={
              summary.overallAnswerSla.avgResponseDays !== null
                ? `${formatNumberSv(summary.overallAnswerSla.avgResponseDays)} dagar`
                : "—"
            }
            label="Svarstid på riksdagens frågor"
            sub={`Snitt · ${summary.overallAnswerSla.unansweredCount} frågor väntar på svar`}
          />
          <Stat value={formatNumberSv(summary.totalAgencies)} label="Myndigheter" sub="Styrs av regeringen gemensamt" href="/regeringen" />
        </div>
      </section>

      <section className="grid gap-12 lg:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <div>
          <SectionHeader title="Senaste händelserna" description="Nya dokument från regeringen och riksdagen." href="/lagforslag" linkLabel="Alla lagförslag" />
          {latestEvents.length === 0 ? (
            <EmptyState>Inga händelser ännu. Data hämtas automatiskt.</EmptyState>
          ) : (
            <ol className="divide-y divide-border border-t border-border">
              {latestEvents.slice(0, 12).map((e) => (
                <EventRow key={e.documentId} event={e} />
              ))}
            </ol>
          )}
        </div>

        <aside className="space-y-6">
          <ProcessCard pipeline={pipeline} />
        </aside>
      </section>

      {focus.length > 0 && (
        <section>
          <SectionHeader title="Lagförslag i fokus" description="Förslag som rör sig just nu, med en kort sammanfattning." href="/lagforslag" />
          <div className="grid gap-4 md:grid-cols-2 lg:grid-cols-3">
            {focus.map((c) => (
              <CaseCard key={c.id} item={c} />
            ))}
          </div>
        </section>
      )}

      {departments.length > 0 && (
        <section>
          <SectionHeader title="Vem ansvarar för vad?" description="Regeringen är uppdelad i departement. Varje departement leds av ett eller flera statsråd." href="/regeringen" linkLabel="Hela regeringen" />
          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            {departments.map((d) => {
              const lead = d.ministers[0];
              const active = d.kpis.pipeline.total - d.kpis.pipeline.bet - d.kpis.pipeline.sfs;
              return (
                <a
                  key={d.id}
                  href={lead ? `/minister/${lead.slug}` : `/regeringen#${d.slug}`}
                  className="group flex flex-col rounded-2xl border border-border p-5 transition-all hover:border-primary/30 hover:shadow-[0_8px_30px_rgba(0,40,100,0.06)]"
                >
                  <div className="flex items-center justify-between">
                    <FaceStack people={d.ministers} size="md" max={3} />
                    <span className="text-xs text-muted-foreground tabular-nums">{active} förslag på gång</span>
                  </div>
                  <h3 className="mt-4 font-semibold text-foreground group-hover:text-primary">{d.name}</h3>
                  <p className="mt-1 text-sm text-muted-foreground">{departmentPlainScope(d.code)}</p>
                  {lead && (
                    <p className="mt-4 text-xs text-muted-foreground">
                      Leds av <span className="font-medium text-foreground">{lead.fullName}</span>
                    </p>
                  )}
                </a>
              );
            })}
          </div>
        </section>
      )}
    </div>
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
    <Card className="bg-surface p-6">
      <h2 className="text-lg font-semibold tracking-tight">Så blir en idé en lag</h2>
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
