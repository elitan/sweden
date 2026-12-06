// "/arende/:slug": one proposal, explained step by step – where it is, how long it has taken, what happens next.
import { ArrowLeft, ArrowUpRight, Building2, Check, Coins, FileText, MessageSquare, Scale, Vote } from "lucide-react";
import {
  api,
  type CaseTimelineDocument,
  type FollowUpMotion,
  type FrictionLevel,
  type PageProps,
  type ReviewRemarkItem,
  type VotePoint,
} from "northstack";
import { cn } from "@/lib/utils";
import { CaseCard } from "../../components/cases";
import {
  AFFECTED_GROUP_META,
  PARTY_NAMES,
  STAGE_META,
  STAGE_NEXT,
  STAGE_ORDER,
  committeeName,
  daysBetween,
  docTypeLabel,
  documentSentence,
  durationSv,
  formatBudgetSek,
  formatDateSv,
  isDecided,
  isFutureDate,
  outcomeLabel,
  partyColor,
  relativeDateSv,
  reviewStanceMeta,
  stageIndex,
  type StageKey,
} from "../../components/labels";
import { TOPIC_META, TopicTag } from "../../components/topics";
import { Portrait, SourceLink, StageDots, SummaryBlock } from "../../components/ui";

/** A short, human excerpt (e.g. a report's subtitle), skipping raw text dumps that just repeat the title. */
function usableExcerpt(doc: CaseTimelineDocument, caseTitle: string): string | null {
  const text = doc.summaryExcerpt?.trim();
  if (!text || text.length > 220) return null;
  if (text.startsWith(caseTitle) || text.startsWith(doc.title)) return null;
  return text;
}

export default function CaseDetailPage({ params }: PageProps<{ slug: string }>) {
  const data = api.gov.caseDetail.useQuery({ slug: params.slug });
  const {
    title,
    currentStage,
    startedDate,
    latestDate,
    decidedDate,
    frictionRating,
    department,
    departmentMinisters,
    leadEnrichment,
    timeline,
    topic,
    inForceDate,
    budgetImpactSek,
    budgetImpactSummary,
    affectedGroups,
    reviewRemarks,
    committeeCode,
    mentionedAgencies,
    relatedQuestions,
    relatedCases,
    votes,
    motions,
  } = data;

  const currentIdx = stageIndex(currentStage);
  const done = currentStage === "sfs";
  const headline = leadEnrichment?.headline || title;

  const docsByStage = new Map<StageKey, CaseTimelineDocument[]>();
  for (const doc of timeline) {
    const list = docsByStage.get(doc.stage) ?? [];
    list.push(doc);
    docsByStage.set(doc.stage, list);
  }
  // When did each step start? The first document published in it.
  const stageStart = new Map<StageKey, string>();
  for (const s of STAGE_ORDER) {
    const docs = docsByStage.get(s);
    if (docs?.length) stageStart.set(s, docs.map((d) => d.publishedDate).sort()[0]!);
  }
  const stagesWithDocs = STAGE_ORDER.filter((s) => stageStart.has(s));
  /** When the step ended: the start of the next later step. `null` = still ongoing, `undefined` = unknown. */
  function stageEnd(s: StageKey): string | null | undefined {
    const start = stageStart.get(s)!;
    const later = stagesWithDocs.slice(stagesWithDocs.indexOf(s) + 1);
    if (later.length > 0) {
      // Documents are sometimes published out of order; then the length of the step is unknown.
      const end = stageStart.get(later[0]!)!;
      return end >= start ? end : undefined;
    }
    if (s === currentStage) return null;
    return decidedDate && decidedDate >= start ? decidedDate : undefined;
  }

  const currentSince = stageStart.get(currentStage) ?? latestDate;
  const totalDays = daysBetween(startedDate, decidedDate);
  const mainDoc = [...timeline].reverse().find((d) => d.stage === currentStage) ?? timeline[timeline.length - 1];
  const betDoc = [...timeline].reverse().find((d) => d.docType === "bet");
  const summarySource =
    timeline.find((d) => d.enrichment && leadEnrichment && d.enrichment.headline === leadEnrichment.headline)?.sourceUrl ?? mainDoc?.sourceUrl;
  const reviewDocs = timeline.filter((d) => d.docType === "lagradsremiss" || d.docType === "remiss");
  const reviewRationale =
    timeline.find((d) => (d.docType === "lagradsremiss" || d.docType === "remiss") && d.enrichment?.frictionRationale)?.enrichment
      ?.frictionRationale ??
    leadEnrichment?.frictionRationale ??
    timeline.find((d) => d.enrichment?.frictionRationale)?.enrichment?.frictionRationale ??
    null;
  const effectiveFriction: FrictionLevel | null =
    frictionRating ??
    leadEnrichment?.frictionRating ??
    timeline.find((d) => d.enrichment?.frictionRating)?.enrichment?.frictionRating ??
    null;
  const latestIsFuture = isFutureDate(latestDate);
  const betIsFuture = currentStage === "bet" && (!decidedDate || isFutureDate(decidedDate));

  let nowText = STAGE_META[currentStage].now;
  let nextText = STAGE_NEXT[currentStage];
  if (currentStage === "bet") {
    if (betDoc?.outcome === "approved") {
      nowText = "Riksdagen har röstat ja";
      nextText =
        "Riksdagen har sagt ja till förslaget. Regeringen utfärdar lagen, som publiceras i Svensk författningssamling och börjar gälla från ikraftträdandedatumet.";
    } else if (betDoc?.outcome === "rejected") {
      nowText = "Riksdagen sa nej till förslaget";
      nextText = "Förslaget avslogs i riksdagen och blir inte lag.";
    } else if (betIsFuture) {
      nowText = "Utskottet bereder förslaget inför omröstning";
      nextText = "Riksdagen debatterar och röstar om utskottets förslag. Om riksdagen säger ja utfärdar regeringen lagen.";
    }
  }
  const riksdagOutcomeText =
    betDoc?.outcome === "approved" ? "Bifall (ja)" : betDoc?.outcome === "rejected" ? "Avslag (nej)" : null;

  return (
    <div className="space-y-14">
      <title>{`${headline} · Sweden`}</title>

      <nav className="flex flex-wrap items-center gap-2 text-sm text-muted-foreground" aria-label="Brödsmulor">
        <a
          href={topic ? `/lagforslag?amne=${topic}` : "/lagforslag"}
          className="inline-flex items-center gap-1.5 hover:text-foreground"
        >
          <ArrowLeft className="h-4 w-4" />
          {topic ? TOPIC_META[topic].label : "Alla lagförslag"}
        </a>
        {topic && (
          <>
            <span aria-hidden>·</span>
            <a href="/lagforslag" className="hover:text-foreground">
              Alla lagförslag
            </a>
          </>
        )}
      </nav>

      <header className="max-w-3xl">
        <p className="flex flex-wrap items-center gap-3 text-sm font-medium text-primary">
          <TopicTag topic={topic} />
          {department ? (
            <a href={`/departement/${department.slug}`} className="hover:underline">
              {department.name}
            </a>
          ) : (
            "Regeringen"
          )}
        </p>
        <h1 className="mt-3 text-[2.25rem] font-semibold leading-[1.05] tracking-[-0.035em] sm:text-6xl">{headline}</h1>
        {headline !== title && <p className="mt-3 text-base text-muted-foreground">Officiell titel: {title}</p>}
        {departmentMinisters.length > 0 && (
          <div className="mt-6 flex flex-wrap items-center gap-3">
            {departmentMinisters.slice(0, 3).map((m) => (
              <a
                key={m.id}
                href={`/minister/${m.slug}`}
                className="group inline-flex items-center gap-2.5 rounded-full bg-surface py-1.5 pl-1.5 pr-4 transition hover:bg-black/[0.06]"
              >
                <Portrait name={m.fullName} url={m.portraitUrl} size="sm" />
                <span className="text-sm">
                  <span className="font-medium text-foreground group-hover:text-primary">{m.fullName}</span>
                  <span className="text-muted-foreground"> · {m.roleTitle.toLowerCase()}</span>
                </span>
              </a>
            ))}
          </div>
        )}
      </header>

      {/* Three plain answers */}
      <section className="grid grid-cols-1 gap-6 border-y border-border py-8 sm:grid-cols-3">
        <div>
          <p className="text-sm text-muted-foreground">Var är förslaget?</p>
          <p className="mt-1 text-2xl font-semibold tracking-tight">
            Steg {STAGE_META[currentStage].step} av 7: {STAGE_META[currentStage].title}
          </p>
        </div>
        <div>
          <p className="text-sm text-muted-foreground">{decidedDate ? "Tid från start till beslut" : "Tid sedan starten"}</p>
          <p className="mt-1 text-2xl font-semibold tracking-tight">{durationSv(totalDays)}</p>
          <p className="text-sm text-muted-foreground">Startade {formatDateSv(startedDate)}</p>
        </div>
        {inForceDate ? (
          <div>
            <p className="text-sm text-muted-foreground">När börjar det gälla?</p>
            <p className="mt-1 text-2xl font-semibold tracking-tight">{formatDateSv(inForceDate)}</p>
            <p className="text-sm text-muted-foreground">
              {isDecided(currentStage) ? "Enligt riksdagens beslut" : "Föreslaget datum – kan ändras"}
            </p>
          </div>
        ) : (
          <div>
            <p className="text-sm text-muted-foreground">{latestIsFuture ? "Planerat beslut" : "Senaste nytt"}</p>
            <p className="mt-1 text-2xl font-semibold tracking-tight">{relativeDateSv(latestDate)}</p>
            <p className="text-sm text-muted-foreground">{formatDateSv(latestDate)}</p>
          </div>
        )}
      </section>

      {/* Tracker + now / next */}
      <section className="rounded-3xl bg-surface p-6 sm:p-10">
        <ol className="hidden grid-cols-7 sm:grid">
          {STAGE_ORDER.map((s, i) => {
            const reached = i <= currentIdx;
            const isCurrent = i === currentIdx;
            return (
              <li key={s} className="relative flex flex-col items-center text-center">
                {i > 0 && <span className={cn("absolute right-1/2 top-3.5 h-0.5 w-full -translate-y-1/2", reached ? "bg-primary" : "bg-border")} />}
                <span
                  className={cn(
                    "relative z-10 flex h-7 w-7 items-center justify-center rounded-full text-xs font-semibold",
                    reached ? "bg-primary text-primary-foreground" : "border-2 border-border bg-white text-muted-foreground",
                    isCurrent && !done && "ring-[6px] ring-primary/15",
                  )}
                >
                  {reached && !isCurrent ? <Check className="h-3.5 w-3.5" /> : STAGE_META[s].step}
                </span>
                <span className={cn("mt-3 text-xs", isCurrent ? "font-semibold text-foreground" : reached ? "text-foreground" : "text-muted-foreground")}>
                  {STAGE_META[s].title}
                </span>
              </li>
            );
          })}
        </ol>
        <div className="sm:hidden">
          <StageDots stage={currentStage} />
        </div>

        <div className="mt-8 grid gap-6 border-t border-border pt-6 md:grid-cols-2 md:gap-10">
          <div>
            <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">Just nu</p>
            <p className="mt-2 text-lg font-semibold">{nowText}</p>
            {!done && !isFutureDate(currentSince) && (
              <p className="mt-1 text-sm text-muted-foreground">
                I det här steget sedan {formatDateSv(currentSince)} ({durationSv(daysBetween(currentSince))})
              </p>
            )}
            {!done && isFutureDate(currentSince) && (
              <p className="mt-1 text-sm text-muted-foreground">
                Planerat till {formatDateSv(currentSince)}
              </p>
            )}
          </div>
          <div>
            <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">{done ? "Klart" : "Vad händer sen?"}</p>
            <p className="mt-2 leading-relaxed text-foreground/90">{nextText}</p>
          </div>
        </div>
      </section>

      <div className="grid gap-12 lg:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <div className="space-y-14">
          {leadEnrichment?.summary ? (
            <SummaryBlock summary={leadEnrichment.summary} impacts={leadEnrichment.impacts} explainer={leadEnrichment.explainer} sourceUrl={summarySource} />
          ) : (
            <div className="rounded-2xl bg-surface p-5 sm:p-6">
              <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">Vad handlar det om?</p>
              <p className="mt-2 text-base leading-relaxed text-foreground">
                {STAGE_META[currentStage].title === "Utredning"
                  ? `En statlig utredning har tittat på frågan ”${title}” och lämnat förslag till regeringen.`
                  : `Förslaget gäller ”${title}”.`}{" "}
                En kort sammanfattning på vanlig svenska tas fram och visas här så snart den är klar.
              </p>
              {mainDoc && (
                <div className="mt-4">
                  <SourceLink href={mainDoc.sourceUrl}>Läs originalet{mainDoc.canonicalCode ? ` (${mainDoc.canonicalCode})` : ""}</SourceLink>
                </div>
              )}
            </div>
          )}

          {(budgetImpactSek !== null || budgetImpactSummary) && (
            <section className="rounded-3xl bg-surface p-6 sm:p-8">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <h2 className="inline-flex items-center gap-2 text-xl font-semibold tracking-tight">
                  <Coins className="h-5 w-5 text-primary" />
                  Ekonomisk påverkan
                </h2>
                {budgetImpactSek !== null && (
                  <span
                    className={cn(
                      "rounded-full px-3 py-1 text-sm font-semibold tabular-nums",
                      budgetImpactSek < 0
                        ? "bg-rose-50 text-rose-800"
                        : budgetImpactSek > 0
                          ? "bg-emerald-50 text-emerald-800"
                          : "bg-black/[0.05] text-foreground",
                    )}
                  >
                    {formatBudgetSek(budgetImpactSek)}
                  </span>
                )}
              </div>
              {budgetImpactSummary && <p className="mt-3 leading-relaxed text-foreground/90">{budgetImpactSummary}</p>}
              <p className="mt-3 text-xs text-muted-foreground">
                Helårseffekt ur statens perspektiv enligt dokumentets konsekvensanalys (minus = ökad kostnad/minskad intäkt, plus = besparing/ökad intäkt).
              </p>
            </section>
          )}

          <ReviewSection
            currentIdx={currentIdx}
            friction={effectiveFriction}
            rationale={reviewRationale}
            remarks={reviewRemarks}
            reviewDocs={reviewDocs}
          />

          {votes.length > 0 && <VotingSection votes={votes} />}

          {motions.length > 0 && <MotionsSection motions={motions} />}

          <section>
            <h2 className="text-xl font-semibold tracking-tight">Steg för steg</h2>
            <p className="mt-1 text-sm text-muted-foreground">Vad som har hänt i varje steg, och hur lång tid det tog.</p>
            <ol className="mt-8">
              {STAGE_ORDER.map((s, i) => {
                const docs = docsByStage.get(s) ?? [];
                const reached = i <= currentIdx;
                const isCurrent = i === currentIdx;
                const isNext = i === currentIdx + 1;
                const last = i === STAGE_ORDER.length - 1;
                const start = stageStart.get(s);
                const end = start ? stageEnd(s) : null;
                return (
                  <li key={s} className="relative grid grid-cols-[2rem_1fr] gap-4 pb-10">
                    {!last && <span className={cn("absolute bottom-0 left-4 top-9 w-px", i < currentIdx ? "bg-primary/40" : "bg-border")} aria-hidden />}
                    <span
                      className={cn(
                        "relative z-10 mt-0.5 flex h-8 w-8 items-center justify-center rounded-full text-xs font-semibold",
                        reached ? "bg-primary text-primary-foreground" : "border border-border bg-white text-muted-foreground",
                        isCurrent && !done && "ring-[5px] ring-primary/15",
                      )}
                    >
                      {reached && !isCurrent ? <Check className="h-3.5 w-3.5" /> : STAGE_META[s].step}
                    </span>

                    <div className="min-w-0 pt-1">
                      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                        <p className={cn("text-lg font-semibold", reached ? "text-foreground" : "text-muted-foreground")}>{STAGE_META[s].title}</p>
                        {isCurrent && !done && <span className="rounded-full bg-primary px-2.5 py-0.5 text-xs font-medium text-primary-foreground">Här är förslaget nu</span>}
                        {isNext && <span className="rounded-full bg-accent px-2.5 py-0.5 text-xs font-medium text-accent-foreground">Nästa steg</span>}
                      </div>

                      {start && (
                        <p className="mt-1 text-sm text-foreground">
                          {formatDateSv(start)}
                          {end && end !== start && ` – ${formatDateSv(end)}`}
                          {end !== undefined && (
                            <span className="text-muted-foreground">
                              {" · "}
                              {end ? durationSv(daysBetween(start, end)) : `pågår, ${durationSv(daysBetween(start))} hittills`}
                            </span>
                          )}
                        </p>
                      )}

                      <p className={cn("mt-2 max-w-2xl text-sm leading-relaxed", reached ? "text-muted-foreground" : "text-muted-foreground/80")}>
                        {reached ? STAGE_META[s].explain : STAGE_META[s].hint + "."}
                      </p>

                      {docs.length > 0 && (
                        <ul className="mt-4 space-y-3">
                          {docs.map((d) => (
                            <DocumentCard key={d.documentId} doc={d} caseTitle={title} />
                          ))}
                        </ul>
                      )}
                      {reached && docs.length === 0 && (
                        <p className="mt-2 text-xs text-muted-foreground">Vi har inte hittat något dokument för det här steget. Det kan ha hoppats över.</p>
                      )}
                    </div>
                  </li>
                );
              })}
            </ol>
          </section>

          {relatedQuestions.length > 0 && (
            <section>
              <h2 className="flex items-center gap-2 text-xl font-semibold tracking-tight">
                <MessageSquare className="h-5 w-5 text-primary" />
                Debatt i riksdagen
              </h2>
              <p className="mt-1 text-sm text-muted-foreground">
                Skriftliga frågor och interpellationer som berör samma område.
              </p>
              <ol className="mt-5 divide-y divide-border border-y border-border">
                {relatedQuestions.map((q) => (
                  <li key={q.documentId} className="py-4">
                    <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
                      <span className="font-medium text-primary">{docTypeLabel(q.docType)}</span>
                      {q.canonicalCode && <span>· {q.canonicalCode}</span>}
                      <span>· {formatDateSv(q.submittedDate ?? q.publishedDate)}</span>
                      {q.answeredDate ? (
                        <span className="rounded-full bg-emerald-50 px-2 py-0.5 font-medium text-emerald-700">Besvarad</span>
                      ) : (
                        <span className="rounded-full bg-amber-50 px-2 py-0.5 font-medium text-amber-800">Väntar på svar</span>
                      )}
                    </div>
                    <a
                      href={q.sourceUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="mt-1 inline-flex items-baseline gap-1 font-medium leading-snug text-foreground hover:text-primary"
                    >
                      <span>{q.title}</span>
                      <ArrowUpRight className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                    </a>
                    {q.addressedMinisterName && q.addressedMinisterSlug && (
                      <p className="mt-1 text-xs text-muted-foreground">
                        Till{" "}
                        <a href={`/minister/${q.addressedMinisterSlug}`} className="font-medium text-foreground hover:text-primary hover:underline">
                          {q.addressedMinisterName}
                        </a>
                      </p>
                    )}
                  </li>
                ))}
              </ol>
            </section>
          )}
        </div>

        <aside className="space-y-6">
          <div className="rounded-3xl bg-surface p-6 text-sm">
            <h2 className="font-semibold text-foreground">Fakta</h2>
            <dl className="mt-4 space-y-3">
              <div className="flex items-baseline justify-between gap-4">
                <dt className="text-muted-foreground">Ansvarigt departement</dt>
                <dd className="text-right font-medium text-foreground">
                  {department ? (
                    <a href={`/departement/${department.slug}`} className="text-primary hover:underline">
                      {department.name}
                    </a>
                  ) : (
                    "—"
                  )}
                </dd>
              </div>
              {committeeCode && (
                <div className="flex items-baseline justify-between gap-4">
                  <dt className="text-muted-foreground">Riksdagsutskott</dt>
                  <dd className="text-right font-medium text-foreground">
                    <a href={`/lagforslag?utskott=${encodeURIComponent(committeeCode)}`} className="text-primary hover:underline">
                      {committeeName(committeeCode)}
                    </a>
                  </dd>
                </div>
              )}
              <Fact label="Första dokumentet" value={formatDateSv(startedDate)} />
              <Fact label="Senaste dokumentet" value={formatDateSv(latestDate)} />
              {decidedDate && <Fact label={isFutureDate(decidedDate) ? "Planerat beslut" : "Riksdagen beslutade"} value={formatDateSv(decidedDate)} />}
              {riksdagOutcomeText && <Fact label="Utfall i riksdagen" value={riksdagOutcomeText} />}
              {inForceDate && <Fact label="Börjar gälla" value={formatDateSv(inForceDate)} />}
              {budgetImpactSek !== null && <Fact label="Budgetpåverkan" value={formatBudgetSek(budgetImpactSek)} />}
              {topic && <Fact label="Ämne" value={TOPIC_META[topic].label} />}
              <Fact label={decidedDate ? "Tid till beslut" : "Tid hittills"} value={durationSv(totalDays)} />
              <Fact label="Dokument i ärendet" value={String(timeline.length)} />
            </dl>
            {affectedGroups.length > 0 && (
              <div className="mt-5 border-t border-border pt-4">
                <p className="text-xs font-medium text-muted-foreground">Berör främst</p>
                <div className="mt-2 flex flex-wrap gap-1.5">
                  {affectedGroups.map((g) => (
                    <a
                      key={g}
                      href={`/lagforslag?grupp=${g}`}
                      className="rounded-full bg-white px-2.5 py-1 text-xs font-medium text-foreground ring-1 ring-border transition-colors hover:bg-primary hover:text-primary-foreground hover:ring-primary"
                    >
                      {AFFECTED_GROUP_META[g].short}
                    </a>
                  ))}
                </div>
              </div>
            )}
            <p className="mt-5 border-t border-border pt-4 text-xs leading-relaxed text-muted-foreground">
              Alla dokument kommer från riksdagen och regeringen. Vi kopplar ihop dem automatiskt.{" "}
              <a href="/om#metod" className="text-primary hover:underline">
                Så gör vi
              </a>
            </p>
          </div>

          {mentionedAgencies.length > 0 && (
            <div className="rounded-3xl bg-surface p-6 text-sm">
              <h2 className="flex items-center gap-2 font-semibold text-foreground">
                <Building2 className="h-4 w-4 text-primary" />
                Berörda myndigheter
              </h2>
              <p className="mt-1 text-xs text-muted-foreground">
                Myndigheter som nämns i förslaget. Klicka för att se fler förslag som berör dem.
              </p>
              <div className="mt-4 flex flex-wrap gap-2">
                {mentionedAgencies.map((ag) => (
                  <a
                    key={ag.id}
                    href={`/lagforslag?q=${encodeURIComponent(ag.name)}`}
                    className="rounded-full bg-white px-3 py-1.5 text-xs font-medium text-foreground shadow-[0_1px_2px_rgba(0,0,0,0.06)] transition hover:bg-primary hover:text-primary-foreground"
                  >
                    {ag.name}
                  </a>
                ))}
              </div>
            </div>
          )}
        </aside>
      </div>

      {relatedCases.length > 0 && (
        <section className="border-t border-border pt-12">
          <div className="flex items-baseline justify-between gap-4">
            <div>
              <h2 className="text-2xl font-semibold tracking-tight">Fler förslag inom samma område</h2>
              <p className="mt-1 text-sm text-muted-foreground">
                {topic ? `Andra lagförslag inom ${TOPIC_META[topic].label.toLowerCase()}.` : "Andra förslag från samma departement."}
              </p>
            </div>
            <a
              href={topic ? `/lagforslag?amne=${topic}` : department ? `/departement/${department.slug}` : "/lagforslag"}
              className="shrink-0 text-sm font-medium text-primary hover:underline"
            >
              Visa alla →
            </a>
          </div>
          <div className="mt-6 grid gap-4 md:grid-cols-2">
            {relatedCases.map((c) => (
              <CaseCard key={c.id} item={c} />
            ))}
          </div>
        </section>
      )}
    </div>
  );
}

function ReviewSection({
  currentIdx,
  friction,
  rationale,
  remarks,
  reviewDocs,
}: {
  currentIdx: number;
  friction: FrictionLevel | null;
  rationale: string | null;
  remarks: ReviewRemarkItem[];
  reviewDocs: CaseTimelineDocument[];
}) {
  const hasContent = remarks.length > 0 || reviewDocs.length > 0 || Boolean(rationale) || (friction !== null && friction !== "neutral");
  const stance = friction && friction !== "neutral" ? reviewStanceMeta(friction) : null;

  return (
    <section className="rounded-3xl bg-surface p-6 sm:p-8">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="inline-flex items-center gap-2 text-xl font-semibold tracking-tight">
            <Scale className="h-5 w-5 text-primary" />
            Remiss &amp; Lagrådet
          </h2>
          <p className="mt-1 text-sm text-muted-foreground">
            Synpunkter från remissinstanser och juridisk granskning innan riksdagen beslutar.
          </p>
        </div>
        {stance && (
          <span className={cn("rounded-full border px-3 py-1 text-xs font-semibold", stance.className)}>{stance.label}</span>
        )}
      </div>

      {!hasContent ? (
        <p className="mt-5 text-sm leading-relaxed text-muted-foreground">
          {currentIdx < 2
            ? "Förslaget har inte nått remiss- eller Lagrådssteget ännu. När myndigheter, kommuner och Lagrådet granskat förslaget visas deras synpunkter och dokument här."
            : "Inga detaljerade remiss- eller Lagrådssynpunkter är extraherade för det här ärendet ännu."}
        </p>
      ) : (
        <div className="mt-6 space-y-6">
          {rationale && (
            <div className="rounded-2xl bg-white p-4 text-sm leading-relaxed text-foreground ring-1 ring-border/70">
              <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">Samlad bedömning</p>
              <p className="mt-1.5">{rationale}</p>
            </div>
          )}

          {remarks.length > 0 && (
            <ul className="space-y-3">
              {remarks.map((r) => {
                const isLagradet = r.body.toLowerCase().includes("lagråd");
                const meta = reviewStanceMeta(r.stance);
                return (
                  <li
                    key={`${r.body}-${r.summary.slice(0, 24)}`}
                    className={cn(
                      "rounded-2xl bg-white p-4 ring-1",
                      isLagradet ? "ring-primary/35" : "ring-border/70",
                    )}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <p className="font-semibold text-foreground">{r.body}</p>
                      <span className={cn("rounded-full border px-2.5 py-0.5 text-xs font-medium", meta.className)}>
                        {meta.label}
                      </span>
                    </div>
                    <p className="mt-1.5 text-sm leading-relaxed text-muted-foreground">{r.summary}</p>
                  </li>
                );
              })}
            </ul>
          )}

          {reviewDocs.length > 0 && (
            <div className="border-t border-border pt-4">
              <p className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                Remiss- och lagrådsdokument ({reviewDocs.length})
              </p>
              <ul className="mt-3 space-y-2.5">
                {reviewDocs.map((d) => (
                  <li key={d.documentId} className="flex flex-wrap items-baseline justify-between gap-2 text-sm">
                    <span className="min-w-0">
                      <span className="font-medium text-foreground">{docTypeLabel(d.docType)}</span>
                      {d.canonicalCode && <span className="ml-1.5 text-xs text-muted-foreground">{d.canonicalCode}</span>}
                      <span className="ml-2 text-xs text-muted-foreground">{formatDateSv(d.publishedDate)}</span>
                    </span>
                    <SourceLink href={d.sourceUrl}>Läs underlaget</SourceLink>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </div>
      )}
    </section>
  );
}

function VotingSection({ votes }: { votes: VotePoint[] }) {
  return (
    <section className="rounded-3xl bg-surface p-6 sm:p-8">
      <h2 className="flex items-center gap-2 text-xl font-semibold tracking-tight">
        <Vote className="h-5 w-5 text-primary" />
        Så röstade partierna i riksdagen
      </h2>
      <p className="mt-1 text-sm text-muted-foreground">
        Resultat från riksdagens voteringar för det här ärendet.
      </p>
      <div className="mt-6 space-y-6">
        {votes.slice(0, 4).map((v) => {
          const cast = Math.max(1, v.totalYes + v.totalNo + v.totalAbstain);
          const yesPct = (v.totalYes / cast) * 100;
          const noPct = (v.totalNo / cast) * 100;
          const absPct = (v.totalAbstain / cast) * 100;
          const yesParties = v.parties.filter((p) => p.party !== "-" && p.yes > p.no && p.yes >= p.abstain);
          const noParties = v.parties.filter((p) => p.party !== "-" && p.no > p.yes && p.no >= p.abstain);
          const absParties = v.parties.filter((p) => p.party !== "-" && p.abstain > p.yes && p.abstain > p.no);
          return (
            <div key={`${v.point}-${v.title}`} className="rounded-2xl bg-white p-5 shadow-[0_1px_2px_rgba(0,0,0,0.05)]">
              <div className="flex flex-wrap items-baseline justify-between gap-2">
                <p className="font-semibold text-foreground">
                  {v.point ? `Punkt ${v.point}: ` : ""}
                  {v.title || "Omröstning i kammaren"}
                </p>
                <p className="text-xs font-medium tabular-nums text-muted-foreground">
                  <span className="text-emerald-700">{v.totalYes} ja</span> ·{" "}
                  <span className="text-rose-700">{v.totalNo} nej</span>
                  {v.totalAbstain > 0 && <> · {v.totalAbstain} avstår</>}
                </p>
              </div>
              {v.caption && <p className="mt-1 text-xs text-muted-foreground">{v.caption}</p>}

              <div className="mt-3 flex h-2.5 overflow-hidden rounded-full bg-border/60" role="img" aria-label={`${v.totalYes} ja, ${v.totalNo} nej, ${v.totalAbstain} avstår`}>
                {yesPct > 0 && <span className="bg-emerald-500" style={{ width: `${yesPct}%` }} />}
                {noPct > 0 && <span className="bg-rose-500" style={{ width: `${noPct}%` }} />}
                {absPct > 0 && <span className="bg-zinc-400" style={{ width: `${absPct}%` }} />}
              </div>

              <div className="mt-4 grid gap-3 text-xs sm:grid-cols-3">
                {yesParties.length > 0 && (
                  <div>
                    <p className="font-medium text-emerald-700">Röstade ja</p>
                    <div className="mt-1.5 flex flex-wrap gap-1.5">
                      {yesParties.map((p) => (
                        <PartyVotePill key={p.party} party={p.party} count={p.yes} />
                      ))}
                    </div>
                  </div>
                )}
                {noParties.length > 0 && (
                  <div>
                    <p className="font-medium text-rose-700">Röstade nej</p>
                    <div className="mt-1.5 flex flex-wrap gap-1.5">
                      {noParties.map((p) => (
                        <PartyVotePill key={p.party} party={p.party} count={p.no} />
                      ))}
                    </div>
                  </div>
                )}
                {absParties.length > 0 && (
                  <div>
                    <p className="font-medium text-muted-foreground">Avstod</p>
                    <div className="mt-1.5 flex flex-wrap gap-1.5">
                      {absParties.map((p) => (
                        <PartyVotePill key={p.party} party={p.party} count={p.abstain} />
                      ))}
                    </div>
                  </div>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
}

function PartyVotePill({ party, count }: { party: string; count: number }) {
  return (
    <span
      title={PARTY_NAMES[party] ?? party}
      className="inline-flex items-center gap-1.5 rounded-full bg-surface px-2.5 py-1 font-medium text-foreground tabular-nums"
    >
      <span className="h-2 w-2 rounded-full" style={{ backgroundColor: partyColor(party) }} />
      {party}
      <span className="text-muted-foreground">{count}</span>
    </span>
  );
}

function MotionsSection({ motions }: { motions: FollowUpMotion[] }) {
  return (
    <section>
      <h2 className="flex items-center gap-2 text-xl font-semibold tracking-tight">
        <FileText className="h-5 w-5 text-primary" />
        Motförslag och motioner ({motions.length})
      </h2>
      <p className="mt-1 text-sm text-muted-foreground">
        Motioner från riksdagsledamöter som behandlas i samma ärende.
      </p>
      <ol className="mt-5 divide-y divide-border border-y border-border">
        {motions.slice(0, 10).map((m) => (
          <li key={m.dokId} className="py-4">
            <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
              <span className="font-medium text-foreground">{m.code}</span>
              {m.party && (
                <span className="inline-flex items-center gap-1.5 rounded-full bg-surface px-2 py-0.5 font-medium text-foreground">
                  <span className="h-2 w-2 rounded-full" style={{ backgroundColor: partyColor(m.party) }} />
                  {PARTY_NAMES[m.party] ?? m.party}
                </span>
              )}
              {m.subtitle && <span>· {m.subtitle}</span>}
            </div>
            <a
              href={m.sourceUrl}
              target="_blank"
              rel="noreferrer"
              className="mt-1 inline-flex items-baseline gap-1 font-medium leading-snug text-foreground hover:text-primary"
            >
              <span>{m.title || m.code}</span>
              <ArrowUpRight className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
            </a>
          </li>
        ))}
      </ol>
    </section>
  );
}

function Fact({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-baseline justify-between gap-4">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="text-right font-medium text-foreground">{value}</dd>
    </div>
  );
}

function DocumentCard({ doc: d, caseTitle }: { doc: CaseTimelineDocument; caseTitle: string }) {
  const outcome = d.outcome ? outcomeLabel(d.outcome) : null;
  const excerpt = d.enrichment?.summary || usableExcerpt(d, caseTitle);
  return (
    <li className="rounded-2xl bg-surface p-4 sm:p-5">
      <p className="text-xs text-muted-foreground">
        {formatDateSv(d.publishedDate)} · {d.canonicalCode ?? docTypeLabel(d.docType)}
      </p>
      <p className="mt-1 font-medium text-foreground">
        {documentSentence(d.docType)}
        {d.docType === "bet" && d.decidedDate && `. Riksdagen röstade ${formatDateSv(d.decidedDate)}`}
        {outcome && <span className="ml-2 rounded-full bg-emerald-50 px-2 py-0.5 text-xs font-medium text-emerald-700">{outcome}</span>}
      </p>
      {d.title !== caseTitle && <p className="mt-1 text-sm text-foreground/80">”{d.title}”</p>}
      {excerpt && <p className="mt-2 text-sm leading-relaxed text-muted-foreground">{excerpt}</p>}
      <a href={d.sourceUrl} target="_blank" rel="noreferrer" className="mt-3 inline-flex items-center gap-0.5 text-sm font-medium text-primary hover:underline">
        Läs dokumentet <ArrowUpRight className="h-3.5 w-3.5" />
      </a>
    </li>
  );
}
