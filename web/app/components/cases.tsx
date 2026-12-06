// Cards and rows for legislative proposals ("lagförslag"), shared by several pages.
import type { FeaturedCaseItem } from "northstack";
import { CalendarClock } from "lucide-react";
import { formatDateSv, relativeDateSv, shortDepartmentName } from "./labels";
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
      {(c.topic || c.inForceDate) && (
        <div className="mt-4 flex flex-wrap items-center gap-2">
          <TopicTag topic={c.topic} link={false} />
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
            <span>
              {c.departmentName ? shortDepartmentName(c.departmentName) : "Regeringen"}
              {c.primaryCode && ` · ${c.primaryCode}`} · Senast {relativeDateSv(c.latestDate).toLowerCase()}
            </span>
            <InForceNote date={c.inForceDate} />
          </p>
          <p className="mt-1 font-medium leading-snug text-foreground group-hover:text-primary">{c.aiHeadline || c.title}</p>
          {c.aiSummary && <p className="mt-1 line-clamp-2 text-sm leading-relaxed text-muted-foreground">{c.aiSummary}</p>}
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
