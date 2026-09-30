DROP TABLE IF EXISTS box_fill;
DROP TABLE IF EXISTS box_order;
DROP TABLE IF EXISTS box_candidate;
DROP TABLE IF EXISTS pnl_day;

ALTER TABLE execution_order ADD COLUMN IF NOT EXISTS attempt INTEGER NOT NULL DEFAULT 0;
ALTER TABLE execution_order DROP CONSTRAINT IF EXISTS execution_order_pkey;
ALTER TABLE execution_order ADD PRIMARY KEY (intent, phase, attempt, leg);
