import {
  ArrowRight,
  Building2,
  ExternalLink,
  Info,
  Landmark,
  ShieldAlert,
  UserCheck,
  Users,
  X,
} from "lucide-react";
import { api, navigate, type OrgDepartmentNode, type PageProps } from "northstack";
import { cn } from "@/lib/utils";
import {
  departmentPlainScope,
  formatNumberSv,
  formatTimestampSv,
  initialsFromName,
  partyBadgeClass,
  partyDotColor,
} from "../components/labels";
import { PipelineBar } from "../components/pipeline-bar";

type ViewMode = "ministers" | "agencies";

function updateOrgQuery(
  searchParams: Record<string, string | undefined>,
  updates: Record<string, string | null>,
) {
  const next = new URLSearchParams();
  for (const [k, v] of Object.entries(searchParams)) {
    if (v) next.set(k, v);
  }
  for (const [k, v] of Object.entries(updates)) {
    if (!v) next.delete(k);
    else next.set(k, v);
  }
  const qs = next.toString();
  navigate(qs ? `/org?${qs}` : "/org", { replace: true });
}

export default function OrgChartPage({ searchParams }: PageProps) {
  const data = api.gov.orgChart.useQuery(null);
  const { primeMinister, primeMinistersOffice, departments, parties, constitutionalNotice } = data;

  const activeParty = (searchParams.party ?? "").trim();
  const viewMode: ViewMode = searchParams.view === "agencies" ? "agencies" : "ministers";
  const selectedSlug = (searchParams.dept ?? "").trim();

  const allNodes: OrgDepartmentNode[] = [
    ...(primeMinistersOffice ? [primeMinistersOffice] : []),
    ...departments,
  ];

  const totalMinisters = allNodes.reduce((s, d) => s + d.ministers.length, 0);
  const totalAgencies = allNodes.reduce((s, d) => s + d.agencies.length, 0);

  const partyCounts = parties
    .map((party) => ({
      party,
      count: allNodes.reduce(
        (s, d) =>
          s + d.ministers.filter((m) => m.party?.toUpperCase() === party.toUpperCase()).length,
        0,
      ),
    }))
    .sort((a, b) => b.count - a.count);

  const selectedNode =
    allNodes.find((n) => n.slug === selectedSlug) ?? primeMinistersOffice ?? departments[0] ?? null;

  const matchesParty = (node: OrgDepartmentNode) => {
    if (!activeParty) return true;
    return node.ministers.some(
      (m) => m.party?.toUpperCase() === activeParty.toUpperCase(),
    );
  };

  return (
    <div className="space-y-5">
      <title>Regeringskollen — Interaktiv Org Chart</title>

      {/* Header */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <p className="text-[11px] font-medium uppercase tracking-widest text-sky-400/90">
            Konstitutionell organisationsstruktur · 4 nivåer
          </p>
          <h1 className="mt-1 text-2xl font-semibold tracking-tight text-foreground">
            Hur Sveriges regering är organiserad
          </h1>
          <p className="mt-1 text-sm text-muted-foreground">
            Klicka på ett departement för att se ansvariga statsråd, statssekreterare och vilka
            fristående myndigheter som verkar inom sakområdet.
          </p>
        </div>
        {data.latestSyncAt && (
          <span className="font-mono-nums text-[11px] text-muted-foreground">
            Senaste synk: {formatTimestampSv(data.latestSyncAt)}
          </span>
        )}
      </div>

      {/* 3-Step Visual Governance Explainer (Crystal Clear for Citizens & Newcomers!) */}
      <section
        aria-label="Konstitutionell styrningsprincip"
        className="rounded-xl border border-border bg-card/75 p-4"
      >
        <div className="grid grid-cols-1 items-center gap-3 lg:grid-cols-[1fr_auto_1fr_auto_1fr]">
          <div className="rounded-lg border border-sky-500/30 bg-sky-500/[0.06] p-3">
            <div className="text-[10px] font-semibold uppercase tracking-wider text-sky-300">
              1. Regeringschef &amp; samordning
            </div>
            <div className="mt-1 text-xs font-semibold text-foreground">
              Statsminister &amp; Statsrådsberedningen
            </div>
            <p className="mt-0.5 text-[11px] text-muted-foreground">
              Leder regeringen och samordnar politiken mellan departementen.
            </p>
          </div>

          <div className="flex flex-col items-center justify-center gap-1 px-1">
            <span className="text-[10px] font-medium text-sky-300">Direkt ledning</span>
            <div className="flex items-center">
              <div className="h-0.5 w-10 bg-sky-400" />
              <ArrowRight className="-ml-1 h-3.5 w-3.5 text-sky-400" />
            </div>
            <span className="text-[10px] text-muted-foreground">Heldragen linje</span>
          </div>

          <div className="rounded-lg border border-sky-500/30 bg-sky-500/[0.06] p-3">
            <div className="text-[10px] font-semibold uppercase tracking-wider text-sky-300">
              2. Regeringskansliet
            </div>
            <div className="mt-1 text-xs font-semibold text-foreground">
              {departments.length} departement · {totalMinisters} statsråd
            </div>
            <p className="mt-0.5 text-[11px] text-muted-foreground">
              Skriver lagförslag, hanterar budget och svarar på riksdagens frågor.
            </p>
          </div>

          <div className="flex flex-col items-center justify-center gap-1 px-1">
            <span className="text-[10px] font-medium text-amber-300">Inget ministerstyre</span>
            <div className="flex items-center">
              <div className="w-10 border-t-2 border-dashed border-amber-400" />
              <ArrowRight className="-ml-1 h-3.5 w-3.5 text-amber-400" />
            </div>
            <span className="text-[10px] text-muted-foreground">Streckad linje</span>
          </div>

          <div className="rounded-lg border border-dashed border-amber-500/40 bg-amber-500/[0.06] p-3">
            <div className="text-[10px] font-semibold uppercase tracking-wider text-amber-300">
              3. Självständig förvaltning
            </div>
            <div className="mt-1 text-xs font-semibold text-foreground">
              {totalAgencies} fristående myndigheter
            </div>
            <p className="mt-0.5 text-[11px] text-muted-foreground">
              T.ex. Polisen och Skatteverket — styrs kollektivt av hela regeringen (RF 12:2).
            </p>
          </div>
        </div>
        <p className="mt-3 flex items-start gap-2 border-t border-border/70 pt-2.5 text-[11px] text-muted-foreground">
          <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-400" />
          <span>{constitutionalNotice}</span>
        </p>
      </section>

      {/* Interactive Coalition Bar + Party Filter + View Switcher */}
      <section className="space-y-3 rounded-lg border border-border bg-card/65 p-3.5">
        {/* Visual Coalition Seats Distribution */}
        {totalMinisters > 0 && partyCounts.length > 0 && (
          <div className="space-y-1.5">
            <div className="flex items-center justify-between text-[11px]">
              <span className="font-medium text-muted-foreground">
                Statsrådsfördelning per parti (klicka för att filtrera)
              </span>
              <span className="font-mono-nums text-muted-foreground">
                Totalt {totalMinisters} statsråd
              </span>
            </div>
            <div className="flex h-3 w-full overflow-hidden rounded-full bg-zinc-800">
              {partyCounts.map(({ party, count }) => {
                const isSelected = activeParty.toUpperCase() === party.toUpperCase();
                return (
                  <button
                    key={party}
                    type="button"
                    title={`${party}: ${count} statsråd`}
                    style={{ width: `${(count / totalMinisters) * 100}%` }}
                    onClick={() =>
                      updateOrgQuery(searchParams, { party: isSelected ? null : party })
                    }
                    className={cn(
                      partyDotColor(party),
                      "h-full border-r border-background/80 transition-opacity last:border-r-0",
                      activeParty && !isSelected ? "opacity-30 hover:opacity-60" : "opacity-90 hover:opacity-100",
                    )}
                  />
                );
              })}
            </div>
          </div>
        )}

        <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
          {/* Party filter */}
          <div className="flex flex-wrap items-center gap-1.5" role="group" aria-label="Partifilter">
            <span className="mr-1 text-[11px] text-muted-foreground">Parti:</span>
            <button
              type="button"
              onClick={() => updateOrgQuery(searchParams, { party: null })}
              className={cn(
                "rounded-md border px-2.5 py-1 text-[11px] font-medium transition-colors",
                !activeParty
                  ? "border-foreground/25 bg-accent text-foreground"
                  : "border-transparent text-muted-foreground hover:bg-accent/50 hover:text-foreground",
              )}
            >
              Alla ({totalMinisters})
            </button>
            {partyCounts.map(({ party, count }) => {
              const isSelected = activeParty.toUpperCase() === party.toUpperCase();
              return (
                <button
                  key={party}
                  type="button"
                  onClick={() =>
                    updateOrgQuery(searchParams, { party: isSelected ? null : party })
                  }
                  className={cn(
                    "inline-flex items-center gap-1.5 rounded-md border px-2.5 py-1 text-[11px] font-medium transition-colors",
                    isSelected
                      ? "border-sky-500/40 bg-sky-500/15 text-sky-200"
                      : "border-border/70 bg-background/40 text-muted-foreground hover:border-foreground/20 hover:text-foreground",
                  )}
                >
                  <span className={cn("h-1.5 w-1.5 rounded-full", partyDotColor(party))} />
                  <span>{party}</span>
                  <span className="font-mono-nums text-[10px] opacity-70">{count}</span>
                </button>
              );
            })}
          </div>

          {/* View Toggle */}
          <div
            className="inline-flex rounded-md border border-border bg-background/70 p-0.5 text-xs"
            role="tablist"
            aria-label="Vyväxlare"
          >
            <button
              type="button"
              role="tab"
              aria-selected={viewMode === "ministers"}
              onClick={() => updateOrgQuery(searchParams, { view: null })}
              className={cn(
                "inline-flex items-center gap-1.5 rounded px-2.5 py-1 text-[11px] font-medium transition-colors",
                viewMode === "ministers"
                  ? "bg-accent text-foreground"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              <Users className="h-3.5 w-3.5" />
              Statsråd
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={viewMode === "agencies"}
              onClick={() => updateOrgQuery(searchParams, { view: "agencies" })}
              className={cn(
                "inline-flex items-center gap-1.5 rounded px-2.5 py-1 text-[11px] font-medium transition-colors",
                viewMode === "agencies"
                  ? "bg-accent text-foreground"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              <Landmark className="h-3.5 w-3.5" />
              Myndighetsomfattning &amp; KPI
            </button>
          </div>
        </div>
      </section>

      {/* Main Split: Interactive Org Chart Canvas + Sticky Detail Panel */}
      <div className="grid grid-cols-1 gap-6 xl:grid-cols-[minmax(0,1fr)_380px]">
        {/* Org Chart Tree Canvas */}
        <div className="space-y-0">
          {/* LEVEL 1: Prime Minister & Statsrådsberedningen (SB) */}
          {primeMinistersOffice && (
            <div className="flex flex-col items-center">
              <div className="mb-1.5 text-[10px] font-medium uppercase tracking-widest text-sky-400/90">
                Nivå 1 · Regeringschef &amp; samordning (Regeringskansliet)
              </div>
              <button
                type="button"
                onClick={() =>
                  updateOrgQuery(searchParams, { dept: primeMinistersOffice.slug })
                }
                className={cn(
                  "w-full max-w-xl rounded-xl border p-4 text-left transition-all",
                  selectedNode?.id === primeMinistersOffice.id
                    ? "border-sky-400/70 bg-sky-500/[0.08] ring-1 ring-sky-400/40"
                    : "border-border bg-card hover:border-foreground/25",
                  !matchesParty(primeMinistersOffice) && "opacity-40",
                )}
              >
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="rounded border border-sky-500/40 bg-sky-500/15 px-1.5 py-0.5 font-mono-nums text-[10px] font-semibold text-sky-300">
                        {primeMinistersOffice.code}
                      </span>
                      <span className="text-sm font-semibold text-foreground">
                        {primeMinistersOffice.name}
                      </span>
                    </div>
                    <p className="mt-1 text-xs text-muted-foreground">
                      {departmentPlainScope(primeMinistersOffice.code)}
                      {primeMinister ? ` · Leds av ${primeMinister.fullName}` : ""}
                    </p>
                  </div>
                  <span className="shrink-0 font-mono-nums text-[11px] text-muted-foreground">
                    {primeMinistersOffice.politicalStaff.length} statssekr.
                  </span>
                </div>

                <div className="mt-3 flex flex-wrap gap-2">
                  {primeMinistersOffice.ministers.map((m) => (
                    <span
                      key={m.id}
                      className="inline-flex items-center gap-1.5 rounded-md border border-border bg-background/70 px-2.5 py-1 text-xs"
                    >
                      <span className={cn("h-2 w-2 rounded-full", partyDotColor(m.party))} />
                      <span className="font-medium text-foreground">{m.fullName}</span>
                      <span className="text-[11px] text-muted-foreground">· {m.roleTitle}</span>
                    </span>
                  ))}
                </div>
              </button>

              {/* SOLID LINE connector trunk */}
              <div className="flex flex-col items-center">
                <div className="h-6 w-0.5 bg-sky-400/70" />
                <span className="rounded border border-sky-500/30 bg-background px-2 py-0.5 text-[10px] font-medium text-sky-300">
                  Direkt ledning · Heldragen linje
                </span>
                <div className="h-4 w-0.5 bg-sky-400/70" />
              </div>
              <div className="h-0.5 w-[92%] bg-sky-400/40" />
            </div>
          )}

          {/* LEVEL 2 + LEVEL 4: 10 Ministries & Dashed Connectors to Independent Agencies */}
          <div className="pt-4">
            <div className="mb-3 flex items-center justify-between text-[10px] font-medium uppercase tracking-widest text-muted-foreground">
              <span>Nivå 2 · Fackdepartement &amp; Statsråd ({departments.length})</span>
              <span className="text-amber-300/80">
                Nivå 4 · Streckad koppling = Fristående myndigheter
              </span>
            </div>

            <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
              {departments.map((dept) => {
                const isSelected = selectedNode?.id === dept.id;
                const matched = matchesParty(dept);
                return (
                  <div
                    key={dept.id}
                    className={cn(
                      "flex flex-col transition-opacity",
                      !matched && "opacity-35",
                    )}
                  >
                    <div className="mx-auto h-3 w-0.5 bg-sky-400/50" />

                    {/* Ministry Card (Level 2) */}
                    <button
                      type="button"
                      onClick={() => updateOrgQuery(searchParams, { dept: dept.slug })}
                      className={cn(
                        "flex flex-col rounded-lg border p-3.5 text-left transition-all",
                        isSelected
                          ? "border-sky-400/70 bg-sky-500/[0.07] ring-1 ring-sky-400/35"
                          : "border-border bg-card/85 hover:border-foreground/25",
                      )}
                    >
                      <div className="flex items-start justify-between gap-2">
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <span className="rounded border border-border bg-muted/70 px-1.5 py-0.5 font-mono-nums text-[10px] font-semibold text-foreground">
                              {dept.code}
                            </span>
                            <h2 className="text-xs font-semibold leading-snug text-foreground">
                              {dept.name}
                            </h2>
                          </div>
                          <p className="mt-1 text-[11px] text-muted-foreground">
                            {departmentPlainScope(dept.code)}
                          </p>
                        </div>
                        <span className="shrink-0 font-mono-nums text-[10px] text-muted-foreground">
                          {dept.politicalStaff.length} stab
                        </span>
                      </div>

                      {viewMode === "ministers" ? (
                        <div className="mt-2.5 space-y-1.5">
                          {dept.ministers.map((m) => (
                            <div
                              key={m.id}
                              className="flex items-center justify-between gap-2 rounded-md border border-border/70 bg-background/60 px-2.5 py-1.5"
                            >
                              <div className="min-w-0">
                                <div className="flex items-center gap-1.5">
                                  <span
                                    className={cn(
                                      "h-1.5 w-1.5 shrink-0 rounded-full",
                                      partyDotColor(m.party),
                                    )}
                                  />
                                  <span className="truncate text-xs font-medium text-foreground">
                                    {m.fullName}
                                  </span>
                                </div>
                                <p className="truncate pl-3 text-[10px] text-muted-foreground">
                                  {m.roleTitle}
                                </p>
                              </div>
                              {m.party && (
                                <span
                                  className={cn(
                                    "shrink-0 rounded border px-1.5 py-0.5 text-[10px] font-medium",
                                    partyBadgeClass(m.party),
                                  )}
                                >
                                  {m.party}
                                </span>
                              )}
                            </div>
                          ))}
                        </div>
                      ) : (
                        <div className="mt-3 space-y-2">
                          <div className="flex items-center justify-between text-[11px]">
                            <span className="text-muted-foreground">Lagstiftnings-pipeline</span>
                            <PipelineBar pipeline={dept.kpis.pipeline} />
                          </div>
                          <div className="grid grid-cols-3 gap-2 rounded-md border border-border/60 bg-background/50 p-2 font-mono-nums text-[11px]">
                            <div>
                              <span className="block text-[10px] text-muted-foreground">Ledtid</span>
                              <span className="font-medium text-foreground">
                                {dept.kpis.cycleTime.medianDays !== null
                                  ? `${formatNumberSv(dept.kpis.cycleTime.medianDays, 0)} d`
                                  : "—"}
                              </span>
                            </div>
                            <div>
                              <span className="block text-[10px] text-muted-foreground">Svars-SLA</span>
                              <span className="font-medium text-foreground">
                                {dept.kpis.answerSla.avgResponseDays !== null
                                  ? `${formatNumberSv(dept.kpis.answerSla.avgResponseDays, 1)} d`
                                  : "—"}
                              </span>
                            </div>
                            <div>
                              <span className="block text-[10px] text-muted-foreground">Myndigheter</span>
                              <span className="font-medium text-amber-300">
                                {dept.agencies.length} st
                              </span>
                            </div>
                          </div>
                        </div>
                      )}
                    </button>

                    {/* DASHED CONNECTOR to Level 4: Independent Agencies */}
                    <div className="mx-auto h-4 border-l-2 border-dashed border-amber-400/60" />

                    <button
                      type="button"
                      onClick={() => updateOrgQuery(searchParams, { dept: dept.slug })}
                      className={cn(
                        "rounded-lg border border-dashed px-3 py-2 text-left transition-colors",
                        isSelected
                          ? "border-amber-400/70 bg-amber-500/[0.08]"
                          : "border-amber-500/30 bg-amber-500/[0.03] hover:border-amber-400/50",
                      )}
                    >
                      <div className="flex items-center justify-between text-[10px]">
                        <span className="font-medium text-amber-200/90">
                          Fristående myndigheter (kollektiv styrning)
                        </span>
                        <span className="font-mono-nums font-semibold text-amber-300">
                          {dept.agencies.length} st
                        </span>
                      </div>
                      <div className="mt-1.5 flex flex-wrap gap-1">
                        {dept.agencies.slice(0, 4).map((ag) => (
                          <span
                            key={ag.id}
                            className="rounded border border-border/70 bg-background/70 px-1.5 py-0.5 text-[10px] text-muted-foreground"
                          >
                            {ag.shortName ?? ag.name}
                          </span>
                        ))}
                        {dept.agencies.length > 4 && (
                          <span className="px-1 py-0.5 font-mono-nums text-[10px] text-amber-300/80">
                            +{dept.agencies.length - 4} till
                          </span>
                        )}
                      </div>
                    </button>
                  </div>
                );
              })}
            </div>
          </div>
        </div>

        {/* Sticky Detail Panel (Level 3 Political Staff + Minister Scorecard Links + Full Agency List) */}
        <aside
          aria-label="Detaljpanel för valt departement"
          className="xl:sticky xl:top-18 xl:self-start"
        >
          {selectedNode ? (
            <div className="rounded-xl border border-border bg-card p-4 shadow-sm">
              <div className="flex items-start justify-between gap-2 border-b border-border pb-3">
                <div>
                  <div className="flex items-center gap-2">
                    <span className="rounded border border-sky-500/40 bg-sky-500/15 px-1.5 py-0.5 font-mono-nums text-[10px] font-semibold text-sky-300">
                      {selectedNode.code}
                    </span>
                    <span className="text-[10px] uppercase tracking-wider text-muted-foreground">
                      Detaljpanel
                    </span>
                  </div>
                  <h2 className="mt-1 text-base font-semibold text-foreground">
                    {selectedNode.name}
                  </h2>
                  <p className="mt-0.5 text-xs text-muted-foreground">
                    {departmentPlainScope(selectedNode.code)}
                  </p>
                </div>
                {selectedSlug && (
                  <button
                    type="button"
                    aria-label="Rensa urval"
                    onClick={() => updateOrgQuery(searchParams, { dept: null })}
                    className="rounded p-1 text-muted-foreground hover:bg-accent hover:text-foreground"
                  >
                    <X className="h-4 w-4" />
                  </button>
                )}
              </div>

              {/* Quick KPI summary inside Detail Panel */}
              <div className="mt-3 grid grid-cols-3 gap-2 rounded-lg border border-border/70 bg-background/60 p-2.5 text-center font-mono-nums">
                <div>
                  <div className="text-sm font-semibold text-foreground">
                    {selectedNode.kpis.pipeline.total}
                  </div>
                  <div className="font-sans text-[10px] text-muted-foreground">Lagförslag</div>
                </div>
                <div>
                  <div className="text-sm font-semibold text-foreground">
                    {selectedNode.kpis.answerSla.avgResponseDays !== null
                      ? `${formatNumberSv(selectedNode.kpis.answerSla.avgResponseDays, 1)} d`
                      : "—"}
                  </div>
                  <div className="font-sans text-[10px] text-muted-foreground">Svarstid</div>
                </div>
                <div>
                  <div className="text-sm font-semibold text-amber-300">
                    {selectedNode.agencies.length}
                  </div>
                  <div className="font-sans text-[10px] text-muted-foreground">Myndigheter</div>
                </div>
              </div>

              {/* Active Ministers with Scorecard Links */}
              <div className="mt-4">
                <h3 className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                  <Building2 className="h-3.5 w-3.5 text-sky-400" />
                  Statsråd ({selectedNode.ministers.length})
                </h3>
                <div className="mt-2 space-y-2">
                  {selectedNode.ministers.map((m) => (
                    <a
                      key={m.id}
                      href={`/minister/${m.slug}`}
                      className="group flex items-center justify-between gap-2.5 rounded-lg border border-border bg-background/60 p-2.5 transition-colors hover:border-sky-500/40 hover:bg-sky-500/[0.08]"
                    >
                      <div className="flex min-w-0 items-center gap-2.5">
                        {m.portraitUrl ? (
                          <img
                            src={m.portraitUrl}
                            alt={m.fullName}
                            className="h-9 w-9 shrink-0 rounded-full border border-border object-cover"
                            loading="lazy"
                          />
                        ) : (
                          <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full border border-border bg-muted text-xs font-semibold text-foreground">
                            {initialsFromName(m.fullName)}
                          </span>
                        )}
                        <div className="min-w-0">
                          <div className="flex items-center gap-1.5">
                            <span className="truncate text-xs font-semibold text-foreground group-hover:text-sky-200">
                              {m.fullName}
                            </span>
                            {m.party && (
                              <span
                                className={cn(
                                  "rounded border px-1 py-0.2 text-[10px] font-medium",
                                  partyBadgeClass(m.party),
                                )}
                              >
                                {m.party}
                              </span>
                            )}
                          </div>
                          <p className="truncate text-[11px] text-muted-foreground">
                            {m.roleTitle}
                          </p>
                        </div>
                      </div>
                      <span className="inline-flex shrink-0 items-center gap-1 text-[11px] font-medium text-sky-400">
                        Scorecard
                        <ArrowRight className="h-3.5 w-3.5 transition-transform group-hover:translate-x-0.5" />
                      </span>
                    </a>
                  ))}
                </div>
              </div>

              {/* LEVEL 3: Political Staff */}
              <div className="mt-5">
                <h3 className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                  <UserCheck className="h-3.5 w-3.5 text-indigo-400" />
                  Nivå 3 · Politisk stab / statssekreterare ({selectedNode.politicalStaff.length})
                </h3>
                {selectedNode.politicalStaff.length === 0 ? (
                  <p className="mt-2 rounded-md border border-border/70 bg-background/40 p-2.5 text-[11px] text-muted-foreground">
                    Inga utsedda statssekreterare har ännu publicerats för detta departement i den senaste
                    synken från regeringen.se.
                  </p>
                ) : (
                  <ul className="mt-2 space-y-1.5">
                    {selectedNode.politicalStaff.map((s) => (
                      <li
                        key={s.id}
                        className="rounded-md border border-border/70 bg-background/50 px-2.5 py-2 text-xs"
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="font-medium text-foreground">{s.fullName}</span>
                          {s.party && (
                            <span className="font-mono-nums text-[10px] text-muted-foreground">
                              ({s.party})
                            </span>
                          )}
                        </div>
                        <p className="mt-0.5 text-[11px] text-muted-foreground">
                          {s.roleTitle}
                          {s.reportsToName ? ` · hos ${s.reportsToName}` : ""}
                        </p>
                      </li>
                    ))}
                  </ul>
                )}
              </div>

              {/* LEVEL 4: Independent Agencies */}
              <div className="mt-5">
                <h3 className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-amber-300/90">
                  <Landmark className="h-3.5 w-3.5" />
                  Nivå 4 · Fristående myndigheter ({selectedNode.agencies.length})
                </h3>
                <p className="mt-1 flex items-start gap-1.5 text-[11px] text-muted-foreground">
                  <Info className="mt-0.5 h-3 w-3 shrink-0 text-amber-400/80" />
                  <span>
                    Styrs kollektivt av hela regeringen via regleringsbrev — aldrig av en enskild
                    minister (RF 12 kap. 2 §).
                  </span>
                </p>

                {selectedNode.agencies.length === 0 ? (
                  <p className="mt-2 rounded-md border border-dashed border-border p-2.5 text-[11px] text-muted-foreground">
                    Statsrådsberedningen samordnar regeringens arbete och saknar egna underliggande
                    förvaltningsmyndigheter.
                  </p>
                ) : (
                  <ul className="mt-2 max-h-60 space-y-1 overflow-y-auto pr-1">
                    {selectedNode.agencies.map((ag) => (
                      <li
                        key={ag.id}
                        className="flex items-center justify-between gap-2 rounded border border-dashed border-border/80 bg-background/40 px-2.5 py-1.5 text-[11px]"
                      >
                        <span className="truncate text-foreground/90">{ag.name}</span>
                        {ag.orgNumber && (
                          <span className="shrink-0 font-mono-nums text-[10px] text-muted-foreground">
                            {ag.orgNumber}
                          </span>
                        )}
                      </li>
                    ))}
                  </ul>
                )}
              </div>

              {selectedNode.sourceUrl && (
                <div className="mt-4 border-t border-border pt-3">
                  <a
                    href={selectedNode.sourceUrl}
                    target="_blank"
                    rel="noreferrer"
                    className="inline-flex items-center gap-1 text-[11px] text-muted-foreground hover:text-foreground"
                  >
                    Öppna departementets sida på regeringen.se
                    <ExternalLink className="h-3 w-3" />
                  </a>
                </div>
              )}
            </div>
          ) : null}
        </aside>
      </div>
    </div>
  );
}
