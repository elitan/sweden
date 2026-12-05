-- Core schema for Sweden Government KPI & Org Chart platform.
-- Documents are bound to department + date (never exclusively to a person),
-- and organizational roles carry temporal bounds (valid_from, valid_to) so
-- cabinet reshuffles never destroy historical data.

CREATE TABLE departments ( -- Swedish government ministry or Prime Minister's Office. @name(Department)
    id                        UUID      PRIMARY KEY NOT NULL,
    code                      TEXT      NOT NULL UNIQUE,
    slug                      TEXT      NOT NULL UNIQUE,
    name                      TEXT      NOT NULL,
    is_prime_ministers_office BOOLEAN   NOT NULL DEFAULT false,
    is_active                 BOOLEAN   NOT NULL DEFAULT true,
    source_url                TEXT,
    created_at                TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00')),
    updated_at                TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00'))
);

CREATE INDEX departments_active_name_idx ON departments (is_active DESC, is_prime_ministers_office DESC, name ASC, id ASC);

CREATE TABLE people ( -- Cabinet minister, Prime Minister, or political state secretary. @name(Person)
    id            UUID      PRIMARY KEY NOT NULL,
    external_id   TEXT      NOT NULL UNIQUE,
    intressent_id TEXT,
    slug          TEXT      NOT NULL UNIQUE,
    full_name     TEXT      NOT NULL,
    first_name    TEXT      NOT NULL,
    last_name     TEXT      NOT NULL,
    party         TEXT,
    portrait_url  TEXT,
    source_url    TEXT,
    created_at    TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00')),
    updated_at    TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00'))
);

CREATE INDEX people_intressent_idx ON people (intressent_id, id);
CREATE INDEX people_name_idx ON people (last_name ASC, first_name ASC, id ASC);

CREATE TABLE tenures ( -- Time-bounded appointment in a government department. @name(Tenure)
    id                   UUID      PRIMARY KEY NOT NULL,
    person_id            UUID      NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    department_id        UUID      NOT NULL REFERENCES departments(id) ON DELETE CASCADE,
    reports_to_person_id UUID      REFERENCES people(id) ON DELETE SET NULL,
    role_title           TEXT      NOT NULL,
    role_kind            TEXT      NOT NULL CHECK (role_kind IN ('prime_minister', 'minister', 'state_secretary')),
    valid_from           DATE      NOT NULL,
    valid_to             DATE,
    is_current           BOOLEAN   NOT NULL DEFAULT false,
    source_system        TEXT      NOT NULL,
    source_url           TEXT,
    created_at           TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00')),
    updated_at           TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00')),
    UNIQUE (person_id, department_id, role_title, valid_from)
);

CREATE INDEX tenures_dept_current_idx ON tenures (department_id, is_current DESC, role_kind ASC, valid_from DESC, id ASC);
CREATE INDEX tenures_person_idx ON tenures (person_id, valid_from DESC, id ASC);

CREATE TABLE agencies ( -- Independent central government agency governed collectively by the Government. @name(Agency)
    id            UUID      PRIMARY KEY NOT NULL,
    department_id UUID      NOT NULL REFERENCES departments(id) ON DELETE CASCADE,
    slug          TEXT      NOT NULL UNIQUE,
    name          TEXT      NOT NULL,
    short_name    TEXT,
    org_number    TEXT,
    category      TEXT      NOT NULL DEFAULT 'Statlig förvaltningsmyndighet',
    source_name   TEXT      NOT NULL,
    source_url    TEXT      NOT NULL,
    created_at    TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00')),
    updated_at    TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00'))
);

CREATE INDEX agencies_dept_name_idx ON agencies (department_id, name ASC, id ASC);

CREATE TABLE documents ( -- Parliamentary or governmental source document bound to department and date. @name(Document)
    id                  UUID      PRIMARY KEY NOT NULL,
    external_id         TEXT      NOT NULL UNIQUE,
    doc_type            TEXT      NOT NULL CHECK (doc_type IN ('dir', 'sou', 'ds', 'remiss', 'lagradsremiss', 'prop', 'bet', 'sfs', 'ip', 'fr')),
    canonical_code      TEXT,
    parliament_session  TEXT,
    designation         TEXT,
    title               TEXT      NOT NULL,
    department_id       UUID      REFERENCES departments(id) ON DELETE SET NULL,
    addressed_person_id UUID      REFERENCES people(id) ON DELETE SET NULL,
    committee_code      TEXT,
    published_date      DATE      NOT NULL,
    submitted_date      DATE,
    answered_date       DATE,
    decided_date        DATE,
    status_text         TEXT,
    outcome             TEXT      CHECK (outcome IN ('approved', 'remarks', 'rejected', 'neutral')),
    source_system       TEXT      NOT NULL CHECK (source_system IN ('riksdagen', 'g0v', 'regeringen')),
    source_url          TEXT      NOT NULL,
    summary_excerpt     TEXT,
    created_at          TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00')),
    updated_at          TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00'))
);

CREATE INDEX documents_dept_date_idx ON documents (department_id, published_date DESC, id DESC);
CREATE INDEX documents_type_date_idx ON documents (doc_type, published_date DESC, id DESC);
CREATE INDEX documents_canonical_idx ON documents (canonical_code, id);
CREATE INDEX documents_addressed_idx ON documents (addressed_person_id, published_date DESC, id DESC);

CREATE TABLE legislative_chains ( -- Linked legislative process from directive/inquiry to decision/law. @name(LegislativeChain)
    id              UUID      PRIMARY KEY NOT NULL,
    chain_key       TEXT      NOT NULL UNIQUE,
    slug            TEXT      NOT NULL UNIQUE,
    title           TEXT      NOT NULL,
    department_id   UUID      REFERENCES departments(id) ON DELETE SET NULL,
    current_stage   TEXT      NOT NULL CHECK (current_stage IN ('dir', 'sou', 'remiss', 'lagradsremiss', 'prop', 'bet', 'sfs')),
    started_date    DATE      NOT NULL,
    latest_date     DATE      NOT NULL,
    decided_date    DATE,
    friction_rating TEXT      CHECK (friction_rating IN ('approved', 'remarks', 'rejected', 'neutral')),
    created_at      TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00')),
    updated_at      TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00'))
);

CREATE INDEX chains_dept_latest_idx ON legislative_chains (department_id, latest_date DESC, id DESC);
CREATE INDEX chains_stage_latest_idx ON legislative_chains (current_stage, latest_date DESC, id DESC);
CREATE INDEX chains_latest_idx ON legislative_chains (latest_date DESC, id DESC);

CREATE TABLE chain_documents ( -- Association linking a document into a legislative chain stage. @name(ChainDocument)
    id               UUID      PRIMARY KEY NOT NULL,
    chain_id         UUID      NOT NULL REFERENCES legislative_chains(id) ON DELETE CASCADE,
    document_id      UUID      NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    stage            TEXT      NOT NULL CHECK (stage IN ('dir', 'sou', 'remiss', 'lagradsremiss', 'prop', 'bet', 'sfs')),
    link_source      TEXT      NOT NULL CHECK (link_source IN ('riksdagen_ref', 'g0v_chain', 'regex_citation', 'anchor')),
    matched_citation TEXT,
    created_at       TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00')),
    UNIQUE (chain_id, document_id)
);

CREATE INDEX chain_documents_chain_idx ON chain_documents (chain_id, stage ASC, id ASC);
CREATE INDEX chain_documents_doc_idx ON chain_documents (document_id, id);

CREATE TABLE document_enrichments ( -- Structured AI summary and friction classification versioned by prompt_version. @name(DocumentEnrichment)
    id                 UUID      PRIMARY KEY NOT NULL,
    document_id        UUID      NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    prompt_version     TEXT      NOT NULL,
    model              TEXT      NOT NULL,
    headline           TEXT      NOT NULL,
    summary            TEXT      NOT NULL,
    impacts_json       JSON      NOT NULL,
    friction_rating    TEXT      CHECK (friction_rating IN ('approved', 'remarks', 'rejected', 'neutral')),
    friction_rationale TEXT,
    created_at         TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00')),
    UNIQUE (document_id, prompt_version)
);

CREATE INDEX enrichments_doc_version_idx ON document_enrichments (document_id, prompt_version);

CREATE TABLE sync_runs ( -- Audit log of automated and manual synchronization executions. @name(SyncRun)
    id                   UUID      PRIMARY KEY NOT NULL,
    mode                 TEXT      NOT NULL CHECK (mode IN ('sample', 'full')),
    trigger              TEXT      NOT NULL CHECK (trigger IN ('cli', 'cron', 'rpc')),
    status               TEXT      NOT NULL CHECK (status IN ('running', 'succeeded', 'partial', 'failed')),
    started_at           TIMESTAMP NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f+00:00')),
    finished_at          TIMESTAMP,
    departments_upserted INTEGER   NOT NULL DEFAULT 0,
    people_upserted      INTEGER   NOT NULL DEFAULT 0,
    tenures_upserted     INTEGER   NOT NULL DEFAULT 0,
    agencies_upserted    INTEGER   NOT NULL DEFAULT 0,
    documents_inserted   INTEGER   NOT NULL DEFAULT 0,
    documents_updated    INTEGER   NOT NULL DEFAULT 0,
    chains_upserted      INTEGER   NOT NULL DEFAULT 0,
    enrichments_created  INTEGER   NOT NULL DEFAULT 0,
    enrichment_errors    INTEGER   NOT NULL DEFAULT 0,
    source_summary       JSON      NOT NULL,
    error_message        TEXT
);

CREATE INDEX sync_runs_started_idx ON sync_runs (started_at DESC, id DESC);
