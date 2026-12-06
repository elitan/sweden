// Cards and rows for legislative proposals ("lagförslag"), shared by several pages.
import type { FeaturedCaseItem } from "northstack";
import { CalendarClock, Coins } from "lucide-react";
import { cn } from "@/lib/utils";
import { AFFECTED_GROUP_META, formatBudgetSek, formatDateSv, relativeDateSv, shortDepartmentName } from "./labels";
import { TopicTag } from "./topics";
import { Portrait, StageDots, StageText } from "./ui";

/** "Börjar gälla 1 juli 2027" – only for dates from today on. */
export function InForceNote({ date, className }: { date: string | null | undefined; className?: string }) {
  if (!date || date < new Date().toISOString().slice(0, 10)) return null;
  return (
    <span className={`inline-flex items-center gap-1 text-xs font-medium text-emerald-700 ${className ?? ""}`}>
      <CalendarClock className="h-3.5 w-3.5" />
      Börjar gälla {formatDateSv(date)}
    </span>
  );
}

/** Annual state-budget effect pill (<0 cost for state, >0 saving/revenue, 0 within existing budget). */
export function BudgetBadge({ sek, className }: { sek: number | null | undefined; className?: string }) {
  if (sek === null || sek === undefined) return null;
  const tone =
    sek < 0
      ? "bg-rose-50 text-rose-800"
      : sek > 0
        ? "bg-emerald-50 text-emerald-800"
        : "bg-black/[0.04] text-muted-foreground";
  return (
    <span
      className={cn("inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-xs font-medium tabular-nums", tone, className)}
      title={
        sek < 0
          ? "Beräknad årlig kostnad eller minskad intäkt för staten"
          : sek > 0
            ? "Beräknad årlig besparing eller ökad intäkt för staten"
            : "Bedöms rymmas inom befintliga anslag"
      }
    >
      <Coins className="h-3 w-3" />
      {formatBudgetSek(sek)}
    </span>
  );
}

export function CaseCard({ item: c }: { item: FeaturedCaseItem }) {
  return (
    <a
      href={`/arende/${c.slug}`}
      className="group flex flex-col rounded-3xl bg-surface p-6 transition-all duration-300 hover:-translate-y-0.5 hover:bg-white hover:shadow-[0_12px_40px_rgba(0,0,0,0.08)]"
    >
      <div className="flex items-center gap-2.5">
        {c.leadMinister && <Portrait name={c.leadMinister.fullName} url={c.leadMinister.portraitUrl} size="sm" />}
        <span className="min-w-0 truncate text-xs text-muted-foreground">
          {c.departmentName ? shortDepartmentName(c.departmentName) : "Regeringen"}
          {c.leadMinister && ` · ${c.leadMinister.fullName}`}
        </span>
      </div>
      {(c.topic || c.inForceDate || c.budgetImpactSek !== null) && (
        <div className="mt-4 flex flex-wrap items-center gap-2">
          <TopicTag topic={c.topic} link={false} />
          <BudgetBadge sek={c.budgetImpactSek} />
          <InForceNote date={c.inForceDate} />
        </div>
      )}
      <h3 className="mt-3 line-clamp-3 font-semibold leading-snug text-foreground group-hover:text-primary">
        {c.aiHeadline || c.title}
      </h3>
      {c.aiSummary && <p className="mt-2 line-clamp-3 text-sm leading-relaxed text-muted-foreground">{c.aiSummary}</p>}
      <div className="mt-auto flex items-center justify-between gap-3 pt-5">
        <StageText stage={c.currentStage} />
        <StageDots stage={c.currentStage} />
      </div>
    </a>
  );
}

export function CaseRow({ item: c, hideTopic = false }: { item: FeaturedCaseItem; hideTopic?: boolean }) {
  return (
    <li>
      <a href={`/arende/${c.slug}`} className="group flex gap-4 py-5">
        {c.leadMinister ? (
          <Portrait name={c.leadMinister.fullName} url={c.leadMinister.portraitUrl} size="md" />
        ) : (
          <span className="h-10 w-10 shrink-0 rounded-full bg-accent" />
        )}
        <div className="min-w-0 flex-1">
          <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted-foreground">
            {!hideTopic && <TopicTag topic={c.topic} link={false} />}
            <BudgetBadge sek={c.budgetImpactSek} />
            <span>
              {c.departmentName ? shortDepartmentName(c.departmentName) : "Regeringen"}
              {c.primaryCode && ` · ${c.primaryCode}`} · Senast {relativeDateSv(c.latestDate).toLowerCase()}
            </span>
            <InForceNote date={c.inForceDate} />
          </p>
          <p className="mt-1 font-medium leading-snug text-foreground group-hover:text-primary">{c.aiHeadline || c.title}</p>
          {c.aiSummary && <p className="mt-1 line-clamp-2 text-sm leading-relaxed text-muted-foreground">{c.aiSummary}</p>}
          {c.affectedGroups.length > 0 && (
            <p className="mt-2 flex flex-wrap items-center gap-1.5">
              {c.affectedGroups.slice(0, 3).map((g) => (
                <span key={g} className="rounded-full bg-surface px-2 py-0.5 text-[11px] text-muted-foreground">
                  {AFFECTED_GROUP_META[g].short}
                </span>
              ))}
            </p>
          )}
          <div className="mt-3 flex flex-wrap items-center gap-3 sm:hidden">
            <StageDots stage={c.currentStage} />
            <StageText stage={c.currentStage} />
          </div>
        </div>
        <div className="hidden w-44 shrink-0 flex-col items-end gap-2 pt-5 sm:flex">
          <StageDots stage={c.currentStage} />
          <StageText stage={c.currentStage} />
        </div>
      </a>
    </li>
  );
}
