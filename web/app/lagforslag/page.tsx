// "/lagforslag": every tracked proposal, searchable and filterable by step and department.
import { Search, X } from "lucide-react";
import { api, navigate, type PageProps } from "northstack";
import { cn } from "@/lib/utils";
import { CaseRow } from "../components/cases";
import { STAGE_META, STAGE_ORDER, isDecided, normalizeSearch, shortDepartmentName, type StageKey } from "../components/labels";
import { EmptyState, PageIntro } from "../components/ui";

type Show = "alla" | "pagang" | "beslutade";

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
        "shrink-0 rounded-full border px-3.5 py-1.5 text-sm transition-colors",
        active
          ? "border-primary bg-primary text-primary-foreground"
          : "border-border text-foreground hover:border-foreground/30",
      )}
    >
      {children}
    </button>
  );
}

export default function CasesPage({ searchParams }: PageProps) {
  const { cases, departments } = api.gov.cases.useQuery(null);
  const q = searchParams.q ?? "";
  const show: Show = searchParams.visa === "pagang" || searchParams.visa === "beslutade" ? searchParams.visa : "alla";
  const stage = STAGE_ORDER.includes(searchParams.steg as StageKey) ? (searchParams.steg as StageKey) : null;
  const dep = searchParams.dep ?? "";

  const needle = normalizeSearch(q.trim());
  const filtered = cases
    .filter((c) => {
      if (stage && c.currentStage !== stage) return false;
      if (show === "pagang" && isDecided(c.currentStage)) return false;
      if (show === "beslutade" && !isDecided(c.currentStage)) return false;
      if (dep && c.departmentCode !== dep) return false;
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
    .sort((a, b) => b.latestDate.localeCompare(a.latestDate));

  const hasFilter = Boolean(q || stage || dep || show !== "alla");

  return (
    <div className="space-y-10">
      <title>Lagförslag · Regeringskollen</title>
      <PageIntro
        title="Lagförslag"
        lead="Alla förslag vi följer – från regeringens första uppdrag till beslut i riksdagen. Sök på ett ämne, till exempel ”skola”, ”polis” eller ”el”."
      />

      <div className="space-y-4">
        <label className="relative block max-w-xl">
          <span className="sr-only">Sök lagförslag</span>
          <Search className="pointer-events-none absolute left-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
          <input
            type="search"
            value={q}
            onChange={(e) => setParams(searchParams, { q: e.target.value || null })}
            placeholder="Sök ämne, minister eller beteckning…"
            className="h-12 w-full rounded-full border border-border bg-white pl-11 pr-4 text-base shadow-[0_1px_2px_rgba(0,0,0,0.04)] outline-none transition focus:border-primary/50 focus:ring-4 focus:ring-primary/10"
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
          <span className="mx-1 w-px shrink-0 self-stretch bg-border" />
          {STAGE_ORDER.map((s) => (
            <Chip key={s} active={stage === s} onClick={() => setParams(searchParams, { steg: stage === s ? null : s, visa: null })}>
              {STAGE_META[s].step}. {STAGE_META[s].title}
            </Chip>
          ))}
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3">
          <select
            value={dep}
            onChange={(e) => setParams(searchParams, { dep: e.target.value || null })}
            aria-label="Filtrera på departement"
            className="h-10 rounded-full border border-border bg-white px-4 text-sm outline-none focus:border-primary/50"
          >
            <option value="">Alla departement</option>
            {departments.map((d) => (
              <option key={d.code} value={d.code}>
                {shortDepartmentName(d.name)}
              </option>
            ))}
          </select>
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

      {filtered.length === 0 ? (
        <EmptyState>Inga förslag matchar. Prova ett annat ord eller rensa filtren.</EmptyState>
      ) : (
        <ol className="divide-y divide-border border-y border-border">
          {filtered.map((c) => (
            <CaseRow key={c.id} item={c} />
          ))}
        </ol>
      )}
    </div>
  );
}
