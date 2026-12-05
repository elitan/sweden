import type { PipelineCounts } from "northstack";
import { STAGE_META, STAGE_ORDER } from "./labels";

interface PipelineBarProps {
  pipeline: PipelineCounts;
}

export function PipelineBar({ pipeline }: PipelineBarProps) {
  const total = Number(pipeline.total);
  if (total === 0) {
    return (
      <div className="flex items-center gap-2">
        <div className="h-2 w-24 rounded-full bg-zinc-800/80" />
        <span className="font-mono-nums text-xs text-muted-foreground">0</span>
      </div>
    );
  }

  const tooltip = STAGE_ORDER.map((k) => `${STAGE_META[k].short}: ${Number(pipeline[k])}`).join(" · ");

  return (
    <div className="flex items-center gap-2" title={tooltip}>
      <div className="flex h-2 w-24 overflow-hidden rounded-full bg-zinc-800/80">
        {STAGE_ORDER.map((stage) => {
          const val = Number(pipeline[stage]);
          if (val === 0) return null;
          const pct = (val / total) * 100;
          return (
            <div
              key={stage}
              style={{ width: `${pct}%` }}
              className={`${STAGE_META[stage].barColor} h-full border-r border-background/60 last:border-r-0`}
            />
          );
        })}
      </div>
      <span className="font-mono-nums text-xs font-medium text-foreground">{total}</span>
    </div>
  );
}
