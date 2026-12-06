// Cards and rows for legislative proposals ("lagförslag"), shared by several pages.
import type { FeaturedCaseItem } from "northstack";
import { relativeDateSv, shortDepartmentName } from "./labels";
import { Portrait, StageDots, StageText } from "./ui";

export function CaseCard({ item: c }: { item: FeaturedCaseItem }) {
  return (
    <a
      href={`/arende/${c.slug}`}
      className="group flex flex-col rounded-2xl border border-border p-5 transition-all hover:border-primary/30 hover:shadow-[0_8px_30px_rgba(0,40,100,0.06)]"
    >
      <div className="flex items-center gap-2.5">
        {c.leadMinister && <Portrait name={c.leadMinister.fullName} url={c.leadMinister.portraitUrl} size="sm" />}
        <span className="min-w-0 truncate text-xs text-muted-foreground">
          {c.departmentName ? shortDepartmentName(c.departmentName) : "Regeringen"}
          {c.leadMinister && ` · ${c.leadMinister.fullName}`}
        </span>
      </div>
      <h3 className="mt-4 line-clamp-3 font-semibold leading-snug text-foreground group-hover:text-primary">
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

export function CaseRow({ item: c }: { item: FeaturedCaseItem }) {
  return (
    <li>
      <a href={`/arende/${c.slug}`} className="group flex gap-4 py-5">
        {c.leadMinister ? (
          <Portrait name={c.leadMinister.fullName} url={c.leadMinister.portraitUrl} size="md" />
        ) : (
          <span className="h-10 w-10 shrink-0 rounded-full bg-accent" />
        )}
        <div className="min-w-0 flex-1">
          <p className="text-xs text-muted-foreground">
            {c.departmentName ? shortDepartmentName(c.departmentName) : "Regeringen"}
            {c.primaryCode && ` · ${c.primaryCode}`} · Senast {relativeDateSv(c.latestDate).toLowerCase()}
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
