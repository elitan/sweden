// "/status": operational health for the curious and for maintainers – sync runs, sources, summaries.
import { RefreshCw } from "lucide-react";
import { api, type SyncRunStatus } from "northstack";
import { cn } from "@/lib/utils";
import { aiBatchStatusLabel, formatTimestampSv, syncStatusLabel } from "../components/labels";
import { PageIntro, Stat } from "../components/ui";

function statusDot(status: SyncRunStatus | string): string {
  switch (status) {
    case "succeeded":
    case "completed":
    case "ok":
    case "active":
      return "bg-emerald-500";
    case "partial":
    case "running":
    case "in_progress":
    case "submitted":
      return "bg-amber-400";
    case "failed":
      return "bg-red-500";
    default:
      return "bg-zinc-300";
  }
}

function duration(start: string, end: string | null): string {
  if (!end) return "pågår";
  const s = Math.max(0, Math.round((new Date(end).getTime() - new Date(start).getTime()) / 1000));
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${s % 60} s`;
}

export default function StatusPage() {
  const data = api.gov.status.useQuery(null);
  const triggerSync = api.sync.trigger.useMutation();
  const pollBatches = api.sync.pollBatches.useMutation();
  const { latestRun, recentRuns, aiBatches, counts, dataSources, cronSchedule, promptVersion } = data;

  return (
    <div className="space-y-14">
      <title>Driftstatus · Regeringskollen</title>
      <PageIntro
        eyebrow={
          latestRun ? (
            <span className="inline-flex items-center gap-2">
              <span className={cn("h-2 w-2 rounded-full", statusDot(latestRun.status))} />
              Senaste hämtning: {syncStatusLabel(latestRun.status).toLowerCase()} {formatTimestampSv(latestRun.finishedAt ?? latestRun.startedAt)}
            </span>
          ) : (
            "Ingen hämtning ännu"
          )
        }
        title="Driftstatus"
        lead="Data hämtas automatiskt från offentliga källor. Här ser du när det senast hände och hur det gick."
      />

      <section className="grid grid-cols-2 gap-x-6 gap-y-8 border-y border-border py-8 lg:grid-cols-4">
        <Stat value={counts.documents} label="Dokument" sub={`${counts.chains} lagförslag`} />
        <Stat value={counts.activeMinisters} label="Statsråd" sub={`${counts.activeStateSecretaries} statssekreterare`} />
        <Stat value={counts.agencies} label="Myndigheter" sub={`${counts.departments} departement`} />
        <Stat value={counts.enrichments} label="Sammanfattningar" sub={`av ${counts.enrichableDocuments} möjliga · ${promptVersion}`} />
      </section>

      <section>
        <h2 className="text-xl font-semibold tracking-tight">Källor</h2>
        <ul className="mt-5 divide-y divide-border border-y border-border">
          {dataSources.map((s) => (
            <li key={s.id} className="flex flex-col gap-1 py-4 sm:flex-row sm:items-center sm:justify-between sm:gap-6">
              <div className="min-w-0">
                <p className="flex items-center gap-2 font-medium">
                  <span className={cn("h-2 w-2 rounded-full", statusDot(s.status))} />
                  <a href={s.url} target="_blank" rel="noreferrer" className="hover:text-primary">
                    {s.name}
                  </a>
                </p>
                <p className="mt-0.5 text-sm text-muted-foreground">{s.description}</p>
              </div>
              <p className="shrink-0 text-sm text-muted-foreground tabular-nums">{s.recordCount} poster</p>
            </li>
          ))}
        </ul>
      </section>

      <section>
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div>
            <h2 className="text-xl font-semibold tracking-tight">Senaste hämtningar</h2>
            <p className="mt-1 text-sm text-muted-foreground">Schema: {cronSchedule}</p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={triggerSync.isPending}
              onClick={() => triggerSync.mutate({ mode: "sample" })}
              className="inline-flex items-center gap-1.5 rounded-full border border-border px-4 py-2 text-sm font-medium hover:border-foreground/30 disabled:opacity-50"
            >
              <RefreshCw className={cn("h-3.5 w-3.5", triggerSync.isPending && "animate-spin")} />
              Hämta nu
            </button>
            <button
              type="button"
              disabled={pollBatches.isPending}
              onClick={() => pollBatches.mutate(null)}
              className="rounded-full border border-border px-4 py-2 text-sm font-medium hover:border-foreground/30 disabled:opacity-50"
            >
              Kolla sammanfattningar
            </button>
            {(triggerSync.data?.enqueued || pollBatches.data?.enqueued) && <span className="text-sm text-emerald-700">Köat.</span>}
          </div>
        </div>
        <div className="mt-5 overflow-x-auto">
          <table className="w-full min-w-[640px] text-left text-sm">
            <thead className="border-b border-border text-xs text-muted-foreground">
              <tr>
                <th className="py-2 pr-4 font-medium">Start</th>
                <th className="py-2 pr-4 font-medium">Status</th>
                <th className="py-2 pr-4 font-medium">Typ</th>
                <th className="py-2 pr-4 text-right font-medium">Nya dok.</th>
                <th className="py-2 pr-4 text-right font-medium">Uppdaterade</th>
                <th className="py-2 pr-4 text-right font-medium">Sammanf.</th>
                <th className="py-2 text-right font-medium">Tid</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border tabular-nums">
              {recentRuns.map((r) => (
                <tr key={r.id}>
                  <td className="py-3 pr-4">{formatTimestampSv(r.startedAt)}</td>
                  <td className="py-3 pr-4">
                    <span className="inline-flex items-center gap-2">
                      <span className={cn("h-2 w-2 rounded-full", statusDot(r.status))} />
                      {syncStatusLabel(r.status)}
                    </span>
                    {r.errorMessage && <p className="mt-0.5 max-w-xs truncate text-xs text-red-600">{r.errorMessage}</p>}
                  </td>
                  <td className="py-3 pr-4 text-muted-foreground">
                    {r.mode} · {r.trigger}
                  </td>
                  <td className="py-3 pr-4 text-right">{r.documentsInserted}</td>
                  <td className="py-3 pr-4 text-right">{r.documentsUpdated}</td>
                  <td className="py-3 pr-4 text-right">
                    {r.enrichmentsCreated}
                    {r.enrichmentErrors > 0 && <span className="text-red-600"> ({r.enrichmentErrors} fel)</span>}
                  </td>
                  <td className="py-3 text-right text-muted-foreground">{duration(r.startedAt, r.finishedAt)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {recentRuns.length === 0 && <p className="py-6 text-sm text-muted-foreground">Inga hämtningar ännu.</p>}
        </div>
      </section>

      {aiBatches.length > 0 && (
        <section>
          <h2 className="text-xl font-semibold tracking-tight">Sammanfattningsjobb</h2>
          <p className="mt-1 text-sm text-muted-foreground">Sammanfattningar skapas i omgångar med en AI-språkmodell.</p>
          <div className="mt-5 overflow-x-auto">
            <table className="w-full min-w-[560px] text-left text-sm">
              <thead className="border-b border-border text-xs text-muted-foreground">
                <tr>
                  <th className="py-2 pr-4 font-medium">Skapad</th>
                  <th className="py-2 pr-4 font-medium">Status</th>
                  <th className="py-2 pr-4 font-medium">Modell</th>
                  <th className="py-2 pr-4 text-right font-medium">Klara</th>
                  <th className="py-2 text-right font-medium">Kostnad</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border tabular-nums">
                {aiBatches.map((b) => (
                  <tr key={b.id}>
                    <td className="py-3 pr-4">{formatTimestampSv(b.createdAt)}</td>
                    <td className="py-3 pr-4">
                      <span className="inline-flex items-center gap-2">
                        <span className={cn("h-2 w-2 rounded-full", statusDot(b.status))} />
                        {aiBatchStatusLabel(b.status)}
                      </span>
                    </td>
                    <td className="py-3 pr-4 text-muted-foreground">{b.model}</td>
                    <td className="py-3 pr-4 text-right">
                      {b.completedCount}/{b.requestCount}
                      {b.failedCount > 0 && <span className="text-red-600"> ({b.failedCount} fel)</span>}
                    </td>
                    <td className="py-3 text-right text-muted-foreground">{b.actualCostUsd !== null ? `$${b.actualCostUsd.toFixed(4)}` : "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      )}
    </div>
  );
}
