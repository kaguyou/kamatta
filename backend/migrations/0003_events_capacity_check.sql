-- 人数制限と定員を矛盾させない: 人数制限ありなら定員が入り、なしなら空(ER 図の「行の制約」)。
ALTER TABLE events ADD CONSTRAINT ck_events_capacity CHECK (has_capacity = (capacity IS NOT NULL));
