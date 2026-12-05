# Regeringskollen — Sveriges regering (KPI & Org Chart)

100 % automatisk KPI- och organisationsplattform för Sveriges regering, byggd på `elitan/northstack` (`v0.4.0`: Rust/axum/sqlx/SQLite + React 19/Tailwind v4/shadcn/ui i en binär) med strukturerad AI-berikning via Opper.ai.

## Snabbstart

```sh
just setup                # installerar web-beroenden och migrerar SQLite (data/dev.db)
SYNC_MODE=sample just sync # hämtar riktig data från Riksdagen, g0v.se, regeringen.se & myndighetsbaslinjen
just dev                  # startar API (:3000) + Vite (:5173) i bakgrunden
```

Öppna http://localhost:5173.

## Kommandon

| Kommando | Beskrivning |
|---|---|
| `SYNC_MODE=sample just sync` | Snabb och idempotent synk (default `sample`) |
| `SYNC_MODE=full just sync` | Fullständig synk över fler dokument och längre tidsfönster |
| `just check` | Migrera, generera Rust/TS-typer, kompilera och typkontrollera |
| `just verify` | Full verifiering: `check` + `fmt` + `clippy` + tester + `.sqlx`-cache + build |
| `just e2e` | Playwright-röktest mot kompilerad binär |
| `just build` | Release-binär med inbäddad frontend (`target/release/app` & `target/release/sync`) |

## Schemaläggning (Cron var 6:e timme)

Appen har inbyggd UTC-cron i `server/src/features/sync/mod.rs` (`0 0 */6 * * *`) som kör automatiskt när huvudbinären `app` (eller `app worker`) körs. Alternativt för extern system-cron:

```cron
0 */6 * * * cd /srv/regeringskollen && DATABASE_URL=sqlite:/data/app.db SYNC_MODE=full ./target/release/sync >> /var/log/regeringskollen-sync.log 2>&1
```

## Miljövariabler

Se [.env.example](.env.example):
- `DATABASE_URL` (default `sqlite:data/dev.db`)
- `SYNC_MODE` (`sample` eller `full`, default `sample`)
- `OPPER_API_KEY` (valfri i dev; krävs för live AI-berikning via Opper.ai)
- `OPPER_MODEL` (valfri, default `openai/gpt-4o-mini`)
- `PORT` / `HOST` (default `3000` / `0.0.0.0`)

Se [ARCHITECTURE.md](ARCHITECTURE.md) och [DECISIONS.md](DECISIONS.md) för arkitektur och tekniska avvägningar.
