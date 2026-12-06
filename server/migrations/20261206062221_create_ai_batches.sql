-- Persistent tracking for asynchronous Opper.ai Batch API jobs (`/v3/batches`, ~50% lower cost).
-- Persisted in SQLite so in-flight batches survive restarts and never duplicate submissions.

CREATE TABLE ai_batches ( -- Asynchronous AI enrichment batch submitted to Opper.ai /v3/batches. @name(AiBatch)
    id                UUID      PRIMARY KEY NOT NULL,
    provider          TEXT      NOT NULL,
    external_batch_id TEXT      NOT NULL UNIQUE,
    model             TEXT      NOT NULL,
    prompt_version    TEXT      NOT NULL,
    status            TEXT      NOT NULL CHECK (status IN ('submitted', 'in_progress', 'finalizing', 'completed', 'failed', 'expired', 'cancelled')),
    request_count     INTEGER   NOT NULL DEFAULT 0,
    completed_count   INTEGER   NOT NULL DEFAULT 0,
    failed_count      INTEGER   NOT NULL DEFAULT 0,
    applied_count     INTEGER   NOT NULL DEFAULT 0,
    actual_cost_usd   REAL,
    error_message     TEXT,
    created_at        TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00')),
    finished_at       TIMESTAMP,
    updated_at        TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00'))
);

CREATE INDEX ai_batches_status_created_idx ON ai_batches (status ASC, created_at DESC, id DESC);
CREATE INDEX ai_batches_created_idx ON ai_batches (created_at DESC, id DESC);

CREATE TABLE ai_batch_items ( -- Document included in an asynchronous AI enrichment batch. @name(AiBatchItem)
    id            UUID      PRIMARY KEY NOT NULL,
    batch_id      UUID      NOT NULL REFERENCES ai_batches(id) ON DELETE CASCADE,
    document_id   UUID      NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    custom_id     TEXT      NOT NULL,
    status        TEXT      NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'applied', 'failed')),
    error_message TEXT,
    created_at    TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00')),
    UNIQUE (batch_id, document_id)
);

CREATE INDEX ai_batch_items_doc_idx ON ai_batch_items (document_id, status);
CREATE INDEX ai_batch_items_batch_idx ON ai_batch_items (batch_id, id);
