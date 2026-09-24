CREATE TABLE IF NOT EXISTS execution_box (
    intent              TEXT        PRIMARY KEY,
    trading_day         DATE        NOT NULL,
    box_key             TEXT        NOT NULL,
    mode                TEXT        NOT NULL,
    symbol              TEXT        NOT NULL,
    expiry              TEXT        NOT NULL,
    direction           TEXT        NOT NULL,
    lower_strike_units  BIGINT      NOT NULL,
    upper_strike_units  BIGINT      NOT NULL,
    quantity_units      INTEGER     NOT NULL,
    state               TEXT        NOT NULL,
    opened_at           TIMESTAMPTZ NOT NULL,
    closed_at           TIMESTAMPTZ,
    expected_net_units  BIGINT      NOT NULL,
    gross_edge_units    BIGINT      NOT NULL,
    margin_units        BIGINT      NOT NULL,
    margin_basis        TEXT        NOT NULL,
    rate_card_version   TEXT        NOT NULL,
    profile_revision    BIGINT,
    exit_reason         TEXT,
    realised_net_units  BIGINT,
    detail              TEXT,
    projected_day       DATE        NOT NULL,
    projected_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS execution_box_day ON execution_box (trading_day, opened_at);

CREATE TABLE IF NOT EXISTS execution_order (
    intent              TEXT        NOT NULL,
    phase               TEXT        NOT NULL,
    leg                 SMALLINT    NOT NULL,
    role                TEXT        NOT NULL,
    side                TEXT        NOT NULL,
    security_id         INTEGER     NOT NULL,
    limit_units         BIGINT      NOT NULL,
    quantity_units      INTEGER     NOT NULL,
    correlation         TEXT,
    broker_ref          TEXT,
    dispatched_at       TIMESTAMPTZ,
    acknowledged_at     TIMESTAMPTZ,
    filled_units        INTEGER     NOT NULL,
    turnover_units      BIGINT      NOT NULL,
    status              TEXT        NOT NULL,
    rejection           TEXT,
    projected_day       DATE        NOT NULL,
    projected_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (intent, phase, leg)
);

CREATE TABLE IF NOT EXISTS execution_fill (
    fill_id             TEXT        PRIMARY KEY,
    intent              TEXT        NOT NULL,
    phase               TEXT        NOT NULL,
    leg                 SMALLINT    NOT NULL,
    price_units         BIGINT      NOT NULL,
    quantity_units      INTEGER     NOT NULL,
    filled_at           TIMESTAMPTZ NOT NULL
);

CREATE INDEX IF NOT EXISTS execution_fill_intent ON execution_fill (intent);

CREATE TABLE IF NOT EXISTS execution_event (
    journal_day         DATE        NOT NULL,
    seq                 BIGINT      NOT NULL,
    intent              TEXT        NOT NULL,
    kind                TEXT        NOT NULL,
    happened_at         TIMESTAMPTZ NOT NULL,
    record              TEXT        NOT NULL,
    PRIMARY KEY (journal_day, seq)
);

CREATE INDEX IF NOT EXISTS execution_event_intent ON execution_event (intent, happened_at);
