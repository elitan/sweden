import type { FrictionCounts, FrictionLevel } from "northstack";
import { cn } from "@/lib/utils";
import { frictionBadgeClass, frictionLabel } from "./labels";

export function FrictionBadge({
  rating,
  className,
}: {
  rating: FrictionLevel | null | undefined;
  className?: string;
}) {
  if (!rating) {
    return (
      <span
        className={cn(
          "inline-flex items-center rounded border border-border bg-muted/40 px-1.5 py-0.5 text-[11px] font-medium text-muted-foreground",
          className,
        )}
      >
        Ej klassad
      </span>
    );
  }
  return (
    <span
      className={cn(
        "inline-flex items-center rounded border px-1.5 py-0.5 text-[11px] font-medium",
        frictionBadgeClass(rating),
        className,
      )}
    >
      {frictionLabel(rating)}
    </span>
  );
}

export function FrictionDistributionBar({ friction }: { friction: FrictionCounts }) {
  const total = Number(friction.totalRated);
  if (total === 0) {
    return <span className="text-xs text-muted-foreground/70">Ingen data</span>;
  }

  const approved = Number(friction.approved);
  const remarks = Number(friction.remarks);
  const rejected = Number(friction.rejected);
  const neutral = Number(friction.neutral);

  const title = `Tillstyrkt: ${approved} · Anmärkning: ${remarks} · Avslag: ${rejected} · Neutral: ${neutral}`;

  return (
    <div className="flex items-center gap-2" title={title}>
      <div className="flex h-2 w-16 overflow-hidden rounded-full bg-zinc-800">
        {approved > 0 && (
          <div style={{ width: `${(approved / total) * 100}%` }} className="bg-emerald-400" />
        )}
        {remarks > 0 && (
          <div style={{ width: `${(remarks / total) * 100}%` }} className="bg-amber-400" />
        )}
        {rejected > 0 && (
          <div style={{ width: `${(rejected / total) * 100}%` }} className="bg-rose-400" />
        )}
        {neutral > 0 && (
          <div style={{ width: `${(neutral / total) * 100}%` }} className="bg-zinc-500" />
        )}
      </div>
      <span className="font-mono-nums text-[11px] text-muted-foreground">
        {approved}/{total}
      </span>
    </div>
  );
}
