# Architecture — Regeringskollen (Sweden Government KPI & Org Chart)

## Stack & Northstack Alignment
Built strictly on `elitan/northstack` (`0.4.0`): single Rust binary (`axum` + compile-time-checked `sqlx` on SQLite WAL) serving typed RPC (`/rpc/*`), embedded React 19 + TypeScript + Tailwind CSS v4 + shadcn/ui (`web/app/`), background jobs, and UTC cron.

- **Database → Rust → TypeScript:** SQL migrations (`server/migrations/`) generate `server/src/db/schema.rs` and `server/sqlx.toml`; Rust RPC procedures generate `web/northstack/` (`api.*` hooks and types).
- **Code language:** English for all code, schema, RPC names, and docs. **UI & AI outputs:** Swedish (`sv-SE`).

## Data Sources (Modular Adapters in `server/src/features/sync/`)
1. **Tier 1 — `data.riksdagen.se` (Required):**
   - `personlista/?utformat=json&rdlstatus=samtliga` → active & historical ministers (`typ == "Departement"`), parties, portraits, `sourceid`/`intressent_id`, and temporal tenures (`from`/`tom`).
   - `dokumentlista` + `dokumentstatus/{dok_id}.json` → `prop`, `bet`, `ip`, `fr`, `dir`, `sou`, `sfs`, including `dokaktivitet` (submission/answer/decision dates), `dokintressent`, `dokreferens`, and `dokutskottsforslag`.
2. **Tier 2 — `g0v.se` & `regeringen.se` (Defensive):**
   - `g0v.se` JSON feeds (`kommittedirektiv`, `statens-offentliga-utredningar`, `remisser`, `lagradsremiss`, `api/chains.json`, `api/codes.json`) for early legislative stages and pre-linked chains.
   - `regeringen.se` state secretary appointment announcements for political staff (`statssekreterare`) linked to departments/ministers. Failures degrade gracefully without blocking Tier 1.
3. **Tier 3 — Agencies (`AgencyAdapter`):**
   - Versioned, source-attributed baseline (`server/data/agencies.json`, citing SCB Myndighetsregistret / regeringen.se) behind the `AgencyAdapter` trait so a live feed can be swapped in without schema changes.

## Core Data Model (SQLite WAL)
- `departments` (`code` unique, `slug`, `name`, `is_prime_ministers_office`)
- `people` (`external_id` unique, `slug`, `full_name`, `party`, `portrait_url`)
- `tenures` (`person_id`, `department_id`, `role_title`, `role_kind`, `valid_from`, `valid_to`, unique on natural key) — preserves full history across minister transitions.
- `agencies` (`slug` unique, `department_id`, `name`, `org_number`, `source_name`, `source_url`)
- `documents` (`external_id` unique, `doc_type`, `canonical_code`, `title`, `department_id`, `addressed_person_id`, `published_date`, `submitted_at`, `answered_at`, `decided_at`, `status_text`, `outcome`, `source_url`, `source_system`, `raw_excerpt`) — bound to department + date, never exclusively to a person.
- `legislative_chains` (`chain_key` unique, `slug` unique, `title`, `department_id`, `current_stage`, `started_date`, `latest_date`, `decided_date`, `friction_status`) + `chain_documents` (`chain_id`, `document_id`, `stage`, `link_source`).
- `document_enrichments` (`document_id`, `prompt_version` unique, `headline`, `summary`, `impacts_json`, `friction_rating`, `friction_rationale`, `model`) — guarantees 0 duplicate AI calls on re-sync.
- `sync_runs` (`mode`, `status`, `started_at`, `finished_at`, counts, `source_summary` JSON, `error_message`).

## Sync, Chain Linking & Opper.ai Enrichment
- **Idempotency:** All upserts use `ON CONFLICT(...) DO UPDATE`; re-running sync produces 0 duplicates and 0 new Opper calls for already-enriched `(document_id, prompt_version)` pairs.
- **Chain Linker:** Combines Riksdagen `dokreferens`, g0v `chains.json`, and deterministic Swedish regex extraction (`Dir.`, `SOU`, `Ds`, `Prop.`, `Bet.`, `SFS`).
- **Opper.ai Client:** Injectable `EnrichmentClient` trait; production implementation calls `POST https://api.opper.ai/v3/compat/chat/completions` with strict `response_format: json_schema`, retries with exponential backoff, and skips single-document failures cleanly. Runs live if `OPPER_API_KEY` is set; deterministic unit tests inject mock clients.
- **Execution:** CLI binary (`cargo run -p server --bin sync` / `just sync`) respecting `SYNC_MODE=sample|full` (default `sample`) AND northstack 6-hour `Cron` (`0 0 */6 * * *`) + background `Job`.

## KPI Engine & Frontend Views (`server/src/features/gov/` + `web/app/`)
Deterministic KPIs per department & active minister: pipeline stage distribution, Cycle Time median days (`null` when insufficient completed chains), Answer SLA (avg days + % within 14 days on answered `fr`/`ip`), friction distribution, 12-week weekly activity sparkline, and sourced Changelog.

- `/` — Executive overview: KPI strip, last successful sync, sortable/filterable department & minister scorecard table.
- `/org` — 4-level constitutional org chart: solid lines (Statsminister/SB → Departement/Statsråd) vs dashed lines (independent agencies, no *ministerstyre*), party filter, view toggle, detail panel with political staff & scorecard link.
- `/minister/[slug]` — Minister scorecard, KPI cards with honest empty states, pipeline strip, AI-enriched Changelog.
- `/arende/[slug]` — Legislative chain vertical timeline, Opper summary, friction badge, original document links.
- `/status` — `sync_runs` history, adapter health/counts, AI coverage, and methodology.
