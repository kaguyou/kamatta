-- 施設を選択式にし(product-specs/施設.md)、写真・動画の種類を足し(product-specs/投稿とDM.md)、申請承認記録の判定を外す。
-- 業務機能がまだ無く、対象の表に行が無い前提。

-- 部屋も屋外の場所も施設として持つ。屋外の場所には建物・階が無い
ALTER TABLE facilities ALTER COLUMN building_id DROP NOT NULL;
ALTER TABLE facilities ALTER COLUMN floor_number DROP NOT NULL;
ALTER TABLE facilities ADD CONSTRAINT ck_facilities_floor CHECK ((building_id IS NULL) = (floor_number IS NULL));
-- ak_facilities_floor_name は空の列を含む行を重複とみなさないので、屋外の場所の名前は別に守る
CREATE UNIQUE INDEX ak_facilities_outdoor_name ON facilities (name) WHERE building_id IS NULL;

-- 施設を選べば部屋も決まる
ALTER TABLE events DROP COLUMN room;
ALTER TABLE facility_use_plans DROP COLUMN room;
-- ひとことは予定のタイトルなので必須
ALTER TABLE facility_use_plans ALTER COLUMN comment SET NOT NULL;

-- 写真(1)は 4 枚まで、動画(2)は 1 つ。写真と動画を混ぜないことは ctl で確かめる(行をまたぐので CHECK では守れない)
ALTER TABLE media_files ADD COLUMN kind INTEGER NOT NULL;
ALTER TABLE media_files ADD CONSTRAINT ck_media_files_kind CHECK (kind IN (1, 2));
ALTER TABLE media_files ADD CONSTRAINT ck_media_files_sort_order CHECK (sort_order BETWEEN 1 AND CASE kind WHEN 2 THEN 1 ELSE 4 END);

-- 却下は無く、行があれば承認(sd33)
ALTER TABLE request_approvals DROP COLUMN approved;
