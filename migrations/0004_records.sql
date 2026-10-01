CREATE TABLE IF NOT EXISTS box_figures (
    intent                  TEXT        PRIMARY KEY,
    trading_day             DATE        NOT NULL,
    mode                    TEXT        NOT NULL,
    signalled_at            TIMESTAMPTZ NOT NULL,
    first_dispatched_at     TIMESTAMPTZ,
    entry_filled_at         TIMESTAMPTZ,
    entry_slippage_units    BIGINT,
    sources                 TEXT,
    margin_estimate         TEXT,
    projected_day           DATE        NOT NULL,
    projected_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS broker_message (
    trading_day   DATE        NOT NULL,
    channel       TEXT        NOT NULL,
    line          BIGINT      NOT NULL,
    received_at   TIMESTAMPTZ NOT NULL,
    origin        TEXT,
    body          TEXT        NOT NULL,
    PRIMARY KEY (trading_day, channel, line)
);

CREATE TABLE IF NOT EXISTS charge_check (
    trading_day       DATE        PRIMARY KEY,
    checked_at        TIMESTAMPTZ NOT NULL,
    live_orders       INTEGER     NOT NULL,
    orders_compared   INTEGER     NOT NULL,
    orders_waiting    INTEGER     NOT NULL,
    heads             TEXT        NOT NULL,
    failure           TEXT
);

CREATE TABLE IF NOT EXISTS activity_record (
    trading_day   DATE        NOT NULL,
    line          BIGINT      NOT NULL,
    happened_at   TIMESTAMPTZ NOT NULL,
    severity      TEXT        NOT NULL,
    source        TEXT        NOT NULL,
    text          TEXT        NOT NULL,
    PRIMARY KEY (trading_day, line)
);
