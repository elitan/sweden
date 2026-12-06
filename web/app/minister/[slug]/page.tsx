import {
  ArrowLeft,
  Building2,
  Calendar,
  CheckCircle2,
  Clock,
  ExternalLink,
  GitBranch,
  History,
  Sparkles,
  UserCheck,
} from "lucide-react";
import { api, navigate, type PageProps } from "northstack";
import { cn } from "@/lib/utils";
import { FrictionBadge, FrictionDistributionBar } from "../../components/friction-pill";
import {
  STAGE_META,
  STAGE_ORDER,
  type StageKey,
  departmentPlainScope,
  docTypeBadgeClass,
  docTypeLabel,
  formatNumberSv,
  initialsFromName,
  partyBadgeClass,
  sourceSystemLabel,
} from "../../components/labels";
import { ActivitySparkline } from "../../components/sparkline";

export default function MinisterScorecardPage({
  params,
  searchParams,
}: PageProps<{ slug: string }>) {
  const data = api.gov.ministerDetail.useQuery({ slug: params.slug });
  const {
    person,
    currentTenure,
    tenureHistory,
    department,
    departmentMinisters,
    politicalStaff,
    agencyCount,
    departmentKpis,
    personalAnswerSla,
    activeChains,
    changelog,
  } = data;

  const selectedStage = (searchParams.stage ?? "").trim() as StageKey | "";

  const filteredChains = selectedStage
    ? activeChains.filter((c) => c.currentStage === selectedStage)
    : activeChains;

  const setStageFilter = (stage: StageKey | null) => {
    const next = new URLSearchParams();
    for (const [k, v] of Object.entries(searchParams)) {
      if (v) next.set(k, v);
    }
    if (!stage || stage === selectedStage) {
      next.delete("stage");
    } else {
      next.set("stage", stage);
    }
    const qs = next.toString();
    navigate(qs ? `/minister/${params.slug}?${qs}` : `/minister/${params.slug}`, {
      replace: true,
    });
  };

  return (
    <div className="space-y-6">
      <title>{`${person.fullName} — Minister-scorecard · Regeringskollen`}</title>

      {/* Breadcrumb */}
      <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
        <a href="/" className="inline-flex items-center gap-1 hover:text-foreground">
          <ArrowLeft className="h-3.5 w-3.5" />
          Översikt
        </a>
        <span>/</span>
        <a
          href={department ? `/org?dept=${department.slug}` : "/org"}
          className="hover:text-foreground"
        >
          Org Chart
        </a>
        <span>/</span>
        <span className="text-foreground">{person.fullName}</span>
      </div>

      {/* Minister Profile Header */}
      <section className="rounded-xl border border-border bg-card/85 p-5">
        <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
          <div className="flex items-center gap-4">
            {person.portraitUrl ? (
              <img
                src={person.portraitUrl}
                alt={person.fullName}
                className="h-16 w-16 shrink-0 rounded-full border border-border object-cover"
              />
            ) : (
              <span className="flex h-16 w-16 shrink-0 items-center justify-center rounded-full border border-border bg-muted text-lg font-semibold text-foreground">
                {initialsFromName(person.fullName)}
              </span>
            )}

            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h1 className="text-xl font-semibold tracking-tight text-foreground sm:text-2xl">
                  {person.fullName}
                </h1>
                {person.party && (
                  <span
                    className={cn(
                      "rounded border px-2 py-0.5 text-xs font-medium",
                      partyBadgeClass(person.party),
                    )}
                  >
                    {person.party}
                  </span>
                )}
              </div>
              <p className="mt-1 text-sm text-foreground/85">
                {currentTenure?.roleTitle ?? "Tidigare statsråd"}
                {department && (
                  <>
                    {" "}
                    ·{" "}
                    <a
                      href={`/org?dept=${department.slug}`}
                      className="text-sky-400 hover:underline"
                    >
                      {department.name}
                    </a>
                  </>
                )}
              </p>
              {department && (
                <p className="mt-0.5 text-xs text-muted-foreground">
                  Sakområde: {departmentPlainScope(department.code)}
                </p>
              )}
              <div className="mt-1.5 flex flex-wrap items-center gap-3 text-xs text-muted-foreground">
                {currentTenure && (
                  <span className="inline-flex items-center gap-1 font-mono-nums">
                    <Calendar className="h-3.5 w-3.5" />
                    Nuvarande uppdrag sedan {currentTenure.validFrom}
                  </span>
                )}
                {department && (
                  <span className="inline-flex items-center gap-1 font-mono-nums">
                    <Building2 className="h-3.5 w-3.5" />
                    {agencyCount} fristående myndigheter under departementets område
                  </span>
                )}
                {person.sourceUrl && (
                  <a
                    href={person.sourceUrl}
                    target="_blank"
                    rel="noreferrer"
                    className="inline-flex items-center gap-1 text-muted-foreground hover:text-foreground"
                  >
                    Riksdagen källa <ExternalLink className="h-3 w-3" />
                  </a>
                )}
              </div>
            </div>
          </div>

          {/* Peer ministers in same department */}
          {departmentMinisters.length > 1 && (
            <div className="flex flex-wrap gap-1.5">
              {departmentMinisters
                .filter((m) => m.id !== person.id)
                .map((m) => (
                  <a
                    key={m.id}
                    href={`/minister/${m.slug}`}
                    className="rounded-md border border-border bg-background/60 px-2.5 py-1 text-[11px] text-muted-foreground hover:border-sky-500/40 hover:text-foreground"
                  >
                    {m.fullName} · {m.roleTitle}
                  </a>
                ))}
            </div>
          )}
        </div>

        {/* Historical Tenure Continuity Bar (Invariant 2) */}
        {tenureHistory.length > 0 && (
          <div className="mt-4 border-t border-border/80 pt-3">
            <div className="flex flex-wrap items-center gap-2 text-[11px]">
              <span className="inline-flex items-center gap-1 font-medium text-muted-foreground">
                <History className="h-3.5 w-3.5" />
                Tidsstämplad uppdragshistorik:
              </span>
              {tenureHistory.map((t) => (
                <span
                  key={t.id}
                  className={cn(
                    "inline-flex items-center gap-1.5 rounded border px-2 py-0.5 font-mono-nums",
                    t.isCurrent
                      ? "border-sky-500/35 bg-sky-500/10 text-sky-200"
                      : "border-border bg-background/50 text-muted-foreground",
                  )}
                >
                  <span className="font-sans font-medium">{t.roleTitle}</span>
                  <span>({t.departmentCode})</span>
                  <span>
                    {t.validFrom}–{t.isCurrent ? "pågående" : (t.validTo ?? "")}
                  </span>
                </span>
              ))}
            </div>
          </div>
        )}
      </section>

      {/* Operational Cockpit Strip (Quick At-a-Glance for Ministers, Press Secretaries & Journalists) */}
      {department && (
        <section
          aria-label="Operativ lägesbild för departementet"
          className="grid grid-cols-2 gap-2.5 rounded-xl border border-border bg-card/65 p-3.5 sm:grid-cols-4"
        >
          <div className="rounded-lg border border-border/70 bg-background/55 px-3 py-2">
            <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
              Beredning (Regeringskansliet)
            </span>
            <div className="mt-1 font-mono-nums text-lg font-semibold text-foreground">
              {departmentKpis.pipeline.dir +
                departmentKpis.pipeline.sou +
                departmentKpis.pipeline.remiss +
                departmentKpis.pipeline.lagradsremiss}
            </div>
            <p className="text-[10px] text-muted-foreground">Dir · SOU · Remiss · Lagråd</p>
          </div>
          <div className="rounded-lg border border-border/70 bg-background/55 px-3 py-2">
            <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
              Hos riksdagen &amp; beslutat
            </span>
            <div className="mt-1 font-mono-nums text-lg font-semibold text-sky-300">
              {departmentKpis.pipeline.prop +
                departmentKpis.pipeline.bet +
                departmentKpis.pipeline.sfs}
            </div>
            <p className="text-[10px] text-muted-foreground">Prop · Betänkande · SFS</p>
          </div>
          <div
            className={cn(
              "rounded-lg border px-3 py-2",
              departmentKpis.answerSla.unansweredCount > 0
                ? "border-amber-500/35 bg-amber-500/[0.06]"
                : "border-border/70 bg-background/55",
            )}
          >
            <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
              Obesvarade riksdagsfrågor
            </span>
            <div
              className={cn(
                "mt-1 font-mono-nums text-lg font-semibold",
                departmentKpis.answerSla.unansweredCount > 0
                  ? "text-amber-300"
                  : "text-emerald-400",
              )}
            >
              {departmentKpis.answerSla.unansweredCount}
            </div>
            <p className="text-[10px] text-muted-foreground">
              {departmentKpis.answerSla.unansweredCount > 0
                ? "Väntar på skriftligt eller muntligt svar"
                : "Inga öppna frågor i urvalet"}
            </p>
          </div>
          <div className="rounded-lg border border-border/70 bg-background/55 px-3 py-2">
            <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
              Myndighetsomfattning
            </span>
            <div className="mt-1 font-mono-nums text-lg font-semibold text-amber-300">
              {agencyCount} st
            </div>
            <p className="text-[10px] text-muted-foreground">Fristående (RF 12 kap. 2 §)</p>
          </div>
        </section>
      )}

      {/* KPI Cards Strip (Department KPIs + Personal Question SLA) */}
      <section aria-label="Nyckeltal för departement och statsråd" className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Departements-pipeline</span>
            <GitBranch className="h-3.5 w-3.5 text-sky-400" />
          </div>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono-nums text-2xl font-semibold text-foreground">
              {departmentKpis.pipeline.total}
            </span>
            <span className="text-xs text-muted-foreground">aktiva &amp; beslutade kedjor</span>
          </div>
          <p className="mt-1 font-mono-nums text-[11px] text-muted-foreground">
            {departmentKpis.documentCount} dokument bundna till {department?.code ?? "departementet"}
          </p>
        </div>

        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Ledtid (Cycle Time)</span>
            <Clock className="h-3.5 w-3.5 text-indigo-400" />
          </div>
          <div className="mt-2 flex items-baseline gap-1.5">
            {departmentKpis.cycleTime.medianDays !== null ? (
              <>
                <span className="font-mono-nums text-2xl font-semibold text-foreground">
                  {formatNumberSv(departmentKpis.cycleTime.medianDays, 0)}
                </span>
                <span className="text-xs text-muted-foreground">mediandagar</span>
              </>
            ) : (
              <span className="text-sm font-medium text-muted-foreground">
                Otillräckligt underlag
              </span>
            )}
          </div>
          <p className="mt-1 font-mono-nums text-[11px] text-muted-foreground">
            n={departmentKpis.cycleTime.sampleSize} avslutade flerstegskedjor (minst{" "}
            {departmentKpis.cycleTime.minSampleSize} krävs)
          </p>
        </div>

        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Svars-SLA (Fr / IP)</span>
            <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
          </div>
          <div className="mt-2 flex items-baseline gap-2">
            {departmentKpis.answerSla.avgResponseDays !== null ? (
              <>
                <span className="font-mono-nums text-2xl font-semibold text-foreground">
                  {formatNumberSv(departmentKpis.answerSla.avgResponseDays, 1)} d
                </span>
                {departmentKpis.answerSla.within14DaysPct !== null && (
                  <span className="font-mono-nums text-xs text-emerald-400">
                    {formatNumberSv(departmentKpis.answerSla.within14DaysPct, 0)} % ≤14d
                  </span>
                )}
              </>
            ) : (
              <span className="text-sm font-medium text-muted-foreground">Ingen data</span>
            )}
          </div>
          <p className="mt-1 font-mono-nums text-[11px] text-muted-foreground">
            Dept: {departmentKpis.answerSla.answeredCount}/{departmentKpis.answerSla.totalQuestions}{" "}
            besv. · Direkt ställda:{" "}
            {personalAnswerSla.avgResponseDays !== null
              ? `${formatNumberSv(personalAnswerSla.avgResponseDays, 1)} d (${personalAnswerSla.answeredCount})`
              : `${personalAnswerSla.totalQuestions} st`}
          </p>
        </div>

        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Friktion &amp; 12-veckorstakt</span>
            <Sparkles className="h-3.5 w-3.5 text-amber-400" />
          </div>
          <div className="mt-2.5 flex items-center justify-between gap-2">
            <FrictionDistributionBar friction={departmentKpis.friction} />
            <ActivitySparkline points={departmentKpis.sparkline} width={84} height={24} />
          </div>
          <p className="mt-1.5 font-mono-nums text-[11px] text-muted-foreground">
            {departmentKpis.friction.approved} tillstyrkt · {departmentKpis.friction.remarks} anm. ·{" "}
            {departmentKpis.friction.rejected} avslag
          </p>
        </div>
      </section>

      {/* Visual Pipeline Row Over Active Cases */}
      <section className="rounded-xl border border-border bg-card/75 p-4">
        <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
          <div>
            <h2 className="text-sm font-semibold text-foreground">
              Lagstiftnings-pipeline ({department?.name ?? "Departement"})
            </h2>
            <p className="text-xs text-muted-foreground">
              Klicka på ett steg för att filtrera kedjor, eller välj ett ärende för fullständig tidslinje.
            </p>
          </div>
          {selectedStage && (
            <button
              type="button"
              onClick={() => setStageFilter(null)}
              className="self-start rounded-md border border-border px-2.5 py-1 text-xs text-muted-foreground hover:text-foreground"
            >
              Visa alla steg ({activeChains.length})
            </button>
          )}
        </div>

        {/* 7-Stage Pipeline Strip (Plain-Swedish + Official Codes) */}
        <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-4 lg:grid-cols-7">
          {STAGE_ORDER.map((stage) => {
            const count = departmentKpis.pipeline[stage];
            const isSelected = selectedStage === stage;
            const meta = STAGE_META[stage];
            return (
              <button
                key={stage}
                type="button"
                onClick={() => setStageFilter(stage)}
                className={cn(
                  "rounded-lg border p-2.5 text-left transition-all",
                  isSelected
                    ? "border-sky-400/70 bg-sky-500/15 ring-1 ring-sky-400/30"
                    : "border-border bg-background/60 hover:border-foreground/25",
                )}
              >
                <div className="flex items-center justify-between">
                  <span className="font-mono-nums text-[10px] font-medium text-muted-foreground">
                    {meta.step}. {meta.short}
                  </span>
                  <span className={cn("h-2 w-2 rounded-full", meta.barColor)} />
                </div>
                <div className="mt-0.5 text-[11px] font-medium text-foreground">
                  {meta.plainTitle}
                </div>
                <div className="mt-1 font-mono-nums text-xl font-semibold text-foreground">
                  {count}
                </div>
              </button>
            );
          })}
        </div>

        {/* Chain List */}
        {filteredChains.length === 0 ? (
          <div className="mt-4 rounded-lg border border-dashed border-border p-6 text-center text-xs text-muted-foreground">
            Inga lagstiftningskedjor i detta steg för tillfället.
          </div>
        ) : (
          <div className="mt-4 divide-y divide-border/70 rounded-lg border border-border bg-background/40">
            {filteredChains.slice(0, 18).map((chain) => (
              <a
                key={chain.id}
                href={`/arende/${chain.slug}`}
                className="flex flex-col gap-2 px-3.5 py-3 transition-colors hover:bg-accent/40 sm:flex-row sm:items-center sm:justify-between"
              >
                <div className="min-w-0 space-y-1">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span
                      className={cn(
                        "rounded border px-1.5 py-0.5 text-[10px] font-medium",
                        STAGE_META[chain.currentStage].badgeClass,
                      )}
                    >
                      {STAGE_META[chain.currentStage].label}
                    </span>
                    {chain.primaryCode && (
                      <span className="font-mono-nums text-[11px] text-muted-foreground">
                        {chain.primaryCode}
                      </span>
                    )}
                    <span className="font-mono-nums text-[10px] text-muted-foreground/80">
                      · {chain.documentCount} dok
                    </span>
                  </div>
                  <p className="text-xs font-medium text-foreground">
                    {chain.aiHeadline ?? chain.title}
                  </p>
                </div>

                <div className="flex shrink-0 items-center gap-3">
                  <FrictionBadge rating={chain.frictionRating} />
                  <span className="font-mono-nums text-[11px] text-muted-foreground">
                    {chain.latestDate}
                  </span>
                </div>
              </a>
            ))}
          </div>
        )}
      </section>

      {/* Political Staff + Automatic Changelog */}
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-[minmax(0,1fr)_320px]">
        {/* Automatic Changelog */}
        <section className="space-y-3">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-semibold text-foreground">
              Automatisk Changelog ({changelog.length} senaste dokument)
            </h2>
            <span className="text-[11px] text-muted-foreground">
              Bundet till departement + datum med full källspårbarhet
            </span>
          </div>

          {changelog.length === 0 ? (
            <div className="rounded-lg border border-dashed border-border bg-card/40 p-6 text-center text-xs text-muted-foreground">
              Inga dokument registrerade för detta departement i den senaste synkningen.
            </div>
          ) : (
            <div className="space-y-2.5">
              {changelog.map((entry) => (
                <article
                  key={entry.documentId}
                  className="rounded-lg border border-border bg-card/75 p-4 transition-colors hover:border-foreground/20"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span
                        className={cn(
                          "rounded border px-1.5 py-0.5 text-[10px] font-medium",
                          docTypeBadgeClass(entry.docType),
                        )}
                      >
                        {entry.canonicalCode ?? docTypeLabel(entry.docType)}
                      </span>
                      <span className="font-mono-nums text-[11px] text-muted-foreground">
                        {entry.publishedDate}
                      </span>
                      {entry.statusText && (
                        <span className="rounded bg-muted/60 px-1.5 py-0.5 text-[10px] text-muted-foreground">
                          {entry.statusText}
                        </span>
                      )}
                    </div>

                    <div className="flex items-center gap-2">
                      {(entry.enrichment?.frictionRating ?? entry.outcome) && (
                        <FrictionBadge
                          rating={entry.enrichment?.frictionRating ?? entry.outcome}
                        />
                      )}
                      {entry.chainSlug && (
                        <a
                          href={`/arende/${entry.chainSlug}`}
                          className="text-[11px] font-medium text-sky-400 hover:underline"
                        >
                          Visa ärende →
                        </a>
                      )}
                      <a
                        href={entry.sourceUrl}
                        target="_blank"
                        rel="noreferrer"
                        className="inline-flex items-center gap-1 text-[11px] text-muted-foreground hover:text-foreground"
                      >
                        {sourceSystemLabel(entry.sourceSystem)}
                        <ExternalLink className="h-3 w-3" />
                      </a>
                    </div>
                  </div>

                  <h3 className="mt-2 text-sm font-medium text-foreground">
                    {entry.enrichment?.headline ?? entry.title}
                  </h3>

                  {entry.enrichment ? (
                    <div className="mt-2 space-y-2 rounded-md border border-sky-500/20 bg-sky-500/[0.04] p-3">
                      <div className="flex items-center justify-between text-[10px] text-sky-300/90">
                        <span className="inline-flex items-center gap-1 font-medium">
                          <Sparkles className="h-3 w-3" />
                          Neutral AI-sammanfattning
                        </span>
                        <span className="font-mono-nums text-muted-foreground">
                          {entry.enrichment.model} · {entry.enrichment.promptVersion}
                        </span>
                      </div>
                      <p className="text-xs leading-relaxed text-foreground/90">
                        {entry.enrichment.summary}
                      </p>
                      {entry.enrichment.impacts.length > 0 && (
                        <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
                          {entry.enrichment.impacts.map((imp, idx) => (
                            <li key={idx}>{imp}</li>
                          ))}
                        </ul>
                      )}
                      {entry.enrichment.frictionRationale && (
                        <p className="border-t border-border/60 pt-1.5 text-[11px] text-muted-foreground">
                          <strong className="font-medium text-foreground/85">Bedömning:</strong>{" "}
                          {entry.enrichment.frictionRationale}
                        </p>
                      )}
                    </div>
                  ) : null}
                </article>
              ))}
            </div>
          )}
        </section>

        {/* Sidebar: Political Staff */}
        <aside className="space-y-4">
          <div className="rounded-lg border border-border bg-card/75 p-4">
            <h2 className="flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
              <UserCheck className="h-3.5 w-3.5 text-indigo-400" />
              Politisk stab ({politicalStaff.length})
            </h2>
            {politicalStaff.length === 0 ? (
              <p className="mt-2 text-xs text-muted-foreground">
                Inga statssekreterare registrerade för departementet ännu.
              </p>
            ) : (
              <ul className="mt-3 space-y-2">
                {politicalStaff.map((s) => (
                  <li
                    key={s.id}
                    className="rounded-md border border-border/70 bg-background/50 p-2.5 text-xs"
                  >
                    <p className="font-medium text-foreground">{s.fullName}</p>
                    <p className="mt-0.5 text-[11px] text-muted-foreground">
                      {s.roleTitle}
                      {s.reportsToName ? ` · hos ${s.reportsToName}` : ""}
                    </p>
                    <p className="mt-0.5 font-mono-nums text-[10px] text-muted-foreground/80">
                      Sedan {s.validFrom}
                    </p>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </aside>
      </div>
    </div>
  );
}
