// "/lagforslag": every tracked proposal, searchable and filterable by step and department.
import { useEffect, useState } from "react";
import { Search, X } from "lucide-react";
import { api, navigate, type PageProps } from "northstack";
import { cn } from "@/lib/utils";
import { CaseRow } from "../components/cases";
import { STAGE_META, STAGE_ORDER, committeeName, isDecided, normalizeSearch, shortDepartmentName, type StageKey } from "../components/labels";
import { TOPIC_META, TOPIC_ORDER, isTopic } from "../components/topics";
import { EmptyState, PageIntro } from "../components/ui";

type Show = "alla" | "pagang" | "beslutade" | "snart";
const SHOWS: Show[] = ["alla", "pagang", "beslutade", "snart"];
const PAGE_SIZE = 30;

function setParams(current: Record<string, string | undefined>, updates: Record<string, string | null>) {
  const next = new URLSearchParams();
  for (const [k, v] of Object.entries(current)) if (v) next.set(k, v);
  for (const [k, v] of Object.entries(updates)) {
    if (v) next.set(k, v);
    else next.delete(k);
  }
  const qs = next.toString();
  navigate(qs ? `/lagforslag?${qs}` : "/lagforslag", { replace: true });
}

function Chip({ active, onClick, children }: { active: boolean; onClick: () => void; children: React.ReactNode }) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-pressed={active}
      className={cn(
        "shrink-0 rounded-full px-4 py-2 text-sm transition-colors",
        active ? "bg-foreground text-white" : "bg-surface text-foreground hover:bg-black/[0.07]",
      )}
    >
      {children}
    </button>
  );
}

export default function CasesPage({ searchParams }: PageProps) {
  const { cases, departments } = api.gov.cases.useQuery(null);
  const q = searchParams.q ?? "";
  const show: Show = SHOWS.includes(searchParams.visa as Show) ? (searchParams.visa as Show) : "alla";
  const topic = isTopic(searchParams.amne) ? searchParams.amne : null;
  const today = new Date().toISOString().slice(0, 10);
  const stage = STAGE_ORDER.includes(searchParams.steg as StageKey) ? (searchParams.steg as StageKey) : null;
  const dep = searchParams.dep ?? "";
  const committee = searchParams.utskott ?? "";
  const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);

  useEffect(() => {
    setVisibleCount(PAGE_SIZE);
  }, [q, show, topic, stage, dep, committee]);

  const matchesShow = (c: (typeof cases)[number]) => {
    if (show === "pagang" && isDecided(c.currentStage)) return false;
    if (show === "beslutade" && !isDecided(c.currentStage)) return false;
    if (show === "snart" && !(c.inForceDate && c.inForceDate >= today)) return false;
    return true;
  };

  const needle = normalizeSearch(q.trim());
  const filtered = cases
    .filter((c) => {
      if (stage && c.currentStage !== stage) return false;
      if (!matchesShow(c)) return false;
      if (topic && c.topic !== topic) return false;
      if (dep && c.departmentCode !== dep) return false;
      if (committee && c.committeeCode !== committee) return false;
      if (needle) {
        const hay = normalizeSearch(
          [c.title, c.aiHeadline, c.aiSummary, c.primaryCode, c.departmentName, c.leadMinister?.fullName]
            .filter(Boolean)
            .join(" "),
        );
        if (!hay.includes(needle)) return false;
      }
      return true;
    })
    .sort((a, b) =>
      show === "snart" ? a.inForceDate!.localeCompare(b.inForceDate!) : b.latestDate.localeCompare(a.latestDate),
    );

  const hasFilter = Boolean(q || stage || dep || topic || committee || show !== "alla");
  const topicCounts = new Map<string, number>();
  for (const c of cases) {
    if (c.topic && matchesShow(c)) {
      topicCounts.set(c.topic, (topicCounts.get(c.topic) ?? 0) + 1);
    }
  }
  const visible = filtered.slice(0, visibleCount);
  const remaining = filtered.length - visible.length;

  return (
    <div className="space-y-10">
      <title>Lagförslag · Regeringskollen</title>
      <PageIntro
        eyebrow={topic ? <a href="/lagforslag" className="hover:underline">Lagförslag</a> : undefined}
        title={topic ? TOPIC_META[topic].label : "Lagförslag"}
        lead={
          topic
            ? `Allt regeringen gör inom ${TOPIC_META[topic].hint.toLowerCase()} – från första uppdrag till beslut i riksdagen.`
            : "Alla förslag vi följer – från regeringens första uppdrag till beslut i riksdagen. Välj ett ämne eller sök, till exempel ”polis” eller ”el”."
        }
      />

      <div className="space-y-4">
        <div className="no-scrollbar -mx-5 flex gap-2 overflow-x-auto px-5 sm:mx-0 sm:flex-wrap sm:px-0">
          {TOPIC_ORDER.filter((t) => topicCounts.has(t)).map((t) => {
            const { short, icon: Icon } = TOPIC_META[t];
            return (
              <Chip key={t} active={topic === t} onClick={() => setParams(searchParams, { amne: topic === t ? null : t })}>
                <span className="inline-flex items-center gap-1.5">
                  <Icon className="h-3.5 w-3.5" />
                  {short}
                  <span className="text-xs opacity-60 tabular-nums">{topicCounts.get(t)}</span>
                </span>
              </Chip>
            );
          })}
        </div>

        <label className="relative block max-w-xl">
          <span className="sr-only">Sök lagförslag</span>
          <Search className="pointer-events-none absolute left-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
          <input
            type="search"
            value={q}
            onChange={(e) => setParams(searchParams, { q: e.target.value || null })}
            placeholder="Sök ämne, minister eller beteckning…"
            className="h-12 w-full rounded-full border border-transparent bg-surface pl-11 pr-4 text-base outline-none transition focus:border-primary/40 focus:bg-white focus:ring-4 focus:ring-primary/10"
          />
        </label>

        <div className="no-scrollbar -mx-5 flex gap-2 overflow-x-auto px-5 sm:mx-0 sm:flex-wrap sm:px-0">
          <Chip active={show === "alla" && !stage} onClick={() => setParams(searchParams, { visa: null, steg: null })}>
            Alla
          </Chip>
          <Chip active={show === "pagang"} onClick={() => setParams(searchParams, { visa: "pagang", steg: null })}>
            På gång
          </Chip>
          <Chip active={show === "beslutade"} onClick={() => setParams(searchParams, { visa: "beslutade", steg: null })}>
            Beslutade
          </Chip>
          <Chip active={show === "snart"} onClick={() => setParams(searchParams, { visa: "snart", steg: null })}>
            Börjar gälla snart
          </Chip>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap gap-2">
          <select
            value={stage ?? ""}
            onChange={(e) => setParams(searchParams, { steg: e.target.value || null, visa: null })}
            aria-label="Filtrera på steg"
            className="h-10 rounded-full border-0 bg-surface px-4 text-sm outline-none focus:ring-4 focus:ring-primary/10"
          >
            <option value="">Alla steg</option>
            {STAGE_ORDER.map((s) => (
              <option key={s} value={s}>
                {STAGE_META[s].step}. {STAGE_META[s].title}
              </option>
            ))}
          </select>
          <select
            value={dep}
            onChange={(e) => setParams(searchParams, { dep: e.target.value || null })}
            aria-label="Filtrera på departement"
            className="h-10 rounded-full border-0 bg-surface px-4 text-sm outline-none focus:ring-4 focus:ring-primary/10"
          >
            <option value="">Alla departement</option>
            {departments.map((d) => (
              <option key={d.code} value={d.code}>
                {shortDepartmentName(d.name)}
              </option>
            ))}
          </select>
          </div>
          <p className="text-sm text-muted-foreground">
            {filtered.length} av {cases.length} förslag
            {hasFilter && (
              <button
                type="button"
                onClick={() => navigate("/lagforslag", { replace: true })}
                className="ml-3 inline-flex items-center gap-1 font-medium text-primary hover:underline"
              >
                <X className="h-3.5 w-3.5" />
                Rensa
              </button>
            )}
          </p>
        </div>
      </div>

      {stage && (
        <div className="rounded-2xl bg-surface p-5 text-sm">
          <p className="font-medium text-foreground">
            Steg {STAGE_META[stage].step}: {STAGE_META[stage].title}
          </p>
          <p className="mt-1 text-muted-foreground">{STAGE_META[stage].explain}</p>
        </div>
      )}

      {committee && (
        <div className="flex items-center justify-between gap-4 rounded-2xl bg-surface p-5 text-sm">
          <div>
            <p className="font-medium text-foreground">
              Utskott: {committeeName(committee)} ({committee})
            </p>
            <p className="mt-1 text-muted-foreground">Visar förslag som har beretts i detta riksdagsutskott.</p>
          </div>
          <button
            type="button"
            onClick={() => setParams(searchParams, { utskott: null })}
            className="shrink-0 text-sm font-medium text-primary hover:underline"
          >
            Visa alla utskott
          </button>
        </div>
      )}

      {show === "snart" && (
        <div className="rounded-2xl bg-surface p-5 text-sm">
          <p className="font-medium text-foreground">Nya regler som börjar gälla</p>
          <p className="mt-1 text-muted-foreground">
            Datum enligt förslaget eller beslutet. Förslag som riksdagen ännu inte röstat om kan ändras eller få ett annat datum.
          </p>
        </div>
      )}

      {filtered.length === 0 ? (
        <EmptyState>Inga förslag matchar. Prova ett annat ord eller rensa filtren.</EmptyState>
      ) : (
        <div className="space-y-6">
          <ol className="divide-y divide-border border-y border-border">
            {visible.map((c) => (
              <CaseRow key={c.id} item={c} hideTopic={Boolean(topic)} />
            ))}
          </ol>
          {remaining > 0 && (
            <div className="flex justify-center pt-2">
              <button
                type="button"
                onClick={() => setVisibleCount((n) => n + PAGE_SIZE)}
                className="rounded-full bg-surface px-6 py-3 text-sm font-medium text-foreground transition hover:bg-black/[0.07]"
              >
                Visa fler ({remaining} kvar)
              </button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
