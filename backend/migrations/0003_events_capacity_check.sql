-- 人数制限と定員を矛盾させない: 人数制限ありなら定員が入り、なしなら空。定員は 1 以上(ER 図の「行の制約」「値の制約」)。
ALTER TABLE events ADD CONSTRAINT ck_events_capacity CHECK (has_capacity = (capacity IS NOT NULL));
ALTER TABLE events ADD CONSTRAINT ck_events_capacity_min CHECK (capacity >= 1);
