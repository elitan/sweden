import {
  ArrowLeft,
  Calendar,
  CheckCircle2,
  Clock,
  ExternalLink,
  FileText,
  GitCommitHorizontal,
  Sparkles,
} from "lucide-react";
import { api, type PageProps } from "northstack";
import { cn } from "@/lib/utils";
import { FrictionBadge } from "../../components/friction-pill";
import {
  STAGE_META,
  STAGE_ORDER,
  docTypeBadgeClass,
  docTypeLabel,
  linkSourceLabel,
  partyDotColor,
  sourceSystemLabel,
} from "../../components/labels";

export default function CaseDetailPage({ params }: PageProps<{ slug: string }>) {
  const data = api.gov.caseDetail.useQuery({ slug: params.slug });
  const {
    title,
    currentStage,
    startedDate,
    latestDate,
    decidedDate,
    cycleTimeDays,
    frictionRating,
    department,
    departmentMinisters,
    leadEnrichment,
    timeline,
  } = data;

  const reachedStages = new Set(timeline.map((item) => item.stage));
  const currentStageIdx = STAGE_ORDER.indexOf(currentStage);

  return (
    <div className="space-y-6">
      <title>{`${title} — Ärendevy · Regeringskollen`}</title>

      {/* Breadcrumb */}
      <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
        <a href="/" className="inline-flex items-center gap-1 hover:text-foreground">
          <ArrowLeft className="h-3.5 w-3.5" />
          Översikt
        </a>
        {department && (
          <>
            <span>/</span>
            <a href={`/org?dept=${department.slug}`} className="hover:text-foreground">
              {department.name}
            </a>
          </>
        )}
        <span>/</span>
        <span className="truncate text-foreground">Ärende</span>
      </div>

      {/* Header Card */}
      <section className="rounded-xl border border-border bg-card/85 p-5">
        <div className="flex flex-wrap items-center gap-2">
          <span
            className={cn(
              "rounded border px-2 py-0.5 text-xs font-medium",
              STAGE_META[currentStage].badgeClass,
            )}
          >
            Aktuellt steg: {STAGE_META[currentStage].label}
          </span>
          <FrictionBadge rating={frictionRating} />
          {department && (
            <a
              href={`/org?dept=${department.slug}`}
              className="rounded border border-border bg-muted/60 px-2 py-0.5 text-xs font-medium text-foreground/90 hover:border-sky-500/40"
            >
              {department.code} · {department.name}
            </a>
          )}
        </div>

        <h1 className="mt-3 text-xl font-semibold tracking-tight text-foreground sm:text-2xl">
          {leadEnrichment?.headline ?? title}
        </h1>
        {leadEnrichment && leadEnrichment.headline !== title && (
          <p className="mt-1 text-xs text-muted-foreground">Officiell titel: {title}</p>
        )}

        <div className="mt-4 flex flex-wrap items-center gap-x-5 gap-y-2 text-xs text-muted-foreground">
          <span className="inline-flex items-center gap-1.5 font-mono-nums">
            <Calendar className="h-3.5 w-3.5" />
            Start: {startedDate}
          </span>
          <span className="inline-flex items-center gap-1.5 font-mono-nums">
            <GitCommitHorizontal className="h-3.5 w-3.5" />
            Senaste aktivitet: {latestDate}
          </span>
          <span className="inline-flex items-center gap-1.5 font-mono-nums">
            <Clock className="h-3.5 w-3.5" />
            {cycleTimeDays !== null
              ? `Ledtid: ${cycleTimeDays} dagar (beslut ${decidedDate})`
              : decidedDate
                ? `Beslut: ${decidedDate}`
                : "Pågående ärende"}
          </span>
          <span className="inline-flex items-center gap-1.5 font-mono-nums">
            <FileText className="h-3.5 w-3.5" />
            {timeline.length} länkade källdokument
          </span>
        </div>

        {/* Active ministers in responsible department */}
        {departmentMinisters.length > 0 && (
          <div className="mt-4 flex flex-wrap items-center gap-2 border-t border-border/80 pt-3">
            <span className="text-[11px] text-muted-foreground">Ansvarigt departements statsråd:</span>
            {departmentMinisters.map((m) => (
              <a
                key={m.id}
                href={`/minister/${m.slug}`}
                className="inline-flex items-center gap-1.5 rounded-md border border-border bg-background/60 px-2 py-0.5 text-[11px] text-foreground hover:border-sky-500/40 hover:text-sky-200"
              >
                <span className={cn("h-1.5 w-1.5 rounded-full", partyDotColor(m.party))} />
                <span>{m.fullName}</span>
                <span className="text-muted-foreground">· {m.roleTitle}</span>
              </a>
            ))}
          </div>
        )}

        {/* 7-Step Horizontal Stage Stepper */}
        <div className="mt-5 grid grid-cols-7 gap-1.5" aria-label="Lagstiftningsprocessens steg">
          {STAGE_ORDER.map((stage, idx) => {
            const hasDoc = reachedStages.has(stage);
            const passed = idx <= currentStageIdx;
            return (
              <div
                key={stage}
                className={cn(
                  "rounded-md border px-2 py-1.5 text-center",
                  hasDoc
                    ? STAGE_META[stage].badgeClass
                    : passed
                      ? "border-border/80 bg-muted/30 text-muted-foreground"
                      : "border-border/50 bg-background/30 text-muted-foreground/50",
                )}
              >
                <div className="text-[10px] font-medium">{STAGE_META[stage].short}</div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Opper.ai Neutral Summary Panel */}
      <section className="rounded-xl border border-border bg-card/75 p-5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="inline-flex items-center gap-1.5 text-sm font-semibold text-foreground">
            <Sparkles className="h-4 w-4 text-sky-400" />
            Neutral AI-sammanfattning (Opper.ai)
          </h2>
          {leadEnrichment && (
            <span className="font-mono-nums text-[11px] text-muted-foreground">
              Modell: {leadEnrichment.model} · prompt {leadEnrichment.promptVersion}
            </span>
          )}
        </div>

        {leadEnrichment ? (
          <div className="mt-3 space-y-3">
            <p className="text-sm leading-relaxed text-foreground/95">{leadEnrichment.summary}</p>
            {leadEnrichment.impacts.length > 0 && (
              <div>
                <h3 className="text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
                  Konkreta effekter
                </h3>
                <ul className="mt-1.5 space-y-1">
                  {leadEnrichment.impacts.map((imp, idx) => (
                    <li key={idx} className="flex items-start gap-2 text-xs text-foreground/90">
                      <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-400/80" />
                      <span>{imp}</span>
                    </li>
                  ))}
                </ul>
              </div>
            )}
            {leadEnrichment.frictionRationale && (
              <div className="flex flex-wrap items-center gap-2 rounded-md border border-border bg-background/50 px-3 py-2 text-xs">
                <FrictionBadge rating={leadEnrichment.frictionRating ?? frictionRating} />
                <span className="text-muted-foreground">{leadEnrichment.frictionRationale}</span>
              </div>
            )}
          </div>
        ) : (
          <p className="mt-2 text-xs leading-relaxed text-muted-foreground">
            Ingen Opper.ai-sammanfattning har ännu genererats för dokumenten i detta ärende (sätt{" "}
            <code className="rounded bg-muted px-1 py-0.5 font-mono-nums text-[11px] text-foreground">
              OPPER_API_KEY
            </code>{" "}
            och kör{" "}
            <code className="rounded bg-muted px-1 py-0.5 font-mono-nums text-[11px] text-foreground">
              just sync
            </code>{" "}
            för automatisk berikning). Officiella utdrag och direkta källänkar visas i tidslinjen nedan.
          </p>
        )}
      </section>

      {/* Vertical Legislative Timeline */}
      <section className="space-y-3">
        <h2 className="text-sm font-semibold text-foreground">
          Tidslinje för lagstiftningskedjan ({timeline.length} dokument)
        </h2>

        <ol className="relative space-y-4 border-l border-border/90 pl-6">
          {timeline.map((doc) => (
            <li key={doc.documentId} className="relative">
              {/* Timeline dot */}
              <span
                className={cn(
                  "absolute -left-[29px] top-4 h-2.5 w-2.5 rounded-full ring-4 ring-background",
                  STAGE_META[doc.stage].barColor,
                )}
              />

              <article className="rounded-lg border border-border bg-card/80 p-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span
                      className={cn(
                        "rounded border px-1.5 py-0.5 text-[10px] font-medium",
                        docTypeBadgeClass(doc.docType),
                      )}
                    >
                      {doc.canonicalCode ?? docTypeLabel(doc.docType)}
                    </span>
                    <span className="font-mono-nums text-[11px] text-muted-foreground">
                      {doc.publishedDate}
                    </span>
                    {doc.decidedDate && (
                      <span className="rounded border border-emerald-500/30 bg-emerald-500/10 px-1.5 py-0.5 font-mono-nums text-[10px] text-emerald-300">
                        Beslut {doc.decidedDate}
                      </span>
                    )}
                    {doc.committeeCode && (
                      <span className="rounded bg-muted px-1.5 py-0.5 font-mono-nums text-[10px] text-muted-foreground">
                        Utskott: {doc.committeeCode}
                      </span>
                    )}
                    <span className="rounded border border-border/70 bg-background/50 px-1.5 py-0.5 text-[10px] text-muted-foreground">
                      {linkSourceLabel(doc.linkSource)}
                      {doc.matchedCitation ? ` (${doc.matchedCitation})` : ""}
                    </span>
                  </div>

                  <div className="flex items-center gap-2">
                    {(doc.enrichment?.frictionRating ?? doc.outcome) && (
                      <FrictionBadge rating={doc.enrichment?.frictionRating ?? doc.outcome} />
                    )}
                    <a
                      href={doc.sourceUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-flex items-center gap-1 rounded-md border border-border bg-background/70 px-2.5 py-1 text-[11px] font-medium text-sky-300 transition-colors hover:border-sky-500/40 hover:bg-sky-500/10"
                    >
                      Öppna originaldokument ({sourceSystemLabel(doc.sourceSystem)})
                      <ExternalLink className="h-3 w-3" />
                    </a>
                  </div>
                </div>

                <h3 className="mt-2.5 text-sm font-medium text-foreground">{doc.title}</h3>

                {doc.enrichment ? (
                  <div className="mt-2.5 space-y-1.5 rounded-md border border-sky-500/20 bg-sky-500/[0.04] p-3 text-xs">
                    <p className="font-medium text-foreground">{doc.enrichment.headline}</p>
                    <p className="leading-relaxed text-foreground/85">{doc.enrichment.summary}</p>
                    {doc.enrichment.impacts.length > 0 && (
                      <ul className="list-disc space-y-0.5 pl-4 text-muted-foreground">
                        {doc.enrichment.impacts.map((imp, i) => (
                          <li key={i}>{imp}</li>
                        ))}
                      </ul>
                    )}
                  </div>
                ) : (
                  doc.summaryExcerpt && (
                    <p className="mt-2 line-clamp-4 text-xs leading-relaxed text-muted-foreground">
                      {doc.summaryExcerpt}
                    </p>
                  )
                )}
              </article>
            </li>
          ))}
        </ol>
      </section>
    </div>
  );
}
