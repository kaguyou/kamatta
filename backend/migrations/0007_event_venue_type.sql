-- 学外・オンラインのイベントを登録できるようにする(product-specs/イベント.md、Issue #86)。

-- 開催形式: 1=学内 2=学外 3=オンライン。すでにある行は施設が入っているので学内にする
ALTER TABLE events ADD COLUMN venue_type INTEGER NOT NULL DEFAULT 1;
ALTER TABLE events ALTER COLUMN venue_type DROP DEFAULT;
-- 場所: オンラインの会議 URL は 255 文字を超えることがあるので 500 にする
ALTER TABLE events ADD COLUMN place VARCHAR(500);
ALTER TABLE events ALTER COLUMN facility_id DROP NOT NULL;
ALTER TABLE events ADD CONSTRAINT ck_events_venue_type CHECK (venue_type IN (1, 2, 3));
-- 学内なら施設だけ、学外・オンラインなら場所だけが入る
ALTER TABLE events ADD CONSTRAINT ck_events_venue CHECK (
    (venue_type = 1) = (facility_id IS NOT NULL) AND (venue_type = 1) = (place IS NULL)
);
