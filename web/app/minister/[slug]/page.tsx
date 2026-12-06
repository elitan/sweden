// "/minister/:slug": one cabinet member – who they are, what their department is working on.
import { ArrowLeft, ArrowUpRight } from "lucide-react";
import { api, type ChangelogEntry, type PageProps, type ParliamentQuestionItem, type PipelineChainItem, type WeeklyActivityPoint } from "northstack";
import {
  PARTY_NAMES,
  departmentPlainScope,
  docTypeLabel,
  eventVerb,
  formatDateSv,
  formatNumberSv,
  isDecided,
  latestDateLabelSv,
  partyColor,
  relativeDateSv,
  sinceSv,
} from "../../components/labels";
import { EmptyState, MinisterRow, Portrait, SectionHeader, StageDots, StageText, Stat } from "../../components/ui";

export default function MinisterPage({ params }: PageProps<{ slug: string }>) {
  const data = api.gov.ministerDetail.useQuery({ slug: params.slug });
  const overview = api.gov.overview.useQuery(null);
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
    questions,
  } = data;

  const p = departmentKpis.pipeline;
  const ongoing = p.total - p.bet - p.sfs;
  const avgAll = overview.summary.overallAnswerSla.avgResponseDays;
  const colleagues = departmentMinisters.filter((m) => m.id !== person.id);
  const ongoingChains = activeChains.filter((c) => !isDecided(c.currentStage));
  const decidedChains = activeChains.filter((c) => isDecided(c.currentStage));
  const pastRoles = tenureHistory.filter((t) => !t.isCurrent);

  return (
    <div className="space-y-16">
      <title>{`${person.fullName} · Regeringskollen`}</title>

      <a href="/regeringen" className="inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground">
        <ArrowLeft className="h-4 w-4" />
        Regeringen
      </a>

      <header className="flex flex-col gap-6 sm:flex-row sm:items-center sm:gap-8">
        <Portrait name={person.fullName} url={person.portraitUrl} size="xl" className="ring-4 ring-white shadow-[0_8px_30px_rgba(0,40,100,0.12)]" />
        <div>
          <p className="text-sm font-medium text-primary">{currentTenure?.roleTitle ?? "Tidigare statsråd"}</p>
          <h1 className="mt-1 text-4xl font-semibold tracking-tight sm:text-5xl">{person.fullName}</h1>
          <p className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-base text-muted-foreground">
            {person.party && (
              <span className="inline-flex items-center gap-2">
                <span className="h-2.5 w-2.5 rounded-full" style={{ backgroundColor: partyColor(person.party) }} />
                {PARTY_NAMES[person.party] ?? person.party}
              </span>
            )}
            {currentTenure && currentTenure.validFrom < "2026-12-01" && <span>· {sinceSv(currentTenure.validFrom)}</span>}
            {department && (
              <span>
                ·{" "}
                <a href={`/departement/${department.slug}`} className="hover:text-primary hover:underline">
                  {department.name}
                </a>
              </span>
            )}
          </p>
          {department && <p className="mt-2 text-sm text-muted-foreground">Ansvarar för: {departmentPlainScope(department.code)}</p>}
        </div>
      </header>

      <section className="grid grid-cols-2 gap-x-6 gap-y-8 border-y border-border py-8 lg:grid-cols-4">
        <Stat value={formatNumberSv(ongoing)} label="Förslag på gång" sub="Från departementet" />
        <Stat value={formatNumberSv(p.bet + p.sfs)} label="Beslutade" sub="Röstade i riksdagen eller lag" />
        <Stat
          value={personalAnswerSla.avgResponseDays !== null ? `${formatNumberSv(personalAnswerSla.avgResponseDays)} dagar` : "—"}
          label="Svarstid på riksdagens frågor"
          sub={
            personalAnswerSla.avgResponseDays !== null && avgAll !== null
              ? `Snitt för alla statsråd: ${formatNumberSv(avgAll)} dagar`
              : `${personalAnswerSla.totalQuestions} frågor hittills`
          }
        />
        <Stat
          value={personalAnswerSla.within14DaysPct !== null ? `${formatNumberSv(personalAnswerSla.within14DaysPct)} %` : "—"}
          label="Besvarade inom 14 dagar"
          sub={`${personalAnswerSla.unansweredCount} väntar på svar`}
        />
      </section>

      <div className="grid gap-14 lg:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
        <div className="space-y-14">
          <section>
            <SectionHeader
              title="Förslag på gång"
              description={department ? `Lagförslag som ${department.name.toLowerCase()} arbetar med.` : undefined}
              href={department ? `/lagforslag?dep=${encodeURIComponent(department.code)}` : undefined}
            />
            {ongoingChains.length === 0 ? (
              <EmptyState>Inga pågående förslag just nu.</EmptyState>
            ) : (
              <ol className="divide-y divide-border border-y border-border">
                {ongoingChains.slice(0, 10).map((c) => (
                  <ChainRow key={c.id} item={c} />
                ))}
              </ol>
            )}
          </section>

          {decidedChains.length > 0 && (
            <section>
              <SectionHeader title="Nyligen beslutade" />
              <ol className="divide-y divide-border border-y border-border">
                {decidedChains.slice(0, 5).map((c) => (
                  <ChainRow key={c.id} item={c} />
                ))}
              </ol>
            </section>
          )}

          {questions.length > 0 && (
            <section>
              <SectionHeader
                title="Frågor från riksdagen"
                description="Skriftliga frågor och interpellationer ställda direkt till ministern. Obesvarade visas överst."
              />
              <ol className="divide-y divide-border border-y border-border">
                {questions.slice(0, 12).map((q) => (
                  <QuestionRow key={q.documentId} q={q} />
                ))}
              </ol>
            </section>
          )}

          <section>
            <SectionHeader title="Senaste från departementet" description="Alla nya dokument, med länk till originalet." />
            {changelog.length === 0 ? (
              <EmptyState>Inga dokument ännu.</EmptyState>
            ) : (
              <ol className="divide-y divide-border border-y border-border">
                {changelog.slice(0, 12).map((e) => (
                  <ChangelogRow key={e.documentId} entry={e} />
                ))}
              </ol>
            )}
          </section>
        </div>

        <aside className="space-y-10">
          <ActivityChart points={departmentKpis.sparkline} />

          {colleagues.length > 0 && (
            <div>
              <h2 className="text-sm font-semibold text-foreground">Fler statsråd på departementet</h2>
              <div className="mt-4 space-y-4">
                {colleagues.map((m) => (
                  <MinisterRow key={m.id} minister={m} />
                ))}
              </div>
            </div>
          )}

          {politicalStaff.length > 0 && (
            <div>
              <h2 className="text-sm font-semibold text-foreground">Statssekreterare</h2>
              <p className="mt-1 text-xs text-muted-foreground">Ministerns närmaste politiska medarbetare.</p>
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

          {department && (
            <a href={`/departement/${department.slug}`} className="block rounded-2xl bg-surface p-5 transition-opacity hover:opacity-80">
              <p className="text-2xl font-semibold tabular-nums">{agencyCount}</p>
              <p className="text-sm text-foreground">myndigheter hör till {department.name.toLowerCase()}</p>
              <p className="mt-1 text-xs text-muted-foreground">Se hela departementet och alla myndigheter →</p>
            </a>
          )}

          {pastRoles.length > 0 && (
            <div>
              <h2 className="text-sm font-semibold text-foreground">Tidigare uppdrag</h2>
              <ul className="mt-3 space-y-2 text-sm">
                {pastRoles.map((t) => (
                  <li key={t.id}>
                    <p className="text-foreground">{t.roleTitle}</p>
                    <p className="text-xs text-muted-foreground">
                      {formatDateSv(t.validFrom)} – {t.validTo ? formatDateSv(t.validTo) : "idag"}
                    </p>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {person.sourceUrl && (
            <a href={person.sourceUrl} target="_blank" rel="noreferrer" className="inline-flex items-center gap-1 text-sm text-primary hover:underline">
              Källa: profil hos riksdagen/regeringen
              <ArrowUpRight className="h-3.5 w-3.5" />
            </a>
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
            {c.primaryCode && `${c.primaryCode} · `}{latestDateLabelSv(c.latestDate)}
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

function ChangelogRow({ entry: e }: { entry: ChangelogEntry }) {
  const internal = e.chainSlug ? `/arende/${e.chainSlug}` : null;
  return (
    <li>
      <a
        href={internal ?? e.sourceUrl}
        target={internal ? undefined : "_blank"}
        rel={internal ? undefined : "noreferrer"}
        className="group block py-4"
      >
        <span className="text-xs text-muted-foreground">
          <span className="font-medium text-primary">{eventVerb(e.docType)}</span> · {relativeDateSv(e.publishedDate)}
          {e.canonicalCode && ` · ${e.canonicalCode}`}
        </span>
        <span className="mt-0.5 block text-sm leading-snug text-foreground group-hover:text-primary">
          {e.enrichment?.headline || e.title}
          {!internal && <ArrowUpRight className="ml-1 inline h-3.5 w-3.5 text-muted-foreground" />}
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
            Besvarad{q.waitDays !== null ? ` efter ${q.waitDays} d` : ""}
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
    </li>
  );
}

function ActivityChart({ points }: { points: WeeklyActivityPoint[] }) {
  const max = Math.max(1, ...points.map((p) => Number(p.count)));
  const total = points.reduce((s, p) => s + Number(p.count), 0);
  return (
    <div>
      <h2 className="text-sm font-semibold text-foreground">Aktivitet senaste 12 veckorna</h2>
      <p className="mt-1 text-xs text-muted-foreground">{total} nya dokument från departementet</p>
      <div className="mt-4 flex h-20 items-end gap-1.5" role="img" aria-label={`${total} dokument senaste 12 veckorna`}>
        {points.map((p, i) => {
          const v = Number(p.count);
          return (
            <span
              key={p.weekStart}
              title={`${p.label}: ${v} dokument`}
              className={i === points.length - 1 ? "flex-1 rounded-t-sm bg-primary" : "flex-1 rounded-t-sm bg-primary/30"}
              style={{ height: `${v === 0 ? 3 : Math.max(8, (v / max) * 100)}%` }}
            />
          );
        })}
      </div>
    </div>
  );
}
