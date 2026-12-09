-- 公開範囲を「学内全体」か「選んだ学科だけ」にし、選んだ学科を公開先に持つ(product-specs/アカウントと設定.md、Issue #34)。
-- カレッジを選んだときは、そのカレッジの学科を全部入れる。
-- 「選んだ学科だけなら公開先が 1 行以上、学内全体なら無い」は行をまたぐので CHECK で書けない。ctl で確かめる。

ALTER TABLE posts ADD CONSTRAINT ck_posts_visibility CHECK (visibility IN (1, 2));     -- 1=学内全体 2=選んだ学科だけ
ALTER TABLE events ADD CONSTRAINT ck_events_visibility CHECK (visibility IN (1, 2));   -- 同上

CREATE TABLE visibility_targets (
    target_id           BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    post_id             BIGINT REFERENCES posts (post_id),
    event_id            BIGINT REFERENCES events (event_id),
    department_id       BIGINT NOT NULL REFERENCES departments (department_id),
    CONSTRAINT ak_visibility_targets_post_department UNIQUE (post_id, department_id),
    CONSTRAINT ak_visibility_targets_event_department UNIQUE (event_id, department_id),
    CONSTRAINT ck_visibility_targets_target CHECK (num_nonnulls(post_id, event_id) = 1)
);
COMMENT ON TABLE visibility_targets IS '公開先';
CREATE INDEX idx_visibility_targets_event_id ON visibility_targets (event_id);
CREATE INDEX idx_visibility_targets_department_id ON visibility_targets (department_id);
ALTER TABLE visibility_targets ENABLE ROW LEVEL SECURITY;
