import type { WeeklyActivityPoint } from "northstack";

interface SparklineProps {
  points: WeeklyActivityPoint[];
  height?: number;
  width?: number;
}

export function ActivitySparkline({ points, height = 24, width = 88 }: SparklineProps) {
  const total = points.reduce((sum, p) => sum + Number(p.count), 0);
  const max = Math.max(1, ...points.map((p) => Number(p.count)));
  const barGap = 2;
  const count = Math.max(1, points.length);
  const barWidth = Math.max(2, (width - barGap * (count - 1)) / count);

  return (
    <div className="inline-flex items-center gap-2">
      <svg
        width={width}
        height={height}
        viewBox={`0 0 ${width} ${height}`}
        className="overflow-visible"
        role="img"
        aria-label={`12-veckorsaktivitet: ${total} dokument`}
      >
        {points.map((p, idx) => {
          const val = Number(p.count);
          const barH = val === 0 ? 2 : Math.max(4, Math.round((val / max) * (height - 2)));
          const x = idx * (barWidth + barGap);
          const y = height - barH;
          return (
            <rect
              key={p.weekStart}
              x={x}
              y={y}
              width={barWidth}
              height={barH}
              rx={1}
              className={
                val === 0
                  ? "fill-zinc-800"
                  : idx === points.length - 1
                    ? "fill-sky-400"
                    : "fill-sky-500/70 hover:fill-sky-300"
              }
            >
              <title>{`${p.label} (${p.weekStart}): ${val} dokument`}</title>
            </rect>
          );
        })}
      </svg>
      <span className="font-mono-nums text-[11px] text-muted-foreground">{total}</span>
    </div>
  );
}
