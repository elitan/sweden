import {
  Activity,
  CheckCircle2,
  Clock,
  Database,
  ExternalLink,
  Layers,
  RefreshCw,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { api } from "northstack";
import { cn } from "@/lib/utils";
import {
  aiBatchStatusClass,
  aiBatchStatusLabel,
  formatTimestampSv,
  syncStatusClass,
  syncStatusLabel,
} from "../components/labels";

function durationLabel(startIso: string, endIso: string | null): string {
  if (!endIso) return "Pågår";
  const ms = new Date(endIso).getTime() - new Date(startIso).getTime();
  if (Number.isNaN(ms) || ms < 0) return "—";
  if (ms < 1000) return `${ms} ms`;
  return `${(ms / 1000).toFixed(1)} s`;
}

function sourceStatusBadge(status: string): { label: string; cls: string } {
  switch (status) {
    case "ok":
      return {
        label: "Aktiv",
        cls: "border-emerald-500/30 bg-emerald-500/15 text-emerald-300",
      };
    case "partial":
    case "degraded":
      return {
        label: "Degraderad",
        cls: "border-amber-500/30 bg-amber-500/15 text-amber-300",
      };
    case "skipped":
      return {
        label: "Ej konfigurerad",
        cls: "border-zinc-500/30 bg-zinc-500/15 text-zinc-300",
      };
    case "failed":
      return {
        label: "Fel",
        cls: "border-rose-500/30 bg-rose-500/15 text-rose-300",
      };
    default:
      return {
        label: "Väntar",
        cls: "border-sky-500/30 bg-sky-500/15 text-sky-300",
      };
  }
}

function aiModeLabel(mode: string): string {
  switch (mode) {
    case "batch":
      return "Opper Batch API (~50 % lägre kostnad)";
    case "sync":
      return "Synkront API-läge";
    default:
      return "AI-nyckel ej konfigurerad";
  }
}

export default function StatusPage() {
  const data = api.gov.status.useQuery(null);
  const triggerSync = api.sync.trigger.useMutation();
  const pollBatches = api.sync.pollBatches.useMutation();
  const {
    latestRun,
    recentRuns,
    aiBatches,
    aiMode,
    counts,
    dataSources,
    opperConfigured,
    promptVersion,
    cronSchedule,
    methodology,
  } = data;

  return (
    <div className="space-y-6">
      <title>Regeringskollen — Driftstatus &amp; metodik</title>

      {/* Header */}
      <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <p className="text-[11px] font-medium uppercase tracking-widest text-muted-foreground">
            Systemhälsa · Datakällor · Opper Batch API · Metodbeskrivning
          </p>
          <h1 className="mt-1 text-2xl font-semibold tracking-tight text-foreground">
            Driftstatus &amp; automatisk synkronisering
          </h1>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={triggerSync.isPending}
            onClick={() => triggerSync.mutate({ mode: "sample" })}
            className="inline-flex items-center gap-1.5 rounded-md border border-sky-500/35 bg-sky-500/10 px-3 py-1.5 text-xs font-medium text-sky-200 transition-colors hover:bg-sky-500/20 disabled:opacity-50"
          >
            <RefreshCw className={cn("h-3.5 w-3.5", triggerSync.isPending && "animate-spin")} />
            {triggerSync.isPending ? "Köar datasynk…" : "Köa ny datasynk (sample)"}
          </button>

          <button
            type="button"
            disabled={pollBatches.isPending}
            onClick={() => pollBatches.mutate(null)}
            className="inline-flex items-center gap-1.5 rounded-md border border-border bg-card px-3 py-1.5 text-xs font-medium text-foreground/90 transition-colors hover:border-foreground/25 disabled:opacity-50"
          >
            <Layers className="h-3.5 w-3.5 text-amber-400" />
            {pollBatches.isPending ? "Pollar batch…" : "Polla Opper-batchar"}
          </button>

          {triggerSync.data?.enqueued && (
            <span className="text-xs text-emerald-400">Synkjobb köat.</span>
          )}
          {pollBatches.data?.enqueued && (
            <span className="text-xs text-emerald-400">Batch-pollning köad.</span>
          )}
        </div>
      </div>

      {/* Top System Health Strip */}
      <section className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Senaste synkkörning</span>
            <Activity className="h-3.5 w-3.5 text-emerald-400" />
          </div>
          <div className="mt-2">
            {latestRun ? (
              <div className="flex items-center gap-2">
                <span
                  className={cn(
                    "rounded border px-2 py-0.5 text-xs font-medium",
                    syncStatusClass(latestRun.status),
                  )}
                >
                  {syncStatusLabel(latestRun.status)}
                </span>
                <span className="font-mono-nums text-xs text-foreground">
                  {formatTimestampSv(latestRun.finishedAt ?? latestRun.startedAt)}
                </span>
              </div>
            ) : (
              <span className="text-sm text-muted-foreground">Ingen körning ännu</span>
            )}
          </div>
          <p className="mt-1.5 font-mono-nums text-[10px] text-muted-foreground">
            {cronSchedule}
          </p>
        </div>

        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Indexerat underlag</span>
            <Database className="h-3.5 w-3.5 text-sky-400" />
          </div>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono-nums text-2xl font-semibold text-foreground">
              {counts.documents}
            </span>
            <span className="text-xs text-muted-foreground">dokument</span>
          </div>
          <p className="mt-1 font-mono-nums text-[11px] text-muted-foreground">
            {counts.chains} kedjor · {counts.agencies} myndigheter
          </p>
        </div>

        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>Organisation</span>
            <CheckCircle2 className="h-3.5 w-3.5 text-indigo-400" />
          </div>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono-nums text-2xl font-semibold text-foreground">
              {counts.activeMinisters}
            </span>
            <span className="text-xs text-muted-foreground">aktiva statsråd</span>
          </div>
          <p className="mt-1 font-mono-nums text-[11px] text-muted-foreground">
            {counts.departments} departement · {counts.activeStateSecretaries} statssekreterare
          </p>
        </div>

        <div className="rounded-lg border border-border bg-card/80 p-4">
          <div className="flex items-center justify-between text-[11px] font-medium text-muted-foreground">
            <span>AI-berikning</span>
            <Sparkles className="h-3.5 w-3.5 text-amber-400" />
          </div>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="font-mono-nums text-2xl font-semibold text-foreground">
              {counts.enrichments}
            </span>
            <span className="font-mono-nums text-xs text-muted-foreground">
              / {counts.enrichableDocuments} dokument
            </span>
          </div>
          <p className="mt-1 font-mono-nums text-[11px] text-muted-foreground">
            prompt {promptVersion} · {opperConfigured ? aiModeLabel(aiMode) : "Ej konfigurerad"}
          </p>
        </div>
      </section>

      {/* Active Data Sources Grid */}
      <section className="space-y-3">
        <h2 className="text-sm font-semibold text-foreground">Aktiva datakällor &amp; adaptrar</h2>
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {dataSources.map((src) => {
            const st = sourceStatusBadge(src.status);
            return (
              <div
                key={src.id}
                className="flex flex-col justify-between rounded-lg border border-border bg-card/75 p-4"
              >
                <div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
                      {src.tier}
                    </span>
                    <span className={cn("rounded border px-1.5 py-0.5 text-[10px] font-medium", st.cls)}>
                      {st.label}
                    </span>
                  </div>
                  <h3 className="mt-1 text-sm font-semibold text-foreground">{src.name}</h3>
                  <p className="mt-1.5 text-xs leading-relaxed text-muted-foreground">
                    {src.description}
                  </p>
                </div>

                <div className="mt-3 flex items-center justify-between border-t border-border/70 pt-2.5 text-[11px]">
                  <span className="font-mono-nums text-foreground/90">
                    {src.recordCount} poster i DB
                  </span>
                  <a
                    href={src.url}
                    target="_blank"
                    rel="noreferrer"
                    className="inline-flex items-center gap-1 text-sky-400 hover:underline"
                  >
                    {src.url.replace(/^https?:\/\//, "")}
                    <ExternalLink className="h-3 w-3" />
                  </a>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Opper.ai Batch API Jobs (`ai_batches`) */}
      <section className="space-y-3">
        <div className="flex flex-col gap-1 sm:flex-row sm:items-center sm:justify-between">
          <div>
            <h2 className="inline-flex items-center gap-1.5 text-sm font-semibold text-foreground">
              <Layers className="h-4 w-4 text-amber-400" />
              Opper.ai Batch API (`/v3/batches` · ~50 % kostnadsbesparing)
            </h2>
            <p className="text-xs text-muted-foreground">
              När <code className="rounded bg-muted px-1 py-0.5 font-mono-nums text-[11px] text-foreground">OPPER_API_KEY</code> är satt skickas nya dokument automatiskt som asynkrona batchar (max 24 h, ofta klara på minuter) och pollas var 15:e minut.
            </p>
          </div>
          <span
            className={cn(
              "self-start rounded border px-2 py-0.5 text-[11px] font-medium sm:self-auto",
              aiMode === "batch"
                ? "border-emerald-500/30 bg-emerald-500/15 text-emerald-300"
                : "border-border bg-muted/50 text-muted-foreground",
            )}
          >
            Läge: {aiModeLabel(aiMode)}
          </span>
        </div>

        <div className="overflow-hidden rounded-lg border border-border bg-card/70">
          <div className="overflow-x-auto">
            <table className="w-full border-collapse text-left text-xs">
              <thead>
                <tr className="border-b border-border bg-muted/30 text-[11px] font-medium text-muted-foreground">
                  <th className="px-4 py-2.5">Batch-ID</th>
                  <th className="px-3 py-2.5">Status</th>
                  <th className="px-3 py-2.5">Modell</th>
                  <th className="px-3 py-2.5 text-right">Färdiga / Totalt</th>
                  <th className="px-3 py-2.5 text-right">Sparade</th>
                  <th className="px-3 py-2.5 text-right">Kostnad (USD)</th>
                  <th className="px-4 py-2.5 text-right">Skapad</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border/70 font-mono-nums">
                {aiBatches.length === 0 ? (
                  <tr>
                    <td
                      colSpan={7}
                      className="px-4 py-6 text-center font-sans text-muted-foreground"
                    >
                      Inga Opper-batchar har skickats ännu. Lägg till{" "}
                      <code className="rounded bg-muted px-1 py-0.5 text-foreground">
                        OPPER_API_KEY
                      </code>{" "}
                      i <code className="rounded bg-muted px-1 py-0.5 text-foreground">.env</code>{" "}
                      och kör{" "}
                      <code className="rounded bg-muted px-1 py-0.5 text-foreground">
                        just sync
                      </code>{" "}
                      för att starta batchad AI-berikning till halva priset.
                    </td>
                  </tr>
                ) : (
                  aiBatches.map((b) => (
                    <tr key={b.id} className="hover:bg-accent/25">
                      <td className="whitespace-nowrap px-4 py-2.5 text-foreground">
                        {b.externalBatchId}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 font-sans">
                        <span
                          className={cn(
                            "rounded border px-1.5 py-0.5 text-[10px] font-medium",
                            aiBatchStatusClass(b.status),
                          )}
                        >
                          {aiBatchStatusLabel(b.status)}
                        </span>
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 text-muted-foreground">
                        {b.model}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 text-right text-foreground">
                        {b.completedCount} / {b.requestCount}
                        {b.failedCount > 0 && (
                          <span className="ml-1 text-rose-400">({b.failedCount} fel)</span>
                        )}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 text-right text-sky-300">
                        {b.appliedCount}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 text-right text-emerald-300">
                        {b.actualCostUsd !== null ? `$${b.actualCostUsd.toFixed(4)}` : "—"}
                      </td>
                      <td className="whitespace-nowrap px-4 py-2.5 text-right text-muted-foreground">
                        {formatTimestampSv(b.createdAt)}
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      {/* Recent sync_runs Table */}
      <section className="space-y-3">
        <div className="flex items-center justify-between">
          <h2 className="text-sm font-semibold text-foreground">
            Senaste synkkörningar (`sync_runs`)
          </h2>
          <span className="inline-flex items-center gap-1 font-mono-nums text-[11px] text-muted-foreground">
            <Clock className="h-3.5 w-3.5" />
            Visar upp till 20 senaste körningar
          </span>
        </div>

        <div className="overflow-hidden rounded-lg border border-border bg-card/70">
          <div className="overflow-x-auto">
            <table className="w-full border-collapse text-left text-xs">
              <thead>
                <tr className="border-b border-border bg-muted/30 text-[11px] font-medium text-muted-foreground">
                  <th className="px-4 py-2.5">Startad</th>
                  <th className="px-3 py-2.5">Status</th>
                  <th className="px-3 py-2.5">Läge</th>
                  <th className="px-3 py-2.5">Trigger</th>
                  <th className="px-3 py-2.5 text-right">Nya dok</th>
                  <th className="px-3 py-2.5 text-right">Uppd. dok</th>
                  <th className="px-3 py-2.5 text-right">Kedjor</th>
                  <th className="px-3 py-2.5 text-right">AI-berikade</th>
                  <th className="px-3 py-2.5 text-right">AI-fel</th>
                  <th className="px-4 py-2.5 text-right">Tid</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border/70 font-mono-nums">
                {recentRuns.length === 0 ? (
                  <tr>
                    <td
                      colSpan={10}
                      className="px-4 py-8 text-center font-sans text-muted-foreground"
                    >
                      Inga synkkörningar har registrerats ännu. Kör{" "}
                      <code className="rounded bg-muted px-1 py-0.5 text-foreground">
                        just sync
                      </code>{" "}
                      eller klicka på knappen ovan.
                    </td>
                  </tr>
                ) : (
                  recentRuns.map((run) => (
                    <tr key={run.id} className="hover:bg-accent/25">
                      <td className="whitespace-nowrap px-4 py-2.5 text-foreground">
                        {formatTimestampSv(run.startedAt)}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 font-sans">
                        <span
                          className={cn(
                            "rounded border px-1.5 py-0.5 text-[10px] font-medium",
                            syncStatusClass(run.status),
                          )}
                        >
                          {syncStatusLabel(run.status)}
                        </span>
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 uppercase text-muted-foreground">
                        {run.mode}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 uppercase text-muted-foreground">
                        {run.trigger}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 text-right text-foreground">
                        {run.documentsInserted}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 text-right text-muted-foreground">
                        {run.documentsUpdated}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 text-right text-foreground">
                        {run.chainsUpserted}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 text-right text-sky-300">
                        {run.enrichmentsCreated}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 text-right text-muted-foreground">
                        {run.enrichmentErrors}
                      </td>
                      <td className="whitespace-nowrap px-4 py-2.5 text-right text-muted-foreground">
                        {durationLabel(run.startedAt, run.finishedAt)}
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      {/* Methodology & Constitutional Principles */}
      <section className="space-y-3">
        <h2 className="inline-flex items-center gap-1.5 text-sm font-semibold text-foreground">
          <ShieldCheck className="h-4 w-4 text-emerald-400" />
          Metodik &amp; datakvalitetsprinciper
        </h2>
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {methodology.map((item) => (
            <div
              key={item.title}
              className="rounded-lg border border-border bg-card/65 p-4"
            >
              <h3 className="text-xs font-semibold text-foreground">{item.title}</h3>
              <p className="mt-1.5 text-xs leading-relaxed text-muted-foreground">
                {item.body}
              </p>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}
