import {
  ArrowDown,
  ArrowUp,
  ArrowUpDown,
  Building2,
  CheckCircle2,
  Clock,
  ExternalLink,
  GitBranch,
  Search,
  Sparkles,
  Users,
} from "lucide-react";
import { api, navigate, type DepartmentOverviewRow, type PageProps } from "northstack";
import { cn } from "@/lib/utils";
import { FrictionDistributionBar } from "./components/friction-pill";
import {
  STAGE_META,
  STAGE_ORDER,
  docTypeBadgeClass,
  docTypeLabel,
  formatNumberSv,
  formatTimestampSv,
  partyDotColor,
  syncStatusClass,
  syncStatusLabel,
} from "./components/labels";
import { PipelineBar } from "./components/pipeline-bar";
import { ActivitySparkline } from "./components/sparkline";

type SortKey = "chains" | "sla" | "cycle" | "activity" | "agencies" | "name";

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
    if (!val) {
      next.delete(key);
    } else {
      next.set(key, val);
    }
  }
  const qs = next.toString();
  navigate(qs ? `/?${qs}` : "/", { replace: true });
}

export default function OverviewPage({ searchParams }: PageProps) {
  const data = api.gov.overview.useQuery(null);
  const { summary, latestSuccessfulSync, departments, parties } = data;

  const q = (searchParams.q ?? "").trim();
  const activeParty = (searchParams.party ?? "").trim();
  const sortKey = parseSort(searchParams.sort);
  const sortDir = searchParams.dir === "asc" ? "asc" : "desc";

  const filtered = departments.filter((dept) => {
    if (activeParty) {
      const hasParty = dept.ministers.some(
        (m) => m.party?.toUpperCase() === activeParty.toUpperCase(),
      );
      if (!hasParty) return false;
    }
    if (q) {
      const needle = q.toLowerCase();
      const hitDept =
        dept.name.toLowerCase().includes(needle) ||
        dept.code.toLowerCase().includes(needle);
      const hitMinister = dept.ministers.some(
        (m) =>
          m.fullName.toLowerCase().includes(needle) ||
          m.roleTitle.toLowerCase().includes(needle),
      );
      const hitEvent =
        dept.latestEvent?.title.toLowerCase().includes(needle) ?? false;
      return hitDept || hitMinister || hitEvent;
    }
    return true;
  });

  const sorted = [...filtered].sort((a, b) => {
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

    if (sortKey === "name") {
      return a.name.localeCompare(b.name, "sv") * dir;
    }
    const diff = val(a) - val(b);
    if (diff !== 0) return diff * dir;
    return a.name.localeCompare(b.name, "sv");
  });

  const toggleSort = (key: SortKey) => {
    if (sortKey === key) {
      updateQuery(searchParams, {
        sort: key,
        dir: sortDir === "desc" ? "asc" : "desc",
      });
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

  return (
    <div className="space-y-6">
      <title>Regeringskollen — Översikt</title>

      {/* Top Page Header */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <p className="text-[11px] font-medium uppercase tracking-widest text-muted-foreground">
            Operativ organisationsöversikt · Sveriges regering
          </p>
          <h1 className="mt-1 text-2xl font-semibold tracking-tight text-foreground">
            Departement, statsråd och lagstiftnings-pipeline
          </h1>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {latestSuccessfulSync ? (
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
                Synk {formatTimestampSv(latestSuccessfulSync.finishedAt ?? latestSuccessfulSync.startedAt)}
              </span>
              <span className="text-[10px] uppercase text-muted-foreground/70">
                ({latestSuccessfulSync.mode})
              </span>
            </a>
          ) : (
            <a
              href="/status"
              className="inline-flex items-center gap-2 rounded-md border border-amber-500/30 bg-amber-500/10 px-3 py-1.5 text-xs text-amber-300"
            >
              Ingen slutförd datasynk registrerad ännu →
            </a>
          )}
          <a
            href="/org"
            className="inline-flex items-center gap-1.5 rounded-md border border-sky-500/30 bg-sky-500/10 px-3 py-1.5 text-xs font-medium text-sky-300 transition-colors hover:bg-sky-500/20"
          >
            <Building2 className="h-3.5 w-3.5" />
            Öppna Org Chart
          </a>
        </div>
      </div>

      {/* Top KPI Summary Strip */}
      <section aria-label="Nyckeltal" className="grid grid-cols-2 gap-3 lg:grid-cols-5">
        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Organisation</span>
            <Users className="h-3.5 w-3.5 text-muted-foreground/70" />
          </div>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono-nums text-2xl font-semibold text-foreground">
              {summary.activeMinisters}
            </span>
            <span className="text-xs text-muted-foreground">statsråd</span>
          </div>
          <p className="mt-1 font-mono-nums text-[11px] text-muted-foreground">
            {summary.activeDepartments} departement · {summary.activeStateSecretaries} statssekr.
          </p>
        </div>

        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Lagstiftningskedjor</span>
            <GitBranch className="h-3.5 w-3.5 text-sky-400/80" />
          </div>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono-nums text-2xl font-semibold text-foreground">
              {summary.totalChains}
            </span>
            <span className="text-xs text-muted-foreground">spårade ärenden</span>
          </div>
          <p className="mt-1 font-mono-nums text-[11px] text-muted-foreground">
            {summary.totalDocuments} källdokument indexerade
          </p>
        </div>

        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Ledtid (median)</span>
            <Clock className="h-3.5 w-3.5 text-indigo-400/80" />
          </div>
          <div className="mt-2 flex items-baseline gap-1.5">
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
            Baserat på n={summary.overallCycleTime.sampleSize} avslutade flerstegskedjor
          </p>
        </div>

        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Svars-SLA (Fr / IP)</span>
            <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400/80" />
          </div>
          <div className="mt-2 flex items-baseline gap-2">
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
            {summary.overallAnswerSla.unansweredCount} obesvarade
          </p>
        </div>

        <div className="col-span-2 rounded-lg border border-border bg-card/80 p-4 lg:col-span-1">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Fristående myndigheter</span>
            <Sparkles className="h-3.5 w-3.5 text-amber-400/80" />
          </div>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono-nums text-2xl font-semibold text-foreground">
              {summary.totalAgencies}
            </span>
            <span className="text-xs text-muted-foreground">kollektivt styrda</span>
          </div>
          <p className="mt-1 font-mono-nums text-[11px] text-muted-foreground">
            Friktion: {summary.overallFriction.approved} tillstyrkt ·{" "}
            {summary.overallFriction.remarks} anm. · {summary.overallFriction.rejected} avslag
          </p>
        </div>
      </section>

      {/* Filter + Legend Toolbar */}
      <section className="flex flex-col gap-3 rounded-lg border border-border bg-card/60 p-3 md:flex-row md:items-center md:justify-between">
        <div className="flex flex-1 flex-wrap items-center gap-2">
          <div className="relative min-w-[220px] flex-1 sm:max-w-xs">
            <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
            <input
              type="search"
              aria-label="Sök departement eller statsråd"
              placeholder="Sök departement, statsråd eller händelse…"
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

        {/* Pipeline Stage Color Legend */}
        <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1 text-[10px] text-muted-foreground">
          {STAGE_ORDER.map((s) => (
            <span key={s} className="inline-flex items-center gap-1">
              <span className={cn("h-1.5 w-1.5 rounded-full", STAGE_META[s].barColor)} />
              {STAGE_META[s].short}
            </span>
          ))}
        </div>
      </section>

      {/* Main High-Density Department & Minister Table */}
      <section className="overflow-hidden rounded-lg border border-border bg-card/70">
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
              {sorted.length === 0 ? (
                <tr>
                  <td colSpan={8} className="px-4 py-10 text-center text-muted-foreground">
                    Inga departement matchade filtret.
                  </td>
                </tr>
              ) : (
                sorted.map((dept) => (
                  <tr
                    key={dept.id}
                    className="align-top transition-colors hover:bg-accent/30"
                  >
                    {/* Department & Active Ministers */}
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

                    {/* Pipeline */}
                    <td className="whitespace-nowrap px-3 py-3">
                      <PipelineBar pipeline={dept.kpis.pipeline} />
                      <div className="mt-1 font-mono-nums text-[10px] text-muted-foreground">
                        {dept.kpis.pipeline.prop} prop · {dept.kpis.pipeline.bet} bet ·{" "}
                        {dept.kpis.pipeline.sou + dept.kpis.pipeline.remiss} förstadier
                      </div>
                    </td>

                    {/* Cycle Time */}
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

                    {/* Answer SLA */}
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
                              ({dept.kpis.answerSla.answeredCount}/{dept.kpis.answerSla.totalQuestions})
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

                    {/* Friction */}
                    <td className="whitespace-nowrap px-3 py-3">
                      <FrictionDistributionBar friction={dept.kpis.friction} />
                    </td>

                    {/* 12-week Sparkline */}
                    <td className="whitespace-nowrap px-3 py-3">
                      <ActivitySparkline points={dept.kpis.sparkline} />
                    </td>

                    {/* Agencies */}
                    <td className="whitespace-nowrap px-3 py-3 font-mono-nums text-muted-foreground">
                      {dept.agencyCount}
                    </td>

                    {/* Latest Event */}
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
      </section>
    </div>
  );
}
