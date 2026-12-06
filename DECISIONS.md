# Decisions & Trade-offs

This document records pragmatic technical adaptations made during v1 implementation, why they were chosen, and how they can be upgraded in v2.

## 1. Framework & Database (`elitan/northstack` 0.4.0 + SQLite WAL)
- **What happened:** Inspected `elitan/northstack` (`v0.4.0`) and confirmed it is a single-binary Rust (`axum` + compile-time-checked `sqlx`) + React 19 + Tailwind CSS v4 + shadcn/ui + SQLite (WAL) framework with code-generated end-to-end types (`just check` / `just verify`).
- **Choice:** Scaffolded the project directly from `northstack 0.4.0` using SQLite (`DATABASE_URL=sqlite:data/dev.db`), keeping all northstack conventions (`features/<name>/`, compile-time `sqlx` macros, `api.*` RPC client, built-in `Jobs`/`Cron`, and a standalone `sync` CLI binary).
- **v2 upgrade:** Enable northstack's built-in scheduled SQLite backups (`VACUUM INTO` to S3/R2) or Litestream replication directly in production.

## 2. Structured AI Enrichment (Opper.ai Batch API `/v3/batches` + Sync Fallback)
- **What happened:** Inspecting `https://api.opper.ai/openapi.json` confirmed Opper.ai exposes both synchronous `POST /v3/compat/chat/completions` and asynchronous `POST /v3/batches` (`endpoint: "/v1/chat/completions"`, `GET /v3/batches/{id}`, `GET /v3/batches/{id}/results`) at ~50% lower batch pricing, with strict `response_format: json_schema` and explicit `max_completion_tokens` caps to prevent over-reservation.
- **Choice:** Implemented both `OpperBatchClient` (`/v3/batches`, persisted in SQLite `ai_batches` + `ai_batch_items`, polled every 15 minutes via northstack cron and on every sync, with in-flight duplicate exclusion) and `OpperClient` (synchronous fallback for `OPPER_ENRICH_MODE=sync` or `OPENROUTER_API_KEY`). Setting `OPPER_API_KEY` automatically activates 50%-cheaper Batch mode; OpenRouter synchronous calls were verified live on 29 real documents with 0 errors and 0 duplicate calls on re-sync.
- **v2 upgrade:** Add optional signed webhook handler (`POST /webhooks/opper`) for `OPPER_BATCH_CALLBACK_URL` so batches apply within seconds of completion without waiting for the 15-minute poll cron.

## 3. Tier 1 Minister Identity & Budget Bill Department Attribution
- **What happened:** Live inspection of `data.riksdagen.se/personlista/?utformat=json&rdlstatus=samtliga` showed newly appointed ministers without prior parliamentary seats (e.g., Emma Ytterell) can have an empty `intressent_id` while `sourceid` is always populated. Additionally, sub-parts of `Budgetpropositionen` (`Prop. 2026/27:1` `HE031d*`) omit the `organ` field on Riksdagen.
- **Choice:** Keyed `people.external_id` on `sourceid` (with `intressent_id` stored as an optional indexed lookup), mapped `Budgetpropositionen` / `Ålderspensionssystemet` propositions with empty `organ` to `Fi` (Finansdepartementet), and resolved missing departments on `fr`/`ip` via temporal `tenures` lookup on `published_date`.
- **v2 upgrade:** Cross-match name + active department tenure when Riksdagen retroactively assigns `intressent_id` to new ministers.

## 4. Tier 2 Sources (`g0v.se` JSON + `regeringen.se` Political Staff)
- **What happened:** `regeringen.se/rattsliga-dokument/remiss/` and `/rss/` returned 404, whereas `g0v.se` exposes clean JSON feeds (`kommittedirektiv`, `statens-offentliga-utredningar`, `remisser`, `lagradsremiss`, `api/codes.json`, `api/chains.json`, `pressmeddelanden.json`). State secretary appointments are published cleanly on `regeringen.se` press releases (23 active state secretaries parsed live from the 2026-12-04 announcement).
- **Choice:** Built a defensive Tier 2 adapter consuming `g0v.se` JSON feeds plus an HTML parser for the latest state secretary appointment announcement on `regeringen.se`, deduplicating `SOU`/`Dir.` against Tier 1 while inheriting g0v department codes and summaries. Any Tier 2 failure degrades cleanly to `status = 'partial'` without blocking Tier 1.
- **v2 upgrade:** Add direct parsing of individual `regeringen.se/sveriges-regering/<dept>/` staff pages and Lagrådet PDF opinion extraction.

## 5. Tier 3 Agencies (Versioned Source-Attributed Baseline behind `AgencyAdapter`)
- **What happened:** Probing `myndighetsregistret.scb.se` showed stateful ASP.NET MVC partials and broken `/Myndighet/Download` / `PrepareDownload` endpoints (HTTP 500/404), and Statskontoret's legacy URL returned 404.
- **Choice:** Implemented an `AgencyAdapter` trait backed by an embedded, versioned, source-attributed JSON file (`server/data/agencies.json`, 106 central agencies across all 10 line ministries, citing SCB Myndighetsregistret & `regeringen.se/myndigheter-med-flera/`).
- **v2 upgrade:** Swap `SeedAgencyAdapter` for a live open-data implementation of `AgencyAdapter` when a stable machine-readable SCB/Statskontoret JSON/CSV endpoint is available.

## 6. Cycle Time Minimum Sample Threshold (Honest Empty States)
- **What happened:** In `SYNC_MODE=sample`, several ministries have 0–1 completed multi-stage legislative chains (`decided_date > started_date`) while others (e.g. `Ju`, `S`, `Fi`, `U`) have 2–10.
- **Choice:** Set `MIN_CYCLE_TIME_SAMPLES = 2` in `server/src/features/gov/kpi.rs`; departments below the threshold return `median_days: null` and render `"Otillräckligt underlag"` with exact `n=` count instead of misleading or mocked numbers.
- **v2 upgrade:** Running `SYNC_MODE=full` populates broader multi-year history across all ministries, raising sample coverage automatically.
