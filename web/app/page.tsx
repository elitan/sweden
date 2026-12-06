import { useState } from "react";
import {
  ArrowDown,
  ArrowRight,
  ArrowUp,
  ArrowUpDown,
  Building2,
  CheckCircle2,
  ChevronRight,
  Clock,
  ExternalLink,
  HelpCircle,
  LayoutGrid,
  Search,
  Sparkles,
  Table2,
  Users,
  X,
} from "lucide-react";
import {
  api,
  navigate,
  type DepartmentOverviewRow,
  type FeaturedCaseItem,
  type PageProps,
} from "northstack";
import { cn } from "@/lib/utils";
import { FrictionBadge, FrictionDistributionBar } from "./components/friction-pill";
import {
  STAGE_META,
  STAGE_ORDER,
  type StageKey,
  departmentPlainScope,
  docTypeBadgeClass,
  docTypeLabel,
  formatNumberSv,
  formatTimestampSv,
  initialsFromName,
  partyDotColor,
  syncStatusClass,
  syncStatusLabel,
} from "./components/labels";
import { PipelineBar } from "./components/pipeline-bar";
import { ActivitySparkline } from "./components/sparkline";

type SortKey = "chains" | "sla" | "cycle" | "activity" | "agencies" | "name";
type DeptViewMode = "cards" | "table";
type CaseFilterMode = "all" | "ai" | "decided" | "friction";

function parseSort(raw: string | undefined): SortKey {
  switch (raw) {
    case "sla":
    case "cycle":
    case "activity":
    case "agencies":
    case "name":
      return raw;
    default:
      return "chains";
  }
}

function updateQuery(
  searchParams: Record<string, string | undefined>,
  updates: Record<string, string | null>,
) {
  const next = new URLSearchParams();
  for (const [key, val] of Object.entries(searchParams)) {
    if (val) next.set(key, val);
  }
  for (const [key, val] of Object.entries(updates)) {
    if (!val) next.delete(key);
    else next.set(key, val);
  }
  const qs = next.toString();
  navigate(qs ? `/?${qs}` : "/", { replace: true });
}

function MiniStageProgress({ currentStage }: { currentStage: StageKey }) {
  const currentIdx = STAGE_ORDER.indexOf(currentStage);
  return (
    <div
      className="flex items-center gap-1"
      title={`Steg ${currentIdx + 1} av 7: ${STAGE_META[currentStage].plainTitle} (${STAGE_META[currentStage].label})`}
    >
      {STAGE_ORDER.map((stage, idx) => (
        <span
          key={stage}
          className={cn(
            "h-1.5 flex-1 rounded-full transition-colors",
            idx <= currentIdx ? STAGE_META[stage].barColor : "bg-zinc-800",
          )}
        />
      ))}
    </div>
  );
}

export default function OverviewPage({ searchParams }: PageProps) {
  const data = api.gov.overview.useQuery(null);
  const { summary, latestSuccessfulSync, departments, featuredCases, parties } = data;
  const [showGuide, setShowGuide] = useState(false);
  const [showAllCases, setShowAllCases] = useState(false);

  const q = (searchParams.q ?? "").trim();
  const activeParty = (searchParams.party ?? "").trim();
  const sortKey = parseSort(searchParams.sort);
  const sortDir = searchParams.dir === "asc" ? "asc" : "desc";
  const deptView: DeptViewMode = searchParams.view === "table" ? "table" : "cards";
  const activeStage = (searchParams.stage ?? "").trim() as StageKey | "";
  const caseFilter = ((searchParams.cases ?? "all").trim() as CaseFilterMode) || "all";

  // Filter featured cases for the visual highlights section
  const filteredCases = featuredCases.filter((c: FeaturedCaseItem) => {
    if (activeStage && c.currentStage !== activeStage) return false;
    if (caseFilter === "ai" && !c.aiSummary) return false;
    if (caseFilter === "decided" && !c.decidedDate) return false;
    if (
      caseFilter === "friction" &&
      c.frictionRating !== "remarks" &&
      c.frictionRating !== "rejected"
    ) {
      return false;
    }
    return true;
  });

  const visibleCases = showAllCases ? filteredCases.slice(0, 12) : filteredCases.slice(0, 6);

  // Filter departments (searches name, code, plain-Swedish scope like "polis"/"vård"/"skatt", ministers, and latest event)
  const filteredDepartments = departments.filter((dept) => {
    if (activeParty) {
      const hasParty = dept.ministers.some(
        (m) => m.party?.toUpperCase() === activeParty.toUpperCase(),
      );
      if (!hasParty) return false;
    }
    if (q) {
      const needle = q.toLowerCase();
      const plainScope = departmentPlainScope(dept.code).toLowerCase();
      const hitDept =
        dept.name.toLowerCase().includes(needle) ||
        dept.code.toLowerCase().includes(needle) ||
        plainScope.includes(needle);
      const hitMinister = dept.ministers.some(
        (m) =>
          m.fullName.toLowerCase().includes(needle) ||
          m.roleTitle.toLowerCase().includes(needle),
      );
      const hitEvent = dept.latestEvent?.title.toLowerCase().includes(needle) ?? false;
      return hitDept || hitMinister || hitEvent;
    }
    return true;
  });

  const sortedDepartments = [...filteredDepartments].sort((a, b) => {
    const dir = sortDir === "asc" ? 1 : -1;
    const val = (row: DepartmentOverviewRow): number => {
      switch (sortKey) {
        case "chains":
          return row.kpis.pipeline.total;
        case "sla":
          return row.kpis.answerSla.avgResponseDays ?? (sortDir === "asc" ? 9999 : -1);
        case "cycle":
          return row.kpis.cycleTime.medianDays ?? (sortDir === "asc" ? 99999 : -1);
        case "activity":
          return row.kpis.sparkline.reduce((acc, p) => acc + p.count, 0);
        case "agencies":
          return row.agencyCount;
        case "name":
          return 0;
      }
    };
    if (sortKey === "name") return a.name.localeCompare(b.name, "sv") * dir;
    const diff = val(a) - val(b);
    if (diff !== 0) return diff * dir;
    return a.name.localeCompare(b.name, "sv");
  });

  const toggleSort = (key: SortKey) => {
    if (sortKey === key) {
      updateQuery(searchParams, { sort: key, dir: sortDir === "desc" ? "asc" : "desc" });
    } else {
      updateQuery(searchParams, {
        sort: key,
        dir: key === "name" || key === "sla" || key === "cycle" ? "asc" : "desc",
      });
    }
  };

  const SortIcon = ({ col }: { col: SortKey }) => {
    if (sortKey !== col) return <ArrowUpDown className="h-3 w-3 opacity-35" />;
    return sortDir === "asc" ? (
      <ArrowUp className="h-3 w-3 text-sky-400" />
    ) : (
      <ArrowDown className="h-3 w-3 text-sky-400" />
    );
  };

  const maxStageCount = Math.max(
    1,
    ...STAGE_ORDER.map((s) => summary.overallPipeline[s]),
  );

  return (
    <div className="space-y-7">
      <title>Regeringskollen — Sveriges regering i realtid</title>

      {/* Top Hero & Universal Action Row */}
      <div className="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
        <div className="max-w-2xl">
          <p className="text-[11px] font-medium uppercase tracking-widest text-sky-400/90">
            Öppen operativ lägesbild · Medborgare · Journalister · Departement
          </p>
          <h1 className="mt-1 text-2xl font-semibold tracking-tight text-foreground sm:text-3xl">
            Departement, statsråd och lagstiftnings-pipeline
          </h1>
          <p className="mt-1.5 text-sm leading-relaxed text-muted-foreground">
            Följ Sveriges regering från första utredningsuppdrag till färdig lag — med direkt
            källspårbarhet till Riksdagen och Regeringskansliet, helt utan subjektiva betyg.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setShowGuide((v) => !v)}
            aria-expanded={showGuide}
            className={cn(
              "inline-flex items-center gap-1.5 rounded-md border px-3 py-1.5 text-xs font-medium transition-colors",
              showGuide
                ? "border-sky-400/50 bg-sky-500/15 text-sky-200"
                : "border-border bg-card text-foreground/90 hover:border-foreground/25",
            )}
          >
            <HelpCircle className="h-3.5 w-3.5 text-sky-400" />
            Så funkar det (30 sek)
          </button>

          {latestSuccessfulSync && (
            <a
              href="/status"
              className="inline-flex items-center gap-2 rounded-md border border-border bg-card px-3 py-1.5 text-xs text-muted-foreground transition-colors hover:border-foreground/20 hover:text-foreground"
            >
              <span
                className={cn(
                  "rounded border px-1.5 py-0.5 text-[10px] font-medium",
                  syncStatusClass(latestSuccessfulSync.status),
                )}
              >
                {syncStatusLabel(latestSuccessfulSync.status)}
              </span>
              <span className="font-mono-nums">
                {formatTimestampSv(latestSuccessfulSync.finishedAt ?? latestSuccessfulSync.startedAt)}
              </span>
            </a>
          )}

          <a
            href="/org"
            className="inline-flex items-center gap-1.5 rounded-md border border-sky-500/35 bg-sky-500/10 px-3 py-1.5 text-xs font-medium text-sky-200 transition-colors hover:bg-sky-500/20"
          >
            <Building2 className="h-3.5 w-3.5" />
            Org Chart
          </a>
        </div>
      </div>

      {/* Collapsible 30-Second Plain-Swedish Guide */}
      {showGuide && (
        <section
          aria-label="Snabbguide till hur Sveriges regering fungerar"
          className="rounded-xl border border-sky-500/30 bg-sky-500/[0.05] p-4"
        >
          <div className="flex items-center justify-between">
            <h2 className="text-xs font-semibold uppercase tracking-wider text-sky-300">
              Snabbguide — så läser du lägesbilden
            </h2>
            <button
              type="button"
              onClick={() => setShowGuide(false)}
              className="rounded p-1 text-muted-foreground hover:bg-accent hover:text-foreground"
              aria-label="Stäng snabbguide"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
          <div className="mt-3 grid grid-cols-1 gap-3 text-xs md:grid-cols-2 lg:grid-cols-4">
            <div className="rounded-lg border border-border/80 bg-card/80 p-3">
              <p className="font-semibold text-foreground">1. Regeringen föreslår, riksdagen beslutar</p>
              <p className="mt-1 leading-relaxed text-muted-foreground">
                Regeringen utreder och skriver lagförslag (propositioner). Riksdagens utskott och
                kammare debatterar och röstar ja eller nej i ett betänkande.
              </p>
            </div>
            <div className="rounded-lg border border-border/80 bg-card/80 p-3">
              <p className="font-semibold text-foreground">2. Inget ministerstyre (RF 12:2)</p>
              <p className="mt-1 leading-relaxed text-muted-foreground">
                En minister leder sitt departement, men får aldrig lägga sig i enskilda beslut hos
                myndigheter som Polisen eller Skatteverket. De styrs av hela regeringen kollektivt.
              </p>
            </div>
            <div className="rounded-lg border border-border/80 bg-card/80 p-3">
              <p className="font-semibold text-foreground">3. Svars-SLA (frågor i riksdagen)</p>
              <p className="mt-1 leading-relaxed text-muted-foreground">
                Riksdagsledamöter ställer skriftliga frågor och interpellationer till statsråd. Vi
                mäter hur många dagar det tar att svara och hur stor andel som besvaras inom 14 dagar.
              </p>
            </div>
            <div className="rounded-lg border border-border/80 bg-card/80 p-3">
              <p className="font-semibold text-foreground">4. Ledtid &amp; friktion</p>
              <p className="mt-1 leading-relaxed text-muted-foreground">
                Ledtid är mediantiden från första länkade dokument till riksdagsbeslut. Friktion
                visar sakligt om utskott/Lagråd tillstyrkte, lämnade anmärkning eller avslog.
              </p>
            </div>
          </div>
        </section>
      )}

      {/* Compact Executive Pulse Strip (4 Clear Numbers) */}
      <section aria-label="Nyckeltal" className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <a
          href="/org"
          className="group rounded-lg border border-border bg-card/80 p-4 transition-colors hover:border-foreground/25"
        >
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Regeringen &amp; myndigheter</span>
            <Users className="h-3.5 w-3.5 text-sky-400/80" />
          </div>
          <div className="mt-1.5 flex items-baseline gap-2">
            <span className="font-mono-nums text-2xl font-semibold text-foreground">
              {summary.activeMinisters}
            </span>
            <span className="text-xs text-muted-foreground">statsråd</span>
          </div>
          <p className="mt-1 text-[11px] text-muted-foreground">
            {summary.activeDepartments} departement · {summary.totalAgencies} fristående myndigheter
          </p>
        </a>

        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Aktiva &amp; beslutade ärenden</span>
            <Sparkles className="h-3.5 w-3.5 text-indigo-400/80" />
          </div>
          <div className="mt-1.5 flex items-baseline gap-2">
            <span className="font-mono-nums text-2xl font-semibold text-foreground">
              {summary.totalChains}
            </span>
            <span className="text-xs text-muted-foreground">lagstiftningskedjor</span>
          </div>
          <p className="mt-1 font-mono-nums text-[11px] text-muted-foreground">
            {summary.totalDocuments} källdokument från Riksdagen &amp; Regeringen
          </p>
        </div>

        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Tid till riksdagsbeslut (median)</span>
            <Clock className="h-3.5 w-3.5 text-amber-400/80" />
          </div>
          <div className="mt-1.5 flex items-baseline gap-1.5">
            {summary.overallCycleTime.medianDays !== null ? (
              <>
                <span className="font-mono-nums text-2xl font-semibold text-foreground">
                  {formatNumberSv(summary.overallCycleTime.medianDays, 0)}
                </span>
                <span className="text-xs text-muted-foreground">dagar</span>
              </>
            ) : (
              <span className="text-sm font-medium text-muted-foreground">
                Otillräckligt underlag
              </span>
            )}
          </div>
          <p className="mt-1 font-mono-nums text-[11px] text-muted-foreground">
            Avslutade flerstegskedjor (n={summary.overallCycleTime.sampleSize}) ·{" "}
            {summary.overallFriction.approved} tillstyrkta
          </p>
        </div>

        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Svarstid på riksdagsfrågor</span>
            <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400/80" />
          </div>
          <div className="mt-1.5 flex items-baseline gap-2">
            {summary.overallAnswerSla.avgResponseDays !== null ? (
              <>
                <span className="font-mono-nums text-2xl font-semibold text-foreground">
                  {formatNumberSv(summary.overallAnswerSla.avgResponseDays, 1)} d
                </span>
                {summary.overallAnswerSla.within14DaysPct !== null && (
                  <span className="font-mono-nums text-xs text-emerald-400">
                    {formatNumberSv(summary.overallAnswerSla.within14DaysPct, 0)} % ≤14d
                  </span>
                )}
              </>
            ) : (
              <span className="text-sm font-medium text-muted-foreground">Ingen data</span>
            )}
          </div>
          <p className="mt-1 font-mono-nums text-[11px] text-muted-foreground">
            {summary.overallAnswerSla.answeredCount} besvarade ·{" "}
            {summary.overallAnswerSla.unansweredCount} väntar på svar
          </p>
        </div>
      </section>

      {/* VISUAL SECTION 1: Interactive 7-Step Legislative Flow ("Så blir en idé till lag") */}
      <section
        aria-label="Lagstiftningsprocessen steg för steg"
        className="rounded-xl border border-border bg-card/75 p-4 sm:p-5"
      >
        <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
          <div>
            <h2 className="text-sm font-semibold text-foreground">
              Så blir en idé till lag — hela regeringens arbetsflöde just nu
            </h2>
            <p className="mt-0.5 text-xs text-muted-foreground">
              Klicka på valfritt steg för att se aktuella förslag och beslut i just den fasen.
            </p>
          </div>
          {activeStage && (
            <button
              type="button"
              onClick={() => updateQuery(searchParams, { stage: null })}
              className="inline-flex items-center gap-1 self-start rounded-md border border-border bg-background/70 px-2.5 py-1 text-xs text-muted-foreground hover:text-foreground"
            >
              <X className="h-3 w-3" />
              Visa alla 7 steg ({summary.totalChains})
            </button>
          )}
        </div>

        {/* Connected 7-step flow */}
        <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-4 lg:grid-cols-7">
          {STAGE_ORDER.map((stage, idx) => {
            const meta = STAGE_META[stage];
            const count = summary.overallPipeline[stage];
            const isSelected = activeStage === stage;
            const barPct = Math.max(8, Math.round((count / maxStageCount) * 100));
            return (
              <button
                key={stage}
                type="button"
                onClick={() =>
                  updateQuery(searchParams, { stage: isSelected ? null : stage })
                }
                className={cn(
                  "group relative flex flex-col justify-between rounded-lg border p-3 text-left transition-all",
                  isSelected
                    ? "border-sky-400/70 bg-sky-500/15 ring-1 ring-sky-400/35"
                    : "border-border bg-background/60 hover:border-foreground/25 hover:bg-accent/40",
                )}
              >
                <div>
                  <div className="flex items-center justify-between gap-1">
                    <span className="inline-flex items-center gap-1 font-mono-nums text-[10px] font-semibold text-muted-foreground">
                      <span className={cn("h-2 w-2 rounded-full", meta.barColor)} />
                      {meta.step}. {meta.short}
                    </span>
                    {idx < STAGE_ORDER.length - 1 && (
                      <ChevronRight className="hidden h-3 w-3 text-muted-foreground/40 lg:block" />
                    )}
                  </div>
                  <div className="mt-1 text-xs font-semibold text-foreground">
                    {meta.plainTitle}
                  </div>
                  <p className="mt-0.5 text-[10px] leading-snug text-muted-foreground">
                    {meta.plainHint}
                  </p>
                </div>

                <div className="mt-3">
                  <div className="flex items-baseline justify-between">
                    <span className="font-mono-nums text-lg font-semibold text-foreground">
                      {count}
                    </span>
                    <span className="text-[10px] text-muted-foreground">ärenden</span>
                  </div>
                  <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                    <div
                      style={{ width: `${barPct}%` }}
                      className={cn("h-full rounded-full transition-all", meta.barColor)}
                    />
                  </div>
                </div>
              </button>
            );
          })}
        </div>

        {/* VISUAL SECTION 2: Plain-Swedish Case Cards directly tied to the 7-step flow */}
        <div className="mt-5 border-t border-border/80 pt-4">
          <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
            <div className="flex flex-wrap items-center gap-2">
              <h3 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                {activeStage
                  ? `Ärenden i steg ${STAGE_META[activeStage].step}: ${STAGE_META[activeStage].plainTitle} (${filteredCases.length})`
                  : `Aktuella lagförslag & beslut på ren svenska (${filteredCases.length})`}
              </h3>
            </div>

            <div className="flex flex-wrap items-center gap-1" role="group" aria-label="Filtrera ärenden">
              {(
                [
                  ["all", "Alla"],
                  ["ai", "AI-sammanfattade"],
                  ["decided", "Beslutade"],
                  ["friction", "Med anmärkning/avslag"],
                ] as const
              ).map(([key, label]) => (
                <button
                  key={key}
                  type="button"
                  onClick={() =>
                    updateQuery(searchParams, { cases: key === "all" ? null : key })
                  }
                  className={cn(
                    "rounded-md border px-2 py-1 text-[11px] font-medium transition-colors",
                    caseFilter === key
                      ? "border-sky-500/40 bg-sky-500/15 text-sky-200"
                      : "border-transparent text-muted-foreground hover:bg-accent/50 hover:text-foreground",
                  )}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          {visibleCases.length === 0 ? (
            <p className="mt-3 rounded-lg border border-dashed border-border p-4 text-center text-xs text-muted-foreground">
              Inga ärenden i den synkade databasen matchar det valda filtret.
            </p>
          ) : (
            <>
              <div className="mt-3 grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
                {visibleCases.map((item) => (
                  <a
                    key={item.id}
                    href={`/arende/${item.slug}`}
                    className="group flex flex-col justify-between rounded-lg border border-border bg-background/70 p-3.5 transition-all hover:border-sky-500/45 hover:bg-accent/35"
                  >
                    <div>
                      <div className="flex flex-wrap items-center justify-between gap-1.5">
                        <div className="flex flex-wrap items-center gap-1.5">
                          {item.departmentCode && (
                            <span className="rounded border border-border bg-muted/70 px-1.5 py-0.5 font-mono-nums text-[10px] font-semibold text-foreground">
                              {item.departmentCode}
                            </span>
                          )}
                          <span
                            className={cn(
                              "rounded border px-1.5 py-0.5 text-[10px] font-medium",
                              STAGE_META[item.currentStage].badgeClass,
                            )}
                          >
                            {STAGE_META[item.currentStage].plainTitle}
                          </span>
                        </div>
                        {item.frictionRating && <FrictionBadge rating={item.frictionRating} />}
                      </div>

                      <h4 className="mt-2 line-clamp-2 text-sm font-semibold leading-snug text-foreground group-hover:text-sky-200">
                        {item.aiHeadline ?? item.title}
                      </h4>

                      {item.aiSummary ? (
                        <p className="mt-1.5 line-clamp-3 text-xs leading-relaxed text-muted-foreground">
                          {item.aiSummary}
                        </p>
                      ) : (
                        <p className="mt-1.5 line-clamp-2 text-xs text-muted-foreground/80">
                          {item.departmentName ?? "Regeringskansliet"} ·{" "}
                          {item.primaryCode ?? STAGE_META[item.currentStage].label}
                        </p>
                      )}
                    </div>

                    <div className="mt-3 space-y-2 border-t border-border/60 pt-2.5">
                      <MiniStageProgress currentStage={item.currentStage} />
                      <div className="flex items-center justify-between text-[10px] text-muted-foreground">
                        <span className="font-mono-nums">
                          {item.primaryCode ?? `${item.documentCount} dok`} · {item.latestDate}
                        </span>
                        <span className="inline-flex items-center gap-0.5 font-medium text-sky-400">
                          Tidslinje
                          <ArrowRight className="h-3 w-3 transition-transform group-hover:translate-x-0.5" />
                        </span>
                      </div>
                    </div>
                  </a>
                ))}
              </div>

              {filteredCases.length > 6 && (
                <div className="mt-3 text-center">
                  <button
                    type="button"
                    onClick={() => setShowAllCases((v) => !v)}
                    className="rounded-md border border-border bg-background/60 px-3 py-1.5 text-xs text-muted-foreground hover:border-foreground/25 hover:text-foreground"
                  >
                    {showAllCases
                      ? "Visa färre ärenden"
                      : `Visa fler ärenden (${Math.min(12, filteredCases.length)} av ${filteredCases.length})`}
                  </button>
                </div>
              )}
            </>
          )}
        </div>
      </section>

      {/* SECTION 3: Ministries & Ministers — Card View (Simple) OR KPI Table (Deep Comparison) */}
      <section className="space-y-3">
        <div className="flex flex-col gap-3 rounded-lg border border-border bg-card/65 p-3 lg:flex-row lg:items-center lg:justify-between">
          <div className="flex flex-1 flex-wrap items-center gap-2">
            <div className="relative min-w-[240px] flex-1 sm:max-w-sm">
              <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
              <input
                type="search"
                aria-label="Sök departement eller statsråd"
                placeholder="Sök ämne (t.ex. polis, vård, skatt), departement eller statsråd…"
                value={q}
                onChange={(e) => updateQuery(searchParams, { q: e.target.value || null })}
                className="h-8 w-full rounded-md border border-input bg-background/80 pr-3 pl-8 text-xs text-foreground placeholder:text-muted-foreground focus:border-sky-500/60 focus:outline-none"
              />
            </div>

            <div className="flex flex-wrap items-center gap-1" role="group" aria-label="Partifilter">
              <button
                type="button"
                onClick={() => updateQuery(searchParams, { party: null })}
                className={cn(
                  "rounded-md border px-2 py-1 text-[11px] font-medium transition-colors",
                  !activeParty
                    ? "border-foreground/25 bg-accent text-foreground"
                    : "border-transparent text-muted-foreground hover:bg-accent/50 hover:text-foreground",
                )}
              >
                Alla partier
              </button>
              {parties.map((party) => {
                const selected = activeParty.toUpperCase() === party.toUpperCase();
                return (
                  <button
                    key={party}
                    type="button"
                    onClick={() =>
                      updateQuery(searchParams, { party: selected ? null : party })
                    }
                    className={cn(
                      "inline-flex items-center gap-1.5 rounded-md border px-2 py-1 text-[11px] font-medium transition-colors",
                      selected
                        ? "border-sky-500/40 bg-sky-500/15 text-sky-200"
                        : "border-border/70 bg-background/40 text-muted-foreground hover:border-foreground/20 hover:text-foreground",
                    )}
                  >
                    <span className={cn("h-1.5 w-1.5 rounded-full", partyDotColor(party))} />
                    {party}
                  </button>
                );
              })}
            </div>
          </div>

          {/* View Switcher: Simple Cards vs Dense KPI Table */}
          <div
            className="inline-flex self-start rounded-md border border-border bg-background/70 p-0.5 text-xs lg:self-auto"
            role="tablist"
            aria-label="Visningsläge för departement"
          >
            <button
              type="button"
              role="tab"
              aria-selected={deptView === "cards"}
              onClick={() => updateQuery(searchParams, { view: null })}
              className={cn(
                "inline-flex items-center gap-1.5 rounded px-2.5 py-1 text-[11px] font-medium transition-colors",
                deptView === "cards"
                  ? "bg-accent text-foreground"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              <LayoutGrid className="h-3.5 w-3.5" />
              Överblickskort
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={deptView === "table"}
              onClick={() => updateQuery(searchParams, { view: "table" })}
              className={cn(
                "inline-flex items-center gap-1.5 rounded px-2.5 py-1 text-[11px] font-medium transition-colors",
                deptView === "table"
                  ? "bg-accent text-foreground"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              <Table2 className="h-3.5 w-3.5" />
              KPI-tabell
            </button>
          </div>
        </div>

        {deptView === "cards" ? (
          /* SIMPLE VISUAL CARDS VIEW (Great for Citizens, Ministers & Quick Scanning) */
          sortedDepartments.length === 0 ? (
            <div className="rounded-lg border border-dashed border-border bg-card/40 p-10 text-center text-xs text-muted-foreground">
              Inga departement matchade sökningen.
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-3.5 md:grid-cols-2 xl:grid-cols-3">
              {sortedDepartments.map((dept) => {
                const unanswered = dept.kpis.answerSla.unansweredCount;
                return (
                  <article
                    key={dept.id}
                    className="flex flex-col justify-between rounded-xl border border-border bg-card/80 p-4 transition-colors hover:border-foreground/25"
                  >
                    <div>
                      <div className="flex items-start justify-between gap-2">
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <span className="rounded border border-border bg-muted/70 px-1.5 py-0.5 font-mono-nums text-[10px] font-semibold text-foreground">
                              {dept.code}
                            </span>
                            <a
                              href={`/org?dept=${encodeURIComponent(dept.slug)}`}
                              className="truncate text-sm font-semibold text-foreground hover:text-sky-300"
                            >
                              {dept.name}
                            </a>
                          </div>
                          <p className="mt-1 text-xs text-muted-foreground">
                            {departmentPlainScope(dept.code)}
                          </p>
                        </div>
                        <ActivitySparkline points={dept.kpis.sparkline} width={64} height={20} />
                      </div>

                      {/* Ministers */}
                      <div className="mt-3 flex flex-wrap gap-1.5">
                        {dept.ministers.map((m) => (
                          <a
                            key={m.id}
                            href={`/minister/${m.slug}`}
                            className="inline-flex items-center gap-1.5 rounded-md border border-border/80 bg-background/70 px-2 py-1 text-[11px] text-foreground transition-colors hover:border-sky-500/45 hover:bg-sky-500/10 hover:text-sky-200"
                          >
                            {m.portraitUrl ? (
                              <img
                                src={m.portraitUrl}
                                alt=""
                                className="h-4 w-4 rounded-full object-cover"
                                loading="lazy"
                              />
                            ) : (
                              <span className="flex h-4 w-4 items-center justify-center rounded-full bg-muted text-[8px] font-semibold">
                                {initialsFromName(m.fullName)}
                              </span>
                            )}
                            <span
                              className={cn("h-1.5 w-1.5 rounded-full", partyDotColor(m.party))}
                            />
                            <span className="font-medium">{m.fullName}</span>
                          </a>
                        ))}
                      </div>

                      {/* Clear 3-metric operational strip */}
                      <div className="mt-3.5 grid grid-cols-3 gap-2 rounded-lg border border-border/70 bg-background/55 p-2.5 font-mono-nums">
                        <div>
                          <div className="font-sans text-[10px] text-muted-foreground">
                            Lagförslag
                          </div>
                          <div className="mt-0.5 text-sm font-semibold text-foreground">
                            {dept.kpis.pipeline.total}
                          </div>
                        </div>
                        <div>
                          <div className="font-sans text-[10px] text-muted-foreground">
                            Svarstid
                          </div>
                          <div className="mt-0.5 text-sm font-semibold text-foreground">
                            {dept.kpis.answerSla.avgResponseDays !== null
                              ? `${formatNumberSv(dept.kpis.answerSla.avgResponseDays, 1)} d`
                              : "—"}
                          </div>
                          {unanswered > 0 && (
                            <div className="font-sans text-[10px] text-amber-300/90">
                              {unanswered} obesv.
                            </div>
                          )}
                        </div>
                        <div>
                          <div className="font-sans text-[10px] text-muted-foreground">
                            Myndigheter
                          </div>
                          <div className="mt-0.5 text-sm font-semibold text-amber-300/90">
                            {dept.agencyCount} st
                          </div>
                        </div>
                      </div>

                      <div className="mt-2.5 flex items-center justify-between text-[11px]">
                        <PipelineBar pipeline={dept.kpis.pipeline} />
                        <FrictionDistributionBar friction={dept.kpis.friction} />
                      </div>
                    </div>

                    {/* Latest event footer */}
                    <div className="mt-3 border-t border-border/70 pt-2.5">
                      {dept.latestEvent ? (
                        <div className="flex items-start justify-between gap-2">
                          <div className="min-w-0">
                            <span className="font-mono-nums text-[10px] text-muted-foreground">
                              Senast {dept.latestEvent.publishedDate} ·{" "}
                              {dept.latestEvent.canonicalCode ??
                                docTypeLabel(dept.latestEvent.docType)}
                            </span>
                            {dept.latestEvent.chainSlug ? (
                              <a
                                href={`/arende/${dept.latestEvent.chainSlug}`}
                                className="mt-0.5 block line-clamp-1 text-xs text-foreground/90 hover:text-sky-300 hover:underline"
                              >
                                {dept.latestEvent.title}
                              </a>
                            ) : (
                              <a
                                href={dept.latestEvent.sourceUrl}
                                target="_blank"
                                rel="noreferrer"
                                className="mt-0.5 block line-clamp-1 text-xs text-foreground/85 hover:text-sky-300"
                              >
                                {dept.latestEvent.title}
                              </a>
                            )}
                          </div>
                        </div>
                      ) : (
                        <span className="text-[11px] text-muted-foreground/70">
                          Samordnande roll utan egna lagförslag i urvalet
                        </span>
                      )}
                    </div>
                  </article>
                );
              })}
            </div>
          )
        ) : (
          /* DENSE SORTABLE KPI TABLE VIEW (For Journalists, Analysts & Peer Benchmarking) */
          <div className="overflow-hidden rounded-lg border border-border bg-card/70">
            <div className="overflow-x-auto">
              <table className="w-full border-collapse text-left text-xs">
                <thead>
                  <tr className="border-b border-border bg-muted/30 text-[11px] font-medium text-muted-foreground">
                    <th className="px-4 py-2.5">
                      <button
                        type="button"
                        onClick={() => toggleSort("name")}
                        className="inline-flex items-center gap-1 hover:text-foreground"
                      >
                        Departement &amp; aktiva statsråd
                        <SortIcon col="name" />
                      </button>
                    </th>
                    <th className="px-3 py-2.5">
                      <button
                        type="button"
                        onClick={() => toggleSort("chains")}
                        className="inline-flex items-center gap-1 hover:text-foreground"
                      >
                        Pipeline
                        <SortIcon col="chains" />
                      </button>
                    </th>
                    <th className="px-3 py-2.5">
                      <button
                        type="button"
                        onClick={() => toggleSort("cycle")}
                        className="inline-flex items-center gap-1 hover:text-foreground"
                      >
                        Ledtid
                        <SortIcon col="cycle" />
                      </button>
                    </th>
                    <th className="px-3 py-2.5">
                      <button
                        type="button"
                        onClick={() => toggleSort("sla")}
                        className="inline-flex items-center gap-1 hover:text-foreground"
                      >
                        Svars-SLA
                        <SortIcon col="sla" />
                      </button>
                    </th>
                    <th className="px-3 py-2.5">Friktion</th>
                    <th className="px-3 py-2.5">
                      <button
                        type="button"
                        onClick={() => toggleSort("activity")}
                        className="inline-flex items-center gap-1 hover:text-foreground"
                      >
                        Aktivitet (12 v)
                        <SortIcon col="activity" />
                      </button>
                    </th>
                    <th className="px-3 py-2.5">
                      <button
                        type="button"
                        onClick={() => toggleSort("agencies")}
                        className="inline-flex items-center gap-1 hover:text-foreground"
                      >
                        Mynd.
                        <SortIcon col="agencies" />
                      </button>
                    </th>
                    <th className="px-4 py-2.5">Senaste händelse</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border/70">
                  {sortedDepartments.length === 0 ? (
                    <tr>
                      <td colSpan={8} className="px-4 py-10 text-center text-muted-foreground">
                        Inga departement matchade filtret.
                      </td>
                    </tr>
                  ) : (
                    sortedDepartments.map((dept) => (
                      <tr
                        key={dept.id}
                        className="align-top transition-colors hover:bg-accent/30"
                      >
                        <td className="min-w-[270px] px-4 py-3">
                          <div className="flex items-center gap-2">
                            <span className="rounded border border-border bg-muted/60 px-1.5 py-0.5 font-mono-nums text-[10px] font-semibold text-foreground">
                              {dept.code}
                            </span>
                            <a
                              href={`/org?dept=${encodeURIComponent(dept.slug)}`}
                              className="font-medium text-foreground hover:text-sky-300"
                            >
                              {dept.name}
                            </a>
                          </div>
                          <p className="mt-0.5 text-[11px] text-muted-foreground">
                            {departmentPlainScope(dept.code)}
                          </p>
                          <div className="mt-2 flex flex-wrap gap-1.5">
                            {dept.ministers.map((m) => (
                              <a
                                key={m.id}
                                href={`/minister/${m.slug}`}
                                className="inline-flex items-center gap-1.5 rounded-md border border-border/80 bg-background/70 px-2 py-0.5 text-[11px] text-foreground/90 transition-colors hover:border-sky-500/40 hover:bg-sky-500/10 hover:text-sky-200"
                              >
                                <span
                                  className={cn(
                                    "h-1.5 w-1.5 rounded-full",
                                    partyDotColor(m.party),
                                  )}
                                />
                                <span className="font-medium">{m.fullName}</span>
                                {m.party && (
                                  <span className="text-[10px] text-muted-foreground">
                                    ({m.party})
                                  </span>
                                )}
                              </a>
                            ))}
                          </div>
                        </td>

                        <td className="whitespace-nowrap px-3 py-3">
                          <PipelineBar pipeline={dept.kpis.pipeline} />
                          <div className="mt-1 font-mono-nums text-[10px] text-muted-foreground">
                            {dept.kpis.pipeline.prop} prop · {dept.kpis.pipeline.bet} bet ·{" "}
                            {dept.kpis.pipeline.sou + dept.kpis.pipeline.remiss} förstadier
                          </div>
                        </td>

                        <td className="whitespace-nowrap px-3 py-3">
                          {dept.kpis.cycleTime.medianDays !== null ? (
                            <div>
                              <span className="font-mono-nums font-medium text-foreground">
                                {formatNumberSv(dept.kpis.cycleTime.medianDays, 0)} d
                              </span>
                              <div className="font-mono-nums text-[10px] text-muted-foreground">
                                n={dept.kpis.cycleTime.sampleSize}
                              </div>
                            </div>
                          ) : (
                            <span
                              className="text-[11px] text-muted-foreground/70"
                              title={`Kräver minst ${dept.kpis.cycleTime.minSampleSize} avslutade flerstegskedjor (nu n=${dept.kpis.cycleTime.sampleSize})`}
                            >
                              Otillr. (n={dept.kpis.cycleTime.sampleSize})
                            </span>
                          )}
                        </td>

                        <td className="whitespace-nowrap px-3 py-3">
                          {dept.kpis.answerSla.avgResponseDays !== null ? (
                            <div>
                              <span className="font-mono-nums font-medium text-foreground">
                                {formatNumberSv(dept.kpis.answerSla.avgResponseDays, 1)} d
                              </span>
                              <div className="font-mono-nums text-[10px] text-emerald-400/90">
                                {dept.kpis.answerSla.within14DaysPct !== null
                                  ? `${formatNumberSv(dept.kpis.answerSla.within14DaysPct, 0)} % ≤14d`
                                  : "—"}
                                <span className="text-muted-foreground">
                                  {" "}
                                  ({dept.kpis.answerSla.answeredCount}/
                                  {dept.kpis.answerSla.totalQuestions})
                                </span>
                              </div>
                            </div>
                          ) : (
                            <span className="text-[11px] text-muted-foreground/70">
                              {dept.kpis.answerSla.totalQuestions > 0
                                ? `${dept.kpis.answerSla.unansweredCount} obesv.`
                                : "Ingen data"}
                            </span>
                          )}
                        </td>

                        <td className="whitespace-nowrap px-3 py-3">
                          <FrictionDistributionBar friction={dept.kpis.friction} />
                        </td>

                        <td className="whitespace-nowrap px-3 py-3">
                          <ActivitySparkline points={dept.kpis.sparkline} />
                        </td>

                        <td className="whitespace-nowrap px-3 py-3 font-mono-nums text-muted-foreground">
                          {dept.agencyCount}
                        </td>

                        <td className="min-w-[230px] max-w-[310px] px-4 py-3">
                          {dept.latestEvent ? (
                            <div className="space-y-1">
                              <div className="flex items-center gap-1.5">
                                <span
                                  className={cn(
                                    "rounded border px-1.5 py-0.2 text-[10px] font-medium",
                                    docTypeBadgeClass(dept.latestEvent.docType),
                                  )}
                                >
                                  {dept.latestEvent.canonicalCode ??
                                    docTypeLabel(dept.latestEvent.docType)}
                                </span>
                                <span className="font-mono-nums text-[10px] text-muted-foreground">
                                  {dept.latestEvent.publishedDate}
                                </span>
                              </div>
                              {dept.latestEvent.chainSlug ? (
                                <a
                                  href={`/arende/${dept.latestEvent.chainSlug}`}
                                  className="line-clamp-2 text-[11px] leading-snug text-foreground/90 hover:text-sky-300 hover:underline"
                                >
                                  {dept.latestEvent.title}
                                </a>
                              ) : (
                                <a
                                  href={dept.latestEvent.sourceUrl}
                                  target="_blank"
                                  rel="noreferrer"
                                  className="inline-flex items-start gap-1 text-[11px] leading-snug text-foreground/85 hover:text-sky-300"
                                >
                                  <span className="line-clamp-2">{dept.latestEvent.title}</span>
                                  <ExternalLink className="mt-0.5 h-3 w-3 shrink-0 opacity-60" />
                                </a>
                              )}
                            </div>
                          ) : (
                            <span className="text-[11px] text-muted-foreground/70">
                              Inga indexerade händelser
                            </span>
                          )}
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </div>
        )}
      </section>
    </div>
  );
}
