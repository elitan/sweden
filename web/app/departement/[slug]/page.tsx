// "/departement/:slug": one ministry – its ministers, state secretaries, agencies, proposals and questions.
import { ArrowLeft, ArrowUpRight, Building2 } from "lucide-react";
import { api, type PageProps, type ParliamentQuestionItem, type PipelineChainItem } from "northstack";
import {
  departmentPlainScope,
  docTypeLabel,
  formatDateSv,
  formatNumberSv,
  isDecided,
  latestDateLabelSv,
} from "../../components/labels";
import { EmptyState, MinisterRow, SectionHeader, StageDots, StageText, Stat } from "../../components/ui";

export default function DepartmentPage({ params }: PageProps<{ slug: string }>) {
  const data = api.gov.departmentDetail.useQuery({ slug: params.slug });
  const { department, ministers, politicalStaff, agencies, kpis, activeChains, recentQuestions } = data;

  const p = kpis.pipeline;
  const ongoing = p.total - p.bet - p.sfs;
  const ongoingChains = activeChains.filter((c) => !isDecided(c.currentStage));
  const decidedChains = activeChains.filter((c) => isDecided(c.currentStage));

  return (
    <div className="space-y-16">
      <title>{`${department.name} · Regeringskollen`}</title>

      <a href="/regeringen" className="inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground">
        <ArrowLeft className="h-4 w-4" />
        Regeringen
      </a>

      <header className="max-w-3xl">
        <p className="text-sm font-medium text-primary">Departement</p>
        <h1 className="mt-1 text-4xl font-semibold tracking-tight sm:text-5xl">{department.name}</h1>
        <p className="mt-3 text-lg text-muted-foreground">{departmentPlainScope(department.code)}</p>
        {department.sourceUrl && (
          <a
            href={department.sourceUrl}
            target="_blank"
            rel="noreferrer"
            className="mt-4 inline-flex items-center gap-1 text-sm text-primary hover:underline"
          >
            Departementet på regeringen.se
            <ArrowUpRight className="h-3.5 w-3.5" />
          </a>
        )}
      </header>

      <section className="grid grid-cols-2 gap-x-6 gap-y-8 border-y border-border py-8 lg:grid-cols-4">
        <Stat value={formatNumberSv(ongoing)} label="Förslag på gång" sub="Från departementet" />
        <Stat value={formatNumberSv(p.bet + p.sfs)} label="Beslutade" sub="Röstade i riksdagen eller lag" />
        <Stat
          value={kpis.answerSla.avgResponseDays !== null ? `${formatNumberSv(kpis.answerSla.avgResponseDays)} dagar` : "—"}
          label="Svarstid på riksdagens frågor"
          sub={`${kpis.answerSla.unansweredCount} väntar på svar`}
        />
        <Stat value={formatNumberSv(agencies.length)} label="Myndigheter" sub="Under departementets område" />
      </section>

      <div className="grid gap-14 lg:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <div className="space-y-14">
          <section>
            <SectionHeader
              title="Förslag på gång"
              description={`Lagförslag som ${department.name.toLowerCase()} arbetar med just nu.`}
              href={`/lagforslag?dep=${encodeURIComponent(department.code)}&visa=pagang`}
            />
            {ongoingChains.length === 0 ? (
              <EmptyState>Inga pågående förslag just nu.</EmptyState>
            ) : (
              <ol className="divide-y divide-border border-y border-border">
                {ongoingChains.slice(0, 12).map((c) => (
                  <ChainRow key={c.id} item={c} />
                ))}
              </ol>
            )}
          </section>

          {decidedChains.length > 0 && (
            <section>
              <SectionHeader
                title="Nyligen beslutade"
                href={`/lagforslag?dep=${encodeURIComponent(department.code)}&visa=beslutade`}
              />
              <ol className="divide-y divide-border border-y border-border">
                {decidedChains.slice(0, 6).map((c) => (
                  <ChainRow key={c.id} item={c} />
                ))}
              </ol>
            </section>
          )}

          {recentQuestions.length > 0 && (
            <section>
              <SectionHeader
                title="Frågor från riksdagen"
                description="Skriftliga frågor och interpellationer ställda till departementets statsråd."
              />
              <ol className="divide-y divide-border border-y border-border">
                {recentQuestions.slice(0, 10).map((q) => (
                  <QuestionRow key={q.documentId} q={q} />
                ))}
              </ol>
            </section>
          )}
        </div>

        <aside className="space-y-10">
          {ministers.length > 0 && (
            <div>
              <h2 className="text-sm font-semibold text-foreground">Statsråd</h2>
              <div className="mt-4 space-y-4">
                {ministers.map((m) => (
                  <MinisterRow key={m.id} minister={m} />
                ))}
              </div>
            </div>
          )}

          {politicalStaff.length > 0 && (
            <div>
              <h2 className="text-sm font-semibold text-foreground">Statssekreterare</h2>
              <ul className="mt-4 space-y-3">
                {politicalStaff.map((s) => (
                  <li key={s.id} className="text-sm">
                    <p className="font-medium text-foreground">{s.fullName}</p>
                    <p className="text-xs text-muted-foreground">
                      {s.reportsToName ? `Arbetar åt ${s.reportsToName}` : s.roleTitle}
                    </p>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {agencies.length > 0 && (
            <div className="rounded-3xl bg-surface p-6">
              <h2 className="flex items-center gap-2 text-sm font-semibold text-foreground">
                <Building2 className="h-4 w-4 text-primary" />
                Myndigheter ({agencies.length})
              </h2>
              <p className="mt-1 text-xs text-muted-foreground">
                Klicka på en myndighet för att se lagförslag som berör den.
              </p>
              <ul className="mt-4 space-y-2 text-sm">
                {agencies.map((a) => (
                  <li key={a.id} className="flex items-baseline justify-between gap-2">
                    <a
                      href={`/lagforslag?q=${encodeURIComponent(a.name)}`}
                      className="text-foreground hover:text-primary hover:underline"
                    >
                      {a.name}
                    </a>
                    {a.sourceUrl && (
                      <a
                        href={a.sourceUrl}
                        target="_blank"
                        rel="noreferrer"
                        className="shrink-0 text-xs text-muted-foreground hover:text-primary"
                        title={`Öppna ${a.name}`}
                      >
                        <ArrowUpRight className="h-3.5 w-3.5" />
                      </a>
                    )}
                  </li>
                ))}
              </ul>
            </div>
          )}
        </aside>
      </div>
    </div>
  );
}

function ChainRow({ item: c }: { item: PipelineChainItem }) {
  return (
    <li>
      <a href={`/arende/${c.slug}`} className="group flex flex-col gap-2 py-4 sm:flex-row sm:items-center sm:justify-between sm:gap-6">
        <span className="min-w-0">
          <span className="block font-medium leading-snug text-foreground group-hover:text-primary">{c.aiHeadline || c.title}</span>
          <span className="text-xs text-muted-foreground">
            {c.primaryCode && `${c.primaryCode} · `}
            {latestDateLabelSv(c.latestDate)}
          </span>
        </span>
        <span className="flex shrink-0 items-center gap-3 sm:flex-col sm:items-end sm:gap-1.5">
          <StageDots stage={c.currentStage} />
          <StageText stage={c.currentStage} />
        </span>
      </a>
    </li>
  );
}

function QuestionRow({ q }: { q: ParliamentQuestionItem }) {
  const answered = Boolean(q.answeredDate);
  return (
    <li className="py-4">
      <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
        <span className="font-medium text-primary">{docTypeLabel(q.docType)}</span>
        {q.canonicalCode && <span>· {q.canonicalCode}</span>}
        <span>· {formatDateSv(q.submittedDate ?? q.publishedDate)}</span>
        {answered ? (
          <span className="rounded-full bg-emerald-50 px-2 py-0.5 font-medium text-emerald-700">
            Besvarad{q.waitDays !== null ? ` (${q.waitDays} d)` : ""}
          </span>
        ) : (
          <span className="rounded-full bg-amber-50 px-2 py-0.5 font-medium text-amber-800">
            Väntar på svar{q.waitDays !== null ? ` · ${q.waitDays} d` : ""}
          </span>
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
  );
}
