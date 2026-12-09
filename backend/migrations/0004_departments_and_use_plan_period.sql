-- 所属クラスを所属学科に変え(Issue #79)、施設利用予定の利用時間を開始・終了に分け(ADR-0040)、
-- いいね・共有・フォローに削除フラグを戻す(ADR-0009)。
-- 業務機能がまだ無く、対象の表に行が無い前提。列を作り直すので、行があると中身は移らない。

-- 所属学科: 学籍番号から自動で決める。教職員は空なので profiles 側は NULL 可
ALTER TABLE profiles DROP COLUMN class_id;
DROP TABLE classes;

CREATE TABLE departments (
    department_id       BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    college             VARCHAR(100) NOT NULL,
    name                VARCHAR(100) NOT NULL,
    CONSTRAINT ak_departments_name UNIQUE (college, name)
);
COMMENT ON TABLE departments IS '所属学科';
ALTER TABLE departments ENABLE ROW LEVEL SECURITY;

ALTER TABLE profiles ADD COLUMN department_id BIGINT REFERENCES departments (department_id);
CREATE INDEX idx_profiles_department_id ON profiles (department_id);
-- 学年は本人が選ぶ。選ぶ前と教職員は空
ALTER TABLE profiles ADD COLUMN grade INTEGER;
ALTER TABLE profiles ADD CONSTRAINT ck_profiles_grade CHECK (grade >= 1);

-- 施設利用予定: 利用日・利用時間(文字)を、開始日時・終了日時にする
ALTER TABLE facility_use_plans DROP COLUMN use_date;
ALTER TABLE facility_use_plans DROP COLUMN use_time;
ALTER TABLE facility_use_plans ADD COLUMN starts_at TIMESTAMPTZ NOT NULL;
ALTER TABLE facility_use_plans ADD COLUMN ends_at TIMESTAMPTZ NOT NULL;

-- 取り消し・解除は DELETE のまま。アカウントや投稿・イベントの削除のときだけ削除フラグを立てる
ALTER TABLE follows ADD COLUMN is_deleted BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE follows ADD COLUMN deleted_at TIMESTAMPTZ;
ALTER TABLE follows ADD CONSTRAINT ck_follows_deleted CHECK (is_deleted = (deleted_at IS NOT NULL));

ALTER TABLE likes ADD COLUMN is_deleted BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE likes ADD COLUMN deleted_at TIMESTAMPTZ;
ALTER TABLE likes ADD CONSTRAINT ck_likes_deleted CHECK (is_deleted = (deleted_at IS NOT NULL));

ALTER TABLE shares ADD COLUMN is_deleted BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE shares ADD COLUMN deleted_at TIMESTAMPTZ;
ALTER TABLE shares ADD CONSTRAINT ck_shares_deleted CHECK (is_deleted = (deleted_at IS NOT NULL));
