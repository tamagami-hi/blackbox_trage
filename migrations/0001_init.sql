CREATE TABLE IF NOT EXISTS pipeline_run (
    trading_day   DATE        NOT NULL,
    stage         TEXT        NOT NULL,
    status        TEXT        NOT NULL,
    attempts      INTEGER     NOT NULL,
    duration_ms   BIGINT,
    detail        TEXT        NOT NULL DEFAULT '',
    recorded_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trading_day, stage)
);

CREATE TABLE IF NOT EXISTS limit_usage (
    trading_day   DATE        NOT NULL,
    limit_key     TEXT        NOT NULL,
    used          BIGINT      NOT NULL,
    cap           BIGINT      NOT NULL,
    recorded_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trading_day, limit_key)
);

CREATE TABLE IF NOT EXISTS setting_change (
    id            BIGSERIAL   PRIMARY KEY,
    setting_key   TEXT        NOT NULL,
    value         BOOLEAN     NOT NULL,
    changed_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS market_holiday (
    day           DATE        PRIMARY KEY,
    description   TEXT        NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS box_candidate (
    id            BIGSERIAL   PRIMARY KEY,
    trading_day   DATE        NOT NULL,
    seen_at       TIMESTAMPTZ NOT NULL,
    underlying    TEXT        NOT NULL,
    expiry        DATE        NOT NULL,
    k1            NUMERIC(14, 4) NOT NULL,
    k2            NUMERIC(14, 4) NOT NULL,
    width         NUMERIC(14, 4) NOT NULL,
    debit         NUMERIC(14, 4) NOT NULL,
    edge          NUMERIC(14, 4) NOT NULL,
    verdict       TEXT        NOT NULL
);

CREATE INDEX IF NOT EXISTS box_candidate_day ON box_candidate (trading_day, seen_at);

CREATE TABLE IF NOT EXISTS box_order (
    id            BIGSERIAL   PRIMARY KEY,
    candidate_id  BIGINT      REFERENCES box_candidate (id),
    trading_day   DATE        NOT NULL,
    leg           SMALLINT    NOT NULL,
    side          TEXT        NOT NULL,
    security_id   TEXT        NOT NULL,
    quantity      INTEGER     NOT NULL,
    submitted_at  TIMESTAMPTZ NOT NULL,
    acked_at      TIMESTAMPTZ,
    status        TEXT        NOT NULL,
    broker_ref    TEXT
);

CREATE INDEX IF NOT EXISTS box_order_day ON box_order (trading_day, submitted_at);

CREATE TABLE IF NOT EXISTS box_fill (
    id            BIGSERIAL   PRIMARY KEY,
    order_id      BIGINT      NOT NULL REFERENCES box_order (id),
    price         NUMERIC(14, 4) NOT NULL,
    quantity      INTEGER     NOT NULL,
    filled_at     TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS pnl_day (
    trading_day     DATE        PRIMARY KEY,
    gross           NUMERIC(16, 4) NOT NULL,
    net             NUMERIC(16, 4) NOT NULL,
    margin_peak     NUMERIC(16, 4) NOT NULL,
    boxes_attempted INTEGER     NOT NULL,
    boxes_closed    INTEGER     NOT NULL,
    recorded_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);
