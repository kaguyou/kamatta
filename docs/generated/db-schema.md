<!-- 自動生成。手で編集しない。再生成: make gen-docs -->
# DB スキーマ

## 0001_init.sql

```sql
-- 最初のマイグレーション。docs/design-docs/er-diagram.md(表 38)をそのまま写した(Issue #28)。
-- 表・列・制約を変えるときは、先に ER 図と詳細クラス図を直す。このファイルは適用後に書き換えず、次の番号で足す。
--
-- ER 図からの読み替え(Issue #28 の指定):
--   主キーの INT       → BIGINT の自動採番(GENERATED ALWAYS AS IDENTITY)。それを指す外部キーも BIGINT
--   TIMESTAMP          → TIMESTAMPTZ
--   それ以外の INT     → INTEGER(状態・種類・件数・表示順など)
-- 既定値は 削除フラグ = false、件数 = 0、既読 = false だけ。日時に既定値は付けない(時刻は app から渡す: ARCHITECTURE.md §5)。
-- 末尾で全表の RLS を有効にしている(ポリシーなし。ADR-0036)。
-- 制約の名前: ak_ = 重複禁止(ER 図の名前のまま)、ck_ = CHECK(ADR-0034)、idx_ = 外部キーの列の索引。
-- 状態の番号は ER 図に無いので、並び順で仮に決めた(イベント 1=開催予定 2=中止、イベント参加 1=参加 2=取消)。#34 で値の一覧が決まったら合わせる。

-- === アカウント =================================================================

CREATE TABLE google_accounts (
    google_account_id   VARCHAR(255) PRIMARY KEY,
    email               VARCHAR(255) NOT NULL
);
COMMENT ON TABLE google_accounts IS 'Googleアカウント';

CREATE TABLE users (
    user_id             BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    google_account_id   VARCHAR(255) NOT NULL REFERENCES google_accounts (google_account_id),
    generation          INTEGER NOT NULL,
    user_type           INTEGER NOT NULL,
    student_number      VARCHAR(20),
    notify_on           BOOLEAN NOT NULL,
    status              INTEGER NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL,
    suspend_reason      VARCHAR(500),
    suspended_at        TIMESTAMPTZ,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    CONSTRAINT ak_users_google_account_generation UNIQUE (google_account_id, generation),
    CONSTRAINT ck_users_user_type CHECK (user_type IN (1, 2)),            -- 1=学生 2=教職員(ADR-0026)
    CONSTRAINT ck_users_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE users IS 'ユーザー';

CREATE TABLE admins (
    admin_id            BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    google_account_id   VARCHAR(255) REFERENCES google_accounts (google_account_id),
    email               VARCHAR(255) NOT NULL,
    name                VARCHAR(100) NOT NULL,
    role                INTEGER NOT NULL,
    image_url           VARCHAR(500),
    status              INTEGER NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL,
    last_login_at       TIMESTAMPTZ,
    CONSTRAINT ak_admins_email UNIQUE (email),
    CONSTRAINT ak_admins_google_account UNIQUE (google_account_id)        -- 空(NULL)の行どうしは重複にならない
);
COMMENT ON TABLE admins IS '管理者';

CREATE TABLE auto_login_tokens (
    token               VARCHAR(255) PRIMARY KEY,
    user_id             BIGINT REFERENCES users (user_id),
    admin_id            BIGINT REFERENCES admins (admin_id),
    logged_in_at        TIMESTAMPTZ NOT NULL,
    CONSTRAINT ck_auto_login_tokens_owner CHECK (num_nonnulls(user_id, admin_id) = 1)
);
COMMENT ON TABLE auto_login_tokens IS '自動ログイントークン';
CREATE INDEX idx_auto_login_tokens_user_id ON auto_login_tokens (user_id);
CREATE INDEX idx_auto_login_tokens_admin_id ON auto_login_tokens (admin_id);

CREATE TABLE user_operation_logs (
    log_id              BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id             BIGINT REFERENCES users (user_id),
    logged_at           TIMESTAMPTZ NOT NULL,
    operation           INTEGER NOT NULL,
    detail              VARCHAR(2000)
);
COMMENT ON TABLE user_operation_logs IS 'ユーザー操作ログ';
CREATE INDEX idx_user_operation_logs_user_id ON user_operation_logs (user_id);

CREATE TABLE admin_operation_logs (
    log_id              BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    admin_id            BIGINT REFERENCES admins (admin_id),
    logged_at           TIMESTAMPTZ NOT NULL,
    operation           INTEGER NOT NULL,
    target              VARCHAR(255),
    detail              VARCHAR(2000)
);
COMMENT ON TABLE admin_operation_logs IS '管理者操作ログ';
CREATE INDEX idx_admin_operation_logs_admin_id ON admin_operation_logs (admin_id);

CREATE TABLE admin_operation_permission_requests (
    request_id          BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    requester_id        BIGINT NOT NULL REFERENCES admins (admin_id),
    operation           INTEGER NOT NULL,
    target_detail       VARCHAR(500) NOT NULL,
    reason              VARCHAR(500) NOT NULL,
    requested_at        TIMESTAMPTZ NOT NULL,
    status              INTEGER NOT NULL,
    approval_count      INTEGER NOT NULL DEFAULT 0,
    CONSTRAINT ck_admin_operation_permission_requests_approval_count CHECK (approval_count >= 0)
);
COMMENT ON TABLE admin_operation_permission_requests IS '管理操作権限申請';
CREATE INDEX idx_admin_operation_permission_requests_requester_id ON admin_operation_permission_requests (requester_id);

CREATE TABLE request_approvals (
    approver_id         BIGINT NOT NULL REFERENCES admins (admin_id),
    request_id          BIGINT NOT NULL REFERENCES admin_operation_permission_requests (request_id),
    approved            BOOLEAN NOT NULL,
    decided_at          TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (approver_id, request_id)
);
COMMENT ON TABLE request_approvals IS '申請承認記録';
CREATE INDEX idx_request_approvals_request_id ON request_approvals (request_id);

-- === プロフィール・つながり・通知 ================================================

CREATE TABLE classes (
    class_id            BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    college             VARCHAR(100) NOT NULL,
    department          VARCHAR(100) NOT NULL,
    grade               INTEGER NOT NULL,
    class_name          VARCHAR(50) NOT NULL,
    CONSTRAINT ak_classes_name UNIQUE (college, department, grade, class_name)
);
COMMENT ON TABLE classes IS '所属クラス';

CREATE TABLE profiles (
    user_id             BIGINT PRIMARY KEY REFERENCES users (user_id),
    class_id            BIGINT REFERENCES classes (class_id),
    display_name        VARCHAR(100) NOT NULL,
    circle              VARCHAR(100),
    club                VARCHAR(100),
    bio                 VARCHAR(200),
    icon_url            VARCHAR(500),
    header_url          VARCHAR(500),
    following_count     INTEGER NOT NULL DEFAULT 0,
    follower_count      INTEGER NOT NULL DEFAULT 0,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    CONSTRAINT ck_profiles_following_count CHECK (following_count >= 0),
    CONSTRAINT ck_profiles_follower_count CHECK (follower_count >= 0),
    CONSTRAINT ck_profiles_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE profiles IS 'プロフィール';
CREATE INDEX idx_profiles_class_id ON profiles (class_id);

CREATE TABLE user_notification_settings (
    target_user_id      BIGINT NOT NULL REFERENCES users (user_id),
    setter_id           BIGINT NOT NULL REFERENCES users (user_id),
    created_at          TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (target_user_id, setter_id),
    CONSTRAINT ck_user_notification_settings_not_self CHECK (setter_id <> target_user_id)
);
COMMENT ON TABLE user_notification_settings IS '相手別通知設定';
CREATE INDEX idx_user_notification_settings_setter_id ON user_notification_settings (setter_id);

CREATE TABLE notification_type_settings (
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    notification_kind   INTEGER NOT NULL,
    is_on               BOOLEAN NOT NULL,
    PRIMARY KEY (user_id, notification_kind)
);
COMMENT ON TABLE notification_type_settings IS '通知種別設定';

CREATE TABLE follows (
    followee_id         BIGINT NOT NULL REFERENCES users (user_id),
    follower_id         BIGINT NOT NULL REFERENCES users (user_id),
    followed_at         TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (followee_id, follower_id),
    CONSTRAINT ck_follows_not_self CHECK (follower_id <> followee_id)
);
COMMENT ON TABLE follows IS 'フォロー';
CREATE INDEX idx_follows_follower_id ON follows (follower_id);

CREATE TABLE search_histories (
    search_id           BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    keyword             VARCHAR(255) NOT NULL,
    searched_at         TIMESTAMPTZ NOT NULL
);
COMMENT ON TABLE search_histories IS '検索履歴';
CREATE INDEX idx_search_histories_user_id ON search_histories (user_id);

CREATE TABLE user_schedules (
    schedule_id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    title               VARCHAR(255) NOT NULL,
    category            INTEGER NOT NULL,
    starts_at           TIMESTAMPTZ NOT NULL,
    ends_at             TIMESTAMPTZ NOT NULL,
    all_day             BOOLEAN NOT NULL,
    place               VARCHAR(255),
    memo                VARCHAR(200),
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    -- 1=授業 2=課題・試験 3=イベント 4=バイト 5=プライベート 6=その他(ADR-0029)
    CONSTRAINT ck_user_schedules_category CHECK (category BETWEEN 1 AND 6),
    CONSTRAINT ck_user_schedules_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE user_schedules IS 'ユーザー予定';
CREATE INDEX idx_user_schedules_user_id ON user_schedules (user_id);

-- === ダイレクトメッセージ ========================================================

CREATE TABLE direct_message_rooms (
    direct_message_room_id  BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    member1_id          BIGINT NOT NULL REFERENCES users (user_id),
    member2_id          BIGINT NOT NULL REFERENCES users (user_id),
    created_at          TIMESTAMPTZ NOT NULL,
    last_message_at     TIMESTAMPTZ,
    CONSTRAINT ak_direct_message_rooms_members UNIQUE (member1_id, member2_id),
    -- 小さいほうの ID を member1_id に入れる。A-B と B-A の 2 部屋、自分 1 人の部屋を作れなくする
    CONSTRAINT ck_direct_message_rooms_member_order CHECK (member1_id < member2_id)
);
COMMENT ON TABLE direct_message_rooms IS 'ダイレクトメッセージルーム';
CREATE INDEX idx_direct_message_rooms_member2_id ON direct_message_rooms (member2_id);

CREATE TABLE direct_messages (
    direct_message_id   BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    direct_message_room_id  BIGINT NOT NULL REFERENCES direct_message_rooms (direct_message_room_id),
    sender_id           BIGINT NOT NULL REFERENCES users (user_id),
    body                VARCHAR(300),
    sent_at             TIMESTAMPTZ NOT NULL,
    is_read             BOOLEAN NOT NULL DEFAULT false,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    CONSTRAINT ck_direct_messages_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE direct_messages IS 'ダイレクトメッセージ';
CREATE INDEX idx_direct_messages_room_id ON direct_messages (direct_message_room_id);
CREATE INDEX idx_direct_messages_sender_id ON direct_messages (sender_id);

-- === 学内マップ ==================================================================

CREATE TABLE buildings (
    building_id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name                VARCHAR(100) NOT NULL,
    map_position        VARCHAR(100) NOT NULL,
    CONSTRAINT ak_buildings_name UNIQUE (name)
);
COMMENT ON TABLE buildings IS '建物';

CREATE TABLE floors (
    building_id         BIGINT NOT NULL REFERENCES buildings (building_id),
    floor_number        INTEGER NOT NULL,
    PRIMARY KEY (building_id, floor_number)
);
COMMENT ON TABLE floors IS '階';

CREATE TABLE facilities (
    facility_id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    building_id         BIGINT NOT NULL,
    floor_number        INTEGER NOT NULL,
    name                VARCHAR(100) NOT NULL,
    kind                INTEGER NOT NULL,
    FOREIGN KEY (building_id, floor_number) REFERENCES floors (building_id, floor_number),
    CONSTRAINT ak_facilities_floor_name UNIQUE (building_id, floor_number, name)
);
COMMENT ON TABLE facilities IS '施設';

-- === 投稿 ========================================================================

CREATE TABLE posts (
    post_id             BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    author_id           BIGINT NOT NULL REFERENCES users (user_id),
    reply_to_id         BIGINT REFERENCES posts (post_id),
    body                VARCHAR(300) NOT NULL,
    posted_at           TIMESTAMPTZ NOT NULL,
    updated_at          TIMESTAMPTZ,
    like_count          INTEGER NOT NULL DEFAULT 0,
    share_count         INTEGER NOT NULL DEFAULT 0,
    visibility          INTEGER NOT NULL,
    is_published        BOOLEAN NOT NULL,
    is_pinned           BOOLEAN NOT NULL,
    place               VARCHAR(255),
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    CONSTRAINT ck_posts_like_count CHECK (like_count >= 0),
    CONSTRAINT ck_posts_share_count CHECK (share_count >= 0),
    CONSTRAINT ck_posts_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE posts IS '投稿';
CREATE INDEX idx_posts_author_id ON posts (author_id);
CREATE INDEX idx_posts_reply_to_id ON posts (reply_to_id);

CREATE TABLE poll_options (
    post_id             BIGINT NOT NULL REFERENCES posts (post_id),
    sort_order          INTEGER NOT NULL,
    option_text         VARCHAR(30) NOT NULL,
    PRIMARY KEY (post_id, sort_order),
    CONSTRAINT ck_poll_options_sort_order CHECK (sort_order BETWEEN 1 AND 4)   -- 選択肢は 2〜4 個
);
COMMENT ON TABLE poll_options IS 'アンケート選択肢';

-- 削除フラグと削除日時の CHECK は付けていない(再投票のときの扱いが未決定: ADR-0034)
CREATE TABLE poll_votes (
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    post_id             BIGINT NOT NULL,
    sort_order          INTEGER NOT NULL,
    voted_at            TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    PRIMARY KEY (user_id, post_id, sort_order),
    FOREIGN KEY (post_id, sort_order) REFERENCES poll_options (post_id, sort_order),
    CONSTRAINT ak_poll_votes_post_user UNIQUE (post_id, user_id)
);
COMMENT ON TABLE poll_votes IS 'アンケート投票';
CREATE INDEX idx_poll_votes_option ON poll_votes (post_id, sort_order);

-- === イベント ====================================================================

CREATE TABLE events (
    event_id            BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    organizer_id        BIGINT NOT NULL REFERENCES users (user_id),
    facility_id         BIGINT NOT NULL REFERENCES facilities (facility_id),
    title               VARCHAR(255) NOT NULL,
    organizer_display_name  VARCHAR(100) NOT NULL,
    cover_image_url     VARCHAR(500),
    starts_at           TIMESTAMPTZ NOT NULL,
    ends_at             TIMESTAMPTZ NOT NULL,
    doors_open_at       TIMESTAMPTZ,
    room                VARCHAR(100),
    visibility          INTEGER NOT NULL,
    has_capacity        BOOLEAN NOT NULL,
    capacity            INTEGER,
    entry_deadline      TIMESTAMPTZ,
    description         VARCHAR(800),
    status              INTEGER NOT NULL,
    cancel_reason       VARCHAR(500),
    canceled_at         TIMESTAMPTZ,
    like_count          INTEGER NOT NULL DEFAULT 0,
    share_count         INTEGER NOT NULL DEFAULT 0,
    posted_at           TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    CONSTRAINT ck_events_status CHECK (status IN (1, 2)),                 -- 1=開催予定 2=中止(ADR-0030。番号は仮)
    CONSTRAINT ck_events_like_count CHECK (like_count >= 0),
    CONSTRAINT ck_events_share_count CHECK (share_count >= 0),
    CONSTRAINT ck_events_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE events IS 'イベント';
CREATE INDEX idx_events_organizer_id ON events (organizer_id);
CREATE INDEX idx_events_facility_id ON events (facility_id);

-- 削除フラグと削除日時の CHECK は付けていない(再参加のときの扱いが未決定: ADR-0031)
CREATE TABLE event_participations (
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    event_id            BIGINT NOT NULL REFERENCES events (event_id),
    status              INTEGER NOT NULL,
    applied_at          TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    PRIMARY KEY (user_id, event_id),
    CONSTRAINT ck_event_participations_status CHECK (status IN (1, 2))    -- 1=参加 2=取消(ADR-0014・0031。番号は仮)
);
COMMENT ON TABLE event_participations IS 'イベント参加';
CREATE INDEX idx_event_participations_event_id ON event_participations (event_id);

CREATE TABLE event_announcements (
    announcement_id     BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    event_id            BIGINT NOT NULL REFERENCES events (event_id),
    author_id           BIGINT NOT NULL REFERENCES users (user_id),
    body                VARCHAR(300) NOT NULL,
    posted_at           TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    CONSTRAINT ck_event_announcements_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE event_announcements IS 'イベントお知らせ';
CREATE INDEX idx_event_announcements_event_id ON event_announcements (event_id);
CREATE INDEX idx_event_announcements_author_id ON event_announcements (author_id);

CREATE TABLE event_questions (
    question_id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    event_id            BIGINT NOT NULL REFERENCES events (event_id),
    author_id           BIGINT NOT NULL REFERENCES users (user_id),
    reply_to_id         BIGINT REFERENCES event_questions (question_id),  -- 空なら質問、あれば回答(ADR-0023)
    body                VARCHAR(300) NOT NULL,
    posted_at           TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    CONSTRAINT ck_event_questions_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE event_questions IS 'イベント質問';
CREATE INDEX idx_event_questions_event_id ON event_questions (event_id);
CREATE INDEX idx_event_questions_author_id ON event_questions (author_id);
CREATE INDEX idx_event_questions_reply_to_id ON event_questions (reply_to_id);

-- === 投稿とイベントにまたがるもの =================================================

CREATE TABLE notifications (
    notification_id     BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    to_user_id          BIGINT NOT NULL REFERENCES users (user_id),
    post_id             BIGINT REFERENCES posts (post_id),
    event_id            BIGINT REFERENCES events (event_id),
    kind                INTEGER NOT NULL,
    detail              VARCHAR(500) NOT NULL,
    is_read             BOOLEAN NOT NULL DEFAULT false,
    created_at          TIMESTAMPTZ NOT NULL,
    -- 両方は入らない。どちらも空はよい(フォローの通知は投稿もイベントも指さない)
    CONSTRAINT ck_notifications_target CHECK (num_nonnulls(post_id, event_id) <= 1)
);
COMMENT ON TABLE notifications IS '通知';
CREATE INDEX idx_notifications_to_user_id ON notifications (to_user_id);
CREATE INDEX idx_notifications_post_id ON notifications (post_id);
CREATE INDEX idx_notifications_event_id ON notifications (event_id);

CREATE TABLE media_files (
    file_id             BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    post_id             BIGINT REFERENCES posts (post_id),
    direct_message_id   BIGINT REFERENCES direct_messages (direct_message_id),
    file_url            VARCHAR(500) NOT NULL,
    sort_order          INTEGER NOT NULL,
    -- 表示順の入れ替え(UPDATE)が途中の重複で落ちないように DEFERRABLE(文の終わりに検査)。
    -- DEFERRABLE な重複禁止は ON CONFLICT の対象にできない。入れ直すときは DELETE してから INSERT する
    CONSTRAINT ak_media_files_post_order UNIQUE (post_id, sort_order) DEFERRABLE INITIALLY IMMEDIATE,
    CONSTRAINT ak_media_files_direct_message_order UNIQUE (direct_message_id, sort_order) DEFERRABLE INITIALLY IMMEDIATE,
    CONSTRAINT ck_media_files_owner CHECK (num_nonnulls(post_id, direct_message_id) = 1)
);
COMMENT ON TABLE media_files IS '写真・動画';

-- 取り消しは物理削除(ADR-0009)。削除フラグは持たない
CREATE TABLE likes (
    like_id             BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    post_id             BIGINT REFERENCES posts (post_id),
    event_id            BIGINT REFERENCES events (event_id),
    liked_at            TIMESTAMPTZ NOT NULL,
    CONSTRAINT ak_likes_user_post UNIQUE (user_id, post_id),
    CONSTRAINT ak_likes_user_event UNIQUE (user_id, event_id),
    CONSTRAINT ck_likes_target CHECK (num_nonnulls(post_id, event_id) = 1)
);
COMMENT ON TABLE likes IS 'いいね';
CREATE INDEX idx_likes_post_id ON likes (post_id);
CREATE INDEX idx_likes_event_id ON likes (event_id);

CREATE TABLE shares (
    share_id            BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    post_id             BIGINT REFERENCES posts (post_id),
    event_id            BIGINT REFERENCES events (event_id),
    shared_at           TIMESTAMPTZ NOT NULL,
    CONSTRAINT ak_shares_user_post UNIQUE (user_id, post_id),
    CONSTRAINT ak_shares_user_event UNIQUE (user_id, event_id),
    CONSTRAINT ck_shares_target CHECK (num_nonnulls(post_id, event_id) = 1)
);
COMMENT ON TABLE shares IS '共有';
CREATE INDEX idx_shares_post_id ON shares (post_id);
CREATE INDEX idx_shares_event_id ON shares (event_id);

-- === 通報(reports が親、対象ごとのサブタイプが 4 つ。主キーは親と同じ) ============

CREATE TABLE reports (
    report_id           BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    reporter_id         BIGINT NOT NULL REFERENCES users (user_id),
    reason              INTEGER NOT NULL,
    detail              VARCHAR(500),
    reported_at         TIMESTAMPTZ NOT NULL,
    status              INTEGER NOT NULL,
    action_detail       VARCHAR(500)
);
COMMENT ON TABLE reports IS '通報';
CREATE INDEX idx_reports_reporter_id ON reports (reporter_id);

CREATE TABLE post_reports (
    report_id           BIGINT PRIMARY KEY REFERENCES reports (report_id),
    post_id             BIGINT NOT NULL REFERENCES posts (post_id)
);
COMMENT ON TABLE post_reports IS '投稿通報';
CREATE INDEX idx_post_reports_post_id ON post_reports (post_id);

CREATE TABLE event_reports (
    report_id           BIGINT PRIMARY KEY REFERENCES reports (report_id),
    event_id            BIGINT NOT NULL REFERENCES events (event_id)
);
COMMENT ON TABLE event_reports IS 'イベント通報';
CREATE INDEX idx_event_reports_event_id ON event_reports (event_id);

CREATE TABLE user_reports (
    report_id           BIGINT PRIMARY KEY REFERENCES reports (report_id),
    reported_user_id    BIGINT NOT NULL REFERENCES users (user_id)
);
COMMENT ON TABLE user_reports IS 'ユーザー通報';
CREATE INDEX idx_user_reports_reported_user_id ON user_reports (reported_user_id);

CREATE TABLE question_reports (
    report_id           BIGINT PRIMARY KEY REFERENCES reports (report_id),
    question_id         BIGINT NOT NULL REFERENCES event_questions (question_id)
);
COMMENT ON TABLE question_reports IS '質問通報';
CREATE INDEX idx_question_reports_question_id ON question_reports (question_id);

-- === 施設の利用と混雑 ============================================================

CREATE TABLE facility_use_plans (
    use_plan_id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    author_id           BIGINT NOT NULL REFERENCES users (user_id),
    facility_id         BIGINT NOT NULL REFERENCES facilities (facility_id),
    room                VARCHAR(100),
    use_date            DATE NOT NULL,
    use_time            VARCHAR(50) NOT NULL,
    comment             VARCHAR(50),
    posted_at           TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    CONSTRAINT ck_facility_use_plans_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE facility_use_plans IS '施設利用予定';
CREATE INDEX idx_facility_use_plans_author_id ON facility_use_plans (author_id);
CREATE INDEX idx_facility_use_plans_facility_id ON facility_use_plans (facility_id);

-- ユーザーと施設で 1 行を上書きする(ADR-0012)
CREATE TABLE congestion_statuses (
    facility_id         BIGINT NOT NULL REFERENCES facilities (facility_id),
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    level               INTEGER NOT NULL,
    selected_at         TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    PRIMARY KEY (facility_id, user_id),
    CONSTRAINT ck_congestion_statuses_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE congestion_statuses IS '混雑度状況';
CREATE INDEX idx_congestion_statuses_user_id ON congestion_statuses (user_id);

-- === 行レベルセキュリティ(RLS) ===================================================
-- 全表で有効にし、ポリシーは置かない(ADR-0036)。Supabase は public の表を Data API に出すので、
-- こうしておくと URL と公開用の鍵だけでは 1 行も読み書きできない。
-- backend は表の持ち主として直接つなぐので、RLS の影響を受けない(FORCE は付けない)。
-- 表を足すときは、同じマイグレーションの中でその表にもこの 1 行を書く(scripts/lint-repo.sh が見る)。
ALTER TABLE google_accounts ENABLE ROW LEVEL SECURITY;
ALTER TABLE users ENABLE ROW LEVEL SECURITY;
ALTER TABLE admins ENABLE ROW LEVEL SECURITY;
ALTER TABLE auto_login_tokens ENABLE ROW LEVEL SECURITY;
ALTER TABLE user_operation_logs ENABLE ROW LEVEL SECURITY;
ALTER TABLE admin_operation_logs ENABLE ROW LEVEL SECURITY;
ALTER TABLE admin_operation_permission_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE request_approvals ENABLE ROW LEVEL SECURITY;
ALTER TABLE classes ENABLE ROW LEVEL SECURITY;
ALTER TABLE profiles ENABLE ROW LEVEL SECURITY;
ALTER TABLE user_notification_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE notification_type_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE follows ENABLE ROW LEVEL SECURITY;
ALTER TABLE search_histories ENABLE ROW LEVEL SECURITY;
ALTER TABLE user_schedules ENABLE ROW LEVEL SECURITY;
ALTER TABLE direct_message_rooms ENABLE ROW LEVEL SECURITY;
ALTER TABLE direct_messages ENABLE ROW LEVEL SECURITY;
ALTER TABLE buildings ENABLE ROW LEVEL SECURITY;
ALTER TABLE floors ENABLE ROW LEVEL SECURITY;
ALTER TABLE facilities ENABLE ROW LEVEL SECURITY;
ALTER TABLE posts ENABLE ROW LEVEL SECURITY;
ALTER TABLE poll_options ENABLE ROW LEVEL SECURITY;
ALTER TABLE poll_votes ENABLE ROW LEVEL SECURITY;
ALTER TABLE events ENABLE ROW LEVEL SECURITY;
ALTER TABLE event_participations ENABLE ROW LEVEL SECURITY;
ALTER TABLE event_announcements ENABLE ROW LEVEL SECURITY;
ALTER TABLE event_questions ENABLE ROW LEVEL SECURITY;
ALTER TABLE notifications ENABLE ROW LEVEL SECURITY;
ALTER TABLE media_files ENABLE ROW LEVEL SECURITY;
ALTER TABLE likes ENABLE ROW LEVEL SECURITY;
ALTER TABLE shares ENABLE ROW LEVEL SECURITY;
ALTER TABLE reports ENABLE ROW LEVEL SECURITY;
ALTER TABLE post_reports ENABLE ROW LEVEL SECURITY;
ALTER TABLE event_reports ENABLE ROW LEVEL SECURITY;
ALTER TABLE user_reports ENABLE ROW LEVEL SECURITY;
ALTER TABLE question_reports ENABLE ROW LEVEL SECURITY;
ALTER TABLE facility_use_plans ENABLE ROW LEVEL SECURITY;
ALTER TABLE congestion_statuses ENABLE ROW LEVEL SECURITY;
```

## 0002_notification_actor_and_direct_message_reports.sql

```sql
-- 通知に「起こした人」を足し(ADR-0039)、ダイレクトメッセージ通報の表を足す(ADR-0037)。

-- 起こした人がいない通知(前日のお知らせなど)があるので NULL 可
ALTER TABLE notifications ADD COLUMN actor_user_id BIGINT REFERENCES users (user_id);
CREATE INDEX idx_notifications_actor_user_id ON notifications (actor_user_id);

CREATE TABLE direct_message_reports (
    report_id           BIGINT PRIMARY KEY REFERENCES reports (report_id),
    direct_message_id   BIGINT NOT NULL REFERENCES direct_messages (direct_message_id)
);
COMMENT ON TABLE direct_message_reports IS 'ダイレクトメッセージ通報';
CREATE INDEX idx_direct_message_reports_direct_message_id ON direct_message_reports (direct_message_id);

ALTER TABLE direct_message_reports ENABLE ROW LEVEL SECURITY;
```

## 0003_events_capacity_check.sql

```sql
-- 人数制限と定員を矛盾させない: 人数制限ありなら定員が入り、なしなら空。定員は 1 以上(ER 図の「行の制約」「値の制約」)。
ALTER TABLE events ADD CONSTRAINT ck_events_capacity CHECK (has_capacity = (capacity IS NOT NULL));
ALTER TABLE events ADD CONSTRAINT ck_events_capacity_min CHECK (capacity >= 1);
```

## 0004_departments_and_use_plan_period.sql

```sql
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
```

## 0005_operation_logs_owner_not_null.sql

```sql
-- 操作ログは必ず、誰かの操作として残す(詳細クラス図の多重度 1)。
ALTER TABLE user_operation_logs ALTER COLUMN user_id SET NOT NULL;
ALTER TABLE admin_operation_logs ALTER COLUMN admin_id SET NOT NULL;
```

## 0006_facility_select_and_media_kind.sql

```sql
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
```

## 0007_event_venue_type.sql

```sql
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
```

## 0008_token_hash_and_request_target.sql

```sql
-- 自動ログイントークンを期限つきのハッシュにし、権限申請に対象管理者ID を足す(ADR-0042、Issue #34)。

-- 自動ログイントークン: トークンそのものはもう持たない。今ある行はハッシュに置き換えられないので消す(もう一度ログインしてもらう)
DELETE FROM auto_login_tokens;
ALTER TABLE auto_login_tokens DROP COLUMN token;
-- SHA-256 のハッシュ(16 進 64 文字)
ALTER TABLE auto_login_tokens ADD COLUMN token_hash CHAR(64) PRIMARY KEY;
-- 有効期限: ログインから 30 日。延長しない
ALTER TABLE auto_login_tokens ADD COLUMN expires_at TIMESTAMPTZ NOT NULL;
ALTER TABLE auto_login_tokens ADD CONSTRAINT ck_auto_login_tokens_hash CHECK (token_hash ~ '^[0-9a-f]{64}$');
ALTER TABLE auto_login_tokens ADD CONSTRAINT ck_auto_login_tokens_expiry CHECK (expires_at > logged_in_at);

-- 管理操作権限申請: 停止の申請で停止する管理者。作成の申請ではまだいないので空。
-- 「停止なら必ず入る」は操作種別の番号(#34)が決まってから CHECK にする。それまでは ctl で確かめる
ALTER TABLE admin_operation_permission_requests ADD COLUMN target_admin_id BIGINT REFERENCES admins (admin_id);
CREATE INDEX idx_admin_operation_permission_requests_target_admin_id ON admin_operation_permission_requests (target_admin_id);
```

## 0009_code_values.sql

```sql
-- 状態・種類などの番号の意味を決め、その番号しか入らないようにする(Issue #34 の⑤、er-diagram.md「値の制約」)。
-- 公開範囲(posts・events の visibility)と通報理由(reports.reason)は、まだ決めていないので付けない。
-- 操作ログの操作種別は数が多いので、DB では縛らず、実装で一覧を持つ。
-- イベントの状態とイベント参加の状態(0001 で「番号は仮」とした CHECK)は、その番号のまま確定した。

ALTER TABLE users ADD CONSTRAINT ck_users_status CHECK (status IN (1, 2));                    -- 1=利用中 2=利用停止中(削除は削除フラグ)
ALTER TABLE admins ADD CONSTRAINT ck_admins_status CHECK (status IN (1, 2));                  -- 1=利用中 2=停止中
ALTER TABLE admins ADD CONSTRAINT ck_admins_role CHECK (role IN (1, 2));                      -- 1=全権限 2=閲覧のみ
ALTER TABLE admin_operation_permission_requests
    ADD CONSTRAINT ck_admin_operation_permission_requests_operation CHECK (operation IN (1, 2)); -- 1=管理者アカウント作成 2=管理者アカウント停止
ALTER TABLE admin_operation_permission_requests
    ADD CONSTRAINT ck_admin_operation_permission_requests_status CHECK (status IN (1, 2));      -- 1=承認待ち 2=実行済み
-- 停止の申請なら停止する管理者が入り、作成の申請なら空(ADR-0042)
ALTER TABLE admin_operation_permission_requests
    ADD CONSTRAINT ck_admin_operation_permission_requests_target CHECK ((operation = 2) = (target_admin_id IS NOT NULL));
-- 通知の種類: 1〜9 は設定のスイッチと同じ(product-specs/通知.md)。10〜12 は常に届く通知で、スイッチは無い
ALTER TABLE notification_type_settings
    ADD CONSTRAINT ck_notification_type_settings_kind CHECK (notification_kind BETWEEN 1 AND 9);
ALTER TABLE notifications ADD CONSTRAINT ck_notifications_kind CHECK (kind BETWEEN 1 AND 12);
ALTER TABLE reports ADD CONSTRAINT ck_reports_status CHECK (status IN (1, 2));                -- 1=未対応 2=対応済み
ALTER TABLE congestion_statuses ADD CONSTRAINT ck_congestion_statuses_level CHECK (level IN (1, 2, 3)); -- 1=空いている 2=やや混雑 3=混雑
ALTER TABLE facilities ADD CONSTRAINT ck_facilities_kind CHECK (kind IN (1, 2));              -- 1=利用予定を書く場所(部屋・屋外) 2=共有施設(混雑度を選ぶ)
```

## 0010_visibility_targets.sql

```sql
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
CREATE INDEX idx_visibility_targets_department_id ON visibility_targets (department_id);
ALTER TABLE visibility_targets ENABLE ROW LEVEL SECURITY;
```

## 0011_time_order_and_search_history_key.sql

```sql
-- ER 図のチェック(2026-12-10)で見つけた、仕様では決まっているのに DB で守っていなかった決まりを足す。
-- あわせて、検索履歴の主キーを ユーザーID + キーワード にする(ADR-0044)。

-- イベント: 終了は開始より後。開場時刻と申込締切は開始より前(product-specs/イベント.md)
ALTER TABLE events ADD CONSTRAINT ck_events_time_order CHECK (
    ends_at > starts_at
    AND (doors_open_at IS NULL OR doors_open_at < starts_at)
    AND (entry_deadline IS NULL OR entry_deadline < starts_at)
);
-- イベント: 中止(2)なら中止理由と中止日時が入り、開催予定(1)なら空(中止理由は必須: product-specs/イベント.md)
ALTER TABLE events ADD CONSTRAINT ck_events_cancel CHECK (
    (status = 2) = (cancel_reason IS NOT NULL) AND (status = 2) = (canceled_at IS NOT NULL)
);
-- 施設利用予定: 終了は開始より後(同じ時刻は許さない)
ALTER TABLE facility_use_plans ADD CONSTRAINT ck_facility_use_plans_time_order CHECK (ends_at > starts_at);
-- ユーザー予定: 終了は開始より後。終日の予定は時刻を入れない(sd12)ので、1 日だけの終日予定は開始と終了が同じでよい
ALTER TABLE user_schedules ADD CONSTRAINT ck_user_schedules_time_order CHECK (ends_at > starts_at OR (all_day AND ends_at = starts_at));
-- ユーザー: 停止中(2)なら停止理由と停止日時が入り、利用中(1)なら空(停止を解いたら消す。履歴は管理者操作ログに残る)
ALTER TABLE users ADD CONSTRAINT ck_users_suspend CHECK (
    (status = 2) = (suspend_reason IS NOT NULL) AND (status = 2) = (suspended_at IS NOT NULL)
);

-- 検索履歴: 同じ言葉で検索し直したら、検索日時だけを上書きする(行を増やさない。ADR-0044)
DELETE FROM search_histories a USING search_histories b
    WHERE a.user_id = b.user_id AND a.keyword = b.keyword
      AND (a.searched_at, a.search_id) < (b.searched_at, b.search_id);
ALTER TABLE search_histories DROP CONSTRAINT search_histories_pkey;
ALTER TABLE search_histories DROP COLUMN search_id;
ALTER TABLE search_histories ADD PRIMARY KEY (user_id, keyword);
DROP INDEX idx_search_histories_user_id;   -- 主キーの索引(先頭が user_id)で足りる
-- 言葉は前後の空白を取り除いてから保存し、空は保存しない(product-specs/検索.md)。ctl の取り忘れを DB でも止める
ALTER TABLE search_histories ADD CONSTRAINT ck_search_histories_keyword CHECK (keyword = btrim(keyword) AND keyword <> '');
```

## 0012_search_keyword_fullwidth_space.sql

```sql
-- 検索履歴の言葉は、前後の全角スペースも取り除いてから保存する(日本語入力では全角スペースが入りやすい。product-specs/検索.md)。
-- 0011 の CHECK は半角スペースだけを見ていたので、全角スペースも見るものに差し替える。
ALTER TABLE search_histories DROP CONSTRAINT ck_search_histories_keyword;
ALTER TABLE search_histories ADD CONSTRAINT ck_search_histories_keyword CHECK (keyword = btrim(keyword, ' 　') AND keyword <> '');
```

## 0013_split_exclusive_fk_tables.sql

```sql
-- 「投稿かイベントのどちらか片方」「投稿か DM のどちらか片方」を指す表を、親ごとに分ける(ADR-0047)。
-- 分けた表は、親のキーを使った複合キーにする(いいねID・共有ID・公開先ID・ファイルID はなくなる)。
-- 「どちらか片方」の CHECK と、空の列を含む重複禁止は要らなくなる。
-- 今の行は分けた表に写してから、元の表を消す(まだ業務データは無いが、念のため)。

-- いいね(取り消しは物理削除、アカウント削除は論理削除: ADR-0009)
CREATE TABLE post_likes (
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    post_id             BIGINT NOT NULL REFERENCES posts (post_id),
    liked_at            TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    PRIMARY KEY (user_id, post_id),
    CONSTRAINT ck_post_likes_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE post_likes IS '投稿いいね';
CREATE INDEX idx_post_likes_post_id ON post_likes (post_id);

CREATE TABLE event_likes (
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    event_id            BIGINT NOT NULL REFERENCES events (event_id),
    liked_at            TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    PRIMARY KEY (user_id, event_id),
    CONSTRAINT ck_event_likes_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE event_likes IS 'イベントいいね';
CREATE INDEX idx_event_likes_event_id ON event_likes (event_id);

-- 共有
CREATE TABLE post_shares (
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    post_id             BIGINT NOT NULL REFERENCES posts (post_id),
    shared_at           TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    PRIMARY KEY (user_id, post_id),
    CONSTRAINT ck_post_shares_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE post_shares IS '投稿共有';
CREATE INDEX idx_post_shares_post_id ON post_shares (post_id);

CREATE TABLE event_shares (
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    event_id            BIGINT NOT NULL REFERENCES events (event_id),
    shared_at           TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    PRIMARY KEY (user_id, event_id),
    CONSTRAINT ck_event_shares_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE event_shares IS 'イベント共有';
CREATE INDEX idx_event_shares_event_id ON event_shares (event_id);

-- 公開先(公開範囲が「選んだ学科だけ」のときに見られる学科。product-specs/アカウントと設定.md)
CREATE TABLE post_visibility_targets (
    post_id             BIGINT NOT NULL REFERENCES posts (post_id),
    department_id       BIGINT NOT NULL REFERENCES departments (department_id),
    PRIMARY KEY (post_id, department_id)
);
COMMENT ON TABLE post_visibility_targets IS '投稿公開先';
CREATE INDEX idx_post_visibility_targets_department_id ON post_visibility_targets (department_id);

CREATE TABLE event_visibility_targets (
    event_id            BIGINT NOT NULL REFERENCES events (event_id),
    department_id       BIGINT NOT NULL REFERENCES departments (department_id),
    PRIMARY KEY (event_id, department_id)
);
COMMENT ON TABLE event_visibility_targets IS 'イベント公開先';
CREATE INDEX idx_event_visibility_targets_department_id ON event_visibility_targets (department_id);

-- 写真・動画(写真 4 枚まで か 動画 1 つ。混ぜないことは行をまたぐので ctl で確かめる: product-specs/投稿とDM.md)
-- 表示順の入れ替え(UPDATE)が途中の重複で落ちないように、主キーは DEFERRABLE(文の終わりに検査)。
-- DEFERRABLE な主キーは ON CONFLICT の対象にできない。入れ直すときは DELETE してから INSERT する
CREATE TABLE post_media_files (
    post_id             BIGINT NOT NULL REFERENCES posts (post_id),
    sort_order          INTEGER NOT NULL,
    kind                INTEGER NOT NULL,
    file_url            VARCHAR(500) NOT NULL,
    CONSTRAINT post_media_files_pkey PRIMARY KEY (post_id, sort_order) DEFERRABLE INITIALLY IMMEDIATE,
    CONSTRAINT ck_post_media_files_kind CHECK (kind IN (1, 2)),                                   -- 1=写真 2=動画
    CONSTRAINT ck_post_media_files_sort_order CHECK (sort_order BETWEEN 1 AND CASE kind WHEN 2 THEN 1 ELSE 4 END)
);
COMMENT ON TABLE post_media_files IS '投稿の写真・動画';

CREATE TABLE direct_message_media_files (
    direct_message_id   BIGINT NOT NULL REFERENCES direct_messages (direct_message_id),
    sort_order          INTEGER NOT NULL,
    kind                INTEGER NOT NULL,
    file_url            VARCHAR(500) NOT NULL,
    CONSTRAINT direct_message_media_files_pkey PRIMARY KEY (direct_message_id, sort_order) DEFERRABLE INITIALLY IMMEDIATE,
    CONSTRAINT ck_direct_message_media_files_kind CHECK (kind IN (1, 2)),                         -- 1=写真 2=動画
    CONSTRAINT ck_direct_message_media_files_sort_order CHECK (sort_order BETWEEN 1 AND CASE kind WHEN 2 THEN 1 ELSE 4 END)
);
COMMENT ON TABLE direct_message_media_files IS 'ダイレクトメッセージの写真・動画';

-- 今の行を写す
INSERT INTO post_likes SELECT user_id, post_id, liked_at, is_deleted, deleted_at FROM likes WHERE post_id IS NOT NULL;
INSERT INTO event_likes SELECT user_id, event_id, liked_at, is_deleted, deleted_at FROM likes WHERE event_id IS NOT NULL;
INSERT INTO post_shares SELECT user_id, post_id, shared_at, is_deleted, deleted_at FROM shares WHERE post_id IS NOT NULL;
INSERT INTO event_shares SELECT user_id, event_id, shared_at, is_deleted, deleted_at FROM shares WHERE event_id IS NOT NULL;
INSERT INTO post_visibility_targets SELECT post_id, department_id FROM visibility_targets WHERE post_id IS NOT NULL;
INSERT INTO event_visibility_targets SELECT event_id, department_id FROM visibility_targets WHERE event_id IS NOT NULL;
INSERT INTO post_media_files SELECT post_id, sort_order, kind, file_url FROM media_files WHERE post_id IS NOT NULL;
INSERT INTO direct_message_media_files SELECT direct_message_id, sort_order, kind, file_url FROM media_files WHERE direct_message_id IS NOT NULL;

DROP TABLE likes;
DROP TABLE shares;
DROP TABLE visibility_targets;
DROP TABLE media_files;

-- 足した表は RLS を有効にする(ポリシーなし: ADR-0036)
ALTER TABLE post_likes ENABLE ROW LEVEL SECURITY;
ALTER TABLE event_likes ENABLE ROW LEVEL SECURITY;
ALTER TABLE post_shares ENABLE ROW LEVEL SECURITY;
ALTER TABLE event_shares ENABLE ROW LEVEL SECURITY;
ALTER TABLE post_visibility_targets ENABLE ROW LEVEL SECURITY;
ALTER TABLE event_visibility_targets ENABLE ROW LEVEL SECURITY;
ALTER TABLE post_media_files ENABLE ROW LEVEL SECURITY;
ALTER TABLE direct_message_media_files ENABLE ROW LEVEL SECURITY;
```

## 0014_rename_columns_to_logical_names.sql

```sql
-- 物理名(列名)を論理名に合わせる(ADR-0048)。意味が違う列には表の名前を付ける。
-- 表をつないで読んだ(JOIN した)ときに、結果の列名がぶつからないようにするため。
-- RENAME COLUMN なので、行・制約・索引・外部キーはそのまま残る(CHECK の式や索引の列は新しい名前に付け替わる)。
-- 制約と索引の名前(ak_buildings_name・ck_reports_status など)は変えない(名前は「表 + 意味」で付けてあり、列名と一致する必要はない)。
-- 変えない列(どの表でも意味が同じもの): is_deleted・deleted_at・posted_at・starts_at・ends_at・like_count・share_count・visibility・
--   created_at・is_read・logged_at・operation(操作ログ)・liked_at・shared_at・file_url

ALTER TABLE admins RENAME COLUMN name TO admin_name;
ALTER TABLE departments RENAME COLUMN name TO department_name;
ALTER TABLE buildings RENAME COLUMN name TO building_name;
ALTER TABLE facilities RENAME COLUMN name TO facility_name;
ALTER TABLE events RENAME COLUMN title TO event_title;
ALTER TABLE user_schedules RENAME COLUMN title TO schedule_title;
ALTER TABLE users RENAME COLUMN status TO user_status;
ALTER TABLE admins RENAME COLUMN status TO admin_status;
ALTER TABLE admin_operation_permission_requests RENAME COLUMN status TO request_status;
ALTER TABLE reports RENAME COLUMN status TO report_status;
ALTER TABLE events RENAME COLUMN status TO event_status;
ALTER TABLE event_participations RENAME COLUMN status TO participation_status;
ALTER TABLE notifications RENAME COLUMN kind TO notification_kind;
ALTER TABLE facilities RENAME COLUMN kind TO facility_kind;
ALTER TABLE post_media_files RENAME COLUMN kind TO file_kind;
ALTER TABLE direct_message_media_files RENAME COLUMN kind TO file_kind;
ALTER TABLE user_operation_logs RENAME COLUMN detail TO operation_detail;
ALTER TABLE admin_operation_logs RENAME COLUMN detail TO operation_detail;
ALTER TABLE notifications RENAME COLUMN detail TO notification_detail;
ALTER TABLE reports RENAME COLUMN detail TO report_detail;
ALTER TABLE direct_messages RENAME COLUMN body TO message_body;
ALTER TABLE posts RENAME COLUMN body TO post_body;
ALTER TABLE event_announcements RENAME COLUMN body TO announcement_body;
ALTER TABLE event_questions RENAME COLUMN body TO question_body;
ALTER TABLE google_accounts RENAME COLUMN email TO google_email;
ALTER TABLE admins RENAME COLUMN email TO admin_email;
ALTER TABLE admin_operation_permission_requests RENAME COLUMN operation TO requested_operation;
ALTER TABLE user_schedules RENAME COLUMN place TO schedule_place;
ALTER TABLE posts RENAME COLUMN place TO post_place;
ALTER TABLE events RENAME COLUMN place TO event_place;
ALTER TABLE admin_operation_permission_requests RENAME COLUMN reason TO request_reason;
ALTER TABLE reports RENAME COLUMN reason TO report_reason;
```

## 0015_drop_admin_role.sql

```sql
-- 管理者の権限(1=全権限、2=閲覧のみ)をなくす(ADR-0049)。
-- 管理者に上下は無い。管理者の追加・停止は、管理操作権限申請(ほかの管理者 2 名の承認)で守る。
-- 権限で止める画面・処理がどこにも無く、値を入れても何も変わらない列だった。
ALTER TABLE admins DROP CONSTRAINT ck_admins_role;
ALTER TABLE admins DROP COLUMN role;
```

## 0016_move_user_suspension_to_google_accounts.sql

```sql
-- ユーザーの利用停止を、ユーザー(世代)から Googleアカウント(人)に移す(ADR-0050)。
-- 停止は管理者が人に下す処分なので、アカウントを削除して作り直しても(次の世代になっても)続くようにする。
-- 削除(削除フラグ・削除日時)は本人がその世代を終わらせることなので、ユーザーに残す。
-- 列の名前は ユーザー状態(user_status)のまま。Googleアカウント は管理者とも共有するが、これは「ユーザーとしての」状態で、
-- 管理者としての状態は 管理者.管理者状態(admin_status)に別に持つ。
-- 既定値 1(利用中)を置く: 新規登録(sd02)の「Googleアカウントを登録する(GoogleアカウントID・メールアドレス)」は状態を渡さない。

ALTER TABLE google_accounts
    ADD COLUMN user_status    INTEGER NOT NULL DEFAULT 1,
    ADD COLUMN suspend_reason VARCHAR(500),
    ADD COLUMN suspended_at   TIMESTAMPTZ;

-- 今の停止を写す: どれかの世代が停止中なら、その Googleアカウント を停止中にする(停止日時がいちばん新しい世代の理由と日時を使う)
-- 2 世代とも停止中の人は、古いほうの停止理由と停止日時がここで消える。いつ誰が止めたかは管理者操作ログに残るので、それでよい
UPDATE google_accounts g
   SET user_status = 2, suspend_reason = u.suspend_reason, suspended_at = u.suspended_at
  FROM (SELECT DISTINCT ON (google_account_id) google_account_id, suspend_reason, suspended_at
          FROM users
         WHERE user_status = 2
         ORDER BY google_account_id, suspended_at DESC) u
 WHERE g.google_account_id = u.google_account_id;

-- 1=利用中 2=利用停止中。停止中なら停止理由と停止日時が入り、利用中なら空(0009・0011 で users に付けていた制約を移す)
ALTER TABLE google_accounts ADD CONSTRAINT ck_google_accounts_user_status CHECK (user_status IN (1, 2));
ALTER TABLE google_accounts ADD CONSTRAINT ck_google_accounts_suspend CHECK (
    (user_status = 2) = (suspend_reason IS NOT NULL) AND (user_status = 2) = (suspended_at IS NOT NULL)
);

ALTER TABLE users DROP CONSTRAINT ck_users_suspend;
ALTER TABLE users DROP CONSTRAINT ck_users_status;
ALTER TABLE users
    DROP COLUMN user_status,
    DROP COLUMN suspend_reason,
    DROP COLUMN suspended_at;
```

## 0017_admin_operation_log_target_id.sql

```sql
-- 管理者操作ログの 対象 を、文字(target VARCHAR、空でもよい)から 対象ID(target_id、空は不可)に変える(ADR-0051)。
-- 操作種別ごとに、どの表の ID を入れるかは docs/design-docs/admin-operation-log-targets.md(種別 1〜13)。
-- 種別で対象の表が決まるので、対象の種類は持たない。ログは対象が消えても残すので、外部キーは付けない。
-- ID の列はどれも BIGINT なので、対象ID も BIGINT にする(ER 図では INT と書く)。
-- 管理者操作ログを書く処理はまだ無く、行は無い。行があると NOT NULL の列を足せずに失敗する(文字の対象から ID は作れないので、それでよい)。
ALTER TABLE admin_operation_logs DROP COLUMN target;
ALTER TABLE admin_operation_logs ADD COLUMN target_id BIGINT NOT NULL;

-- 管理者操作種別は 1〜13(0009 では「数が多いので DB では縛らない」としていたが、一覧が決まったので縛る)
ALTER TABLE admin_operation_logs ADD CONSTRAINT ck_admin_operation_logs_operation CHECK (operation BETWEEN 1 AND 13);
```

## 0018_drop_redundant_columns.sql

```sql
-- ほかの列や行から分かる列・入力も使い道も無い列を消し、アンケート投票の主キーと下書きの列名を直す(ADR-0052)。

-- プロフィール: サークル・部活は入力する画面が無く、絞り込みにも使わない。書きたい人は自己紹介に書く
-- 削除フラグ・削除日時は ユーザー と必ず同じになる(アカウント削除のときに両方に付けていた)。ユーザー のほうを見る
ALTER TABLE profiles DROP CONSTRAINT ck_profiles_deleted;
ALTER TABLE profiles
    DROP COLUMN circle,
    DROP COLUMN club,
    DROP COLUMN is_deleted,
    DROP COLUMN deleted_at;

-- 通知種別設定: 行があればオフ、無ければオン(ADR-0019)。オンの行が残っていると、列を消したあとオフと読まれるので先に消す
DELETE FROM notification_type_settings WHERE is_on;
ALTER TABLE notification_type_settings DROP COLUMN is_on;
COMMENT ON TABLE notification_type_settings IS '通知種別設定(行がある種別はオフ)';

-- 管理操作権限申請: 承認数は 申請承認記録 の行を数える
ALTER TABLE admin_operation_permission_requests DROP CONSTRAINT ck_admin_operation_permission_requests_approval_count;
ALTER TABLE admin_operation_permission_requests DROP COLUMN approval_count;

-- 投稿: 公開フラグ(真=公開)を 下書きフラグ(真=下書き)に変える。真偽の意味が逆になるので、今の値を反転する
ALTER TABLE posts RENAME COLUMN is_published TO is_draft;
UPDATE posts SET is_draft = NOT is_draft;

-- アンケート投票: 1 人 1 票なので、主キーを ユーザーID + 投稿ID にする。重複禁止(ak_poll_votes_post_user)は主キーが兼ねる
-- 選択肢表示順は、アンケート選択肢を指すふつうの外部キーとして残す
ALTER TABLE poll_votes DROP CONSTRAINT poll_votes_pkey;
ALTER TABLE poll_votes ADD CONSTRAINT poll_votes_pkey PRIMARY KEY (user_id, post_id);
ALTER TABLE poll_votes DROP CONSTRAINT ak_poll_votes_post_user;
```

## 0019_report_reason_codes.sql

```sql
-- 通報理由の番号を決めて CHECK を付ける(product-specs/通報.md。0009 では未定だったので付けていなかった)。
ALTER TABLE reports ADD CONSTRAINT ck_reports_reason CHECK (report_reason BETWEEN 1 AND 7);
-- 1=嫌がらせ・誹謗中傷 2=個人情報の晒し 3=不適切な表現 4=性的なコンテンツ 5=なりすまし 6=スパム 7=その他

-- その他 なら詳細が必須(sd06)。空白・改行・タブだけも不可
ALTER TABLE reports ADD CONSTRAINT ck_reports_other_detail CHECK (
    report_reason <> 7 OR btrim(COALESCE(report_detail, ''), E' 　\t\r\n') <> ''
);
```

## 0020_event_participation_deleted_check.sql

```sql
-- イベント参加の削除フラグと削除日時をそろえる(ほかの表と同じ形。ADR-0034)。
-- 再参加のときの扱いが未決定だったので付けていなかった。再参加では削除フラグを外し、削除日時を空にすると決めた(product-specs/イベント.md)。
ALTER TABLE event_participations ADD CONSTRAINT ck_event_participations_deleted CHECK (is_deleted = (deleted_at IS NOT NULL));
```

## 0021_google_accounts_own_id.sql

```sql
-- Googleアカウント の主キーを、Google の sub から自前の番号(自動採番)に変える(ADR-0087)。
--   google_sub        = Google識別子(ID トークンの sub)。今まで google_account_id に入っていた値。重複禁止
--   google_account_id = GoogleアカウントID。BIGINT の自動採番(ほかの表の ID と同じ形)
-- これを指す ユーザー・管理者 の google_account_id も BIGINT に変える。今ある行は、sub を手がかりに番号へ置き換える。
-- 列の名前は変わらず中身の型が変わるので、backend も同じ版に上げること(古い backend は文字で探すので動かない)。

-- 1. Googleアカウント: 今の列を google_sub に改名し、番号の列を足す(今ある行にも番号が付く)
ALTER TABLE google_accounts RENAME COLUMN google_account_id TO google_sub;
ALTER TABLE google_accounts ADD COLUMN google_account_id BIGINT GENERATED ALWAYS AS IDENTITY;

-- 2. ユーザー・管理者: 今の列(sub)をいったん改名し、番号の列を足して埋める
ALTER TABLE users RENAME COLUMN google_account_id TO old_google_sub;
ALTER TABLE users ADD COLUMN google_account_id BIGINT;
UPDATE users u SET google_account_id = g.google_account_id
  FROM google_accounts g WHERE g.google_sub = u.old_google_sub;

ALTER TABLE admins RENAME COLUMN google_account_id TO old_google_sub;
ALTER TABLE admins ADD COLUMN google_account_id BIGINT;
UPDATE admins a SET google_account_id = g.google_account_id
  FROM google_accounts g WHERE g.google_sub = a.old_google_sub;  -- まだ紐づいていない管理者は空のまま

-- 3. 古い列を消す(この列に付いていた外部キーと重複禁止も一緒に消える)
ALTER TABLE users DROP COLUMN old_google_sub;
ALTER TABLE admins DROP COLUMN old_google_sub;

-- 4. 主キーを番号に付け替え、sub は重複禁止にする(同じ人の Googleアカウント が 2 行できないように)
ALTER TABLE google_accounts DROP CONSTRAINT google_accounts_pkey;
ALTER TABLE google_accounts ADD CONSTRAINT google_accounts_pkey PRIMARY KEY (google_account_id);
ALTER TABLE google_accounts ADD CONSTRAINT ak_google_accounts_sub UNIQUE (google_sub);

-- 5. 外部キーと重複禁止を付け直す(名前は前と同じ)
ALTER TABLE users ALTER COLUMN google_account_id SET NOT NULL;
ALTER TABLE users ADD CONSTRAINT users_google_account_id_fkey
  FOREIGN KEY (google_account_id) REFERENCES google_accounts (google_account_id);
ALTER TABLE users ADD CONSTRAINT ak_users_google_account_generation UNIQUE (google_account_id, generation);
ALTER TABLE admins ADD CONSTRAINT admins_google_account_id_fkey
  FOREIGN KEY (google_account_id) REFERENCES google_accounts (google_account_id);
ALTER TABLE admins ADD CONSTRAINT ak_admins_google_account UNIQUE (google_account_id);  -- 空(NULL)の行どうしは重複にならない
```

## 0022_student_number_format.sql

```sql
-- 学籍番号の形と、区分との組み合わせを DB でも守る(product-specs/アカウントと設定.md)。
--   学籍番号: 英小文字 1 文字・数字 3 文字・英小文字 1 文字・数字 4 文字(例 a024c0001)。
--             新規登録で、メールアドレスの @ より前を小文字にして取り出す(ADR-0017)。backend の判定と同じ形
--   区分: 学生(1)なら学籍番号が入り、教職員(2)なら空。学籍番号の形かどうかで学生と教職員を見分けるため
-- 今ある行がこの形に合わないと、このマイグレーションは失敗する(合わない行を直してから流す)。
ALTER TABLE users ADD CONSTRAINT ck_users_student_number
  CHECK (student_number ~ '^[a-z][0-9]{3}[a-z][0-9]{4}$');
ALTER TABLE users ADD CONSTRAINT ck_users_student_number_by_type
  CHECK ((user_type = 1) = (student_number IS NOT NULL));
```

## 0023_not_blank_and_email_lowercase.sql

```sql
-- 必須の文字列を空や空白だけにできないようにし、メールアドレスを小文字の形にそろえる(product-specs/アカウントと設定.md)。
--   空白 = 半角スペース・全角スペース・タブ・改行(0019 の通報の詳細と同じ)。前後の空白を除いて 1 文字以上
--   投稿本文は、下書きなら空でもよい(本文なしで場所やアンケートだけを下書きにできる)
--   メールアドレスは小文字で、@ を 1 つ含む。どのドメインを通すかはログインで決める(ADR-0008)ので、DB では固定しない
-- 今ある行がこの決まりに合わないと、このマイグレーションは失敗する(合わない行を直してから流す)。
ALTER TABLE google_accounts ADD CONSTRAINT ck_google_accounts_sub_not_blank CHECK (btrim(google_sub, E' 　\t\r\n') <> '');
ALTER TABLE profiles ADD CONSTRAINT ck_profiles_display_name_not_blank CHECK (btrim(display_name, E' 　\t\r\n') <> '');
ALTER TABLE departments ADD CONSTRAINT ck_departments_college_not_blank CHECK (btrim(college, E' 　\t\r\n') <> '');
ALTER TABLE departments ADD CONSTRAINT ck_departments_name_not_blank CHECK (btrim(department_name, E' 　\t\r\n') <> '');
ALTER TABLE admins ADD CONSTRAINT ck_admins_name_not_blank CHECK (btrim(admin_name, E' 　\t\r\n') <> '');
ALTER TABLE admin_operation_permission_requests ADD CONSTRAINT ck_admin_operation_permission_requests_target_detail_not_blank CHECK (btrim(target_detail, E' 　\t\r\n') <> '');
ALTER TABLE admin_operation_permission_requests ADD CONSTRAINT ck_admin_operation_permission_requests_reason_not_blank CHECK (btrim(request_reason, E' 　\t\r\n') <> '');
ALTER TABLE notifications ADD CONSTRAINT ck_notifications_detail_not_blank CHECK (btrim(notification_detail, E' 　\t\r\n') <> '');
ALTER TABLE user_schedules ADD CONSTRAINT ck_user_schedules_title_not_blank CHECK (btrim(schedule_title, E' 　\t\r\n') <> '');
ALTER TABLE posts ADD CONSTRAINT ck_posts_body_not_blank CHECK (is_draft OR btrim(post_body, E' 　\t\r\n') <> '');
ALTER TABLE poll_options ADD CONSTRAINT ck_poll_options_text_not_blank CHECK (btrim(option_text, E' 　\t\r\n') <> '');
ALTER TABLE events ADD CONSTRAINT ck_events_title_not_blank CHECK (btrim(event_title, E' 　\t\r\n') <> '');
ALTER TABLE events ADD CONSTRAINT ck_events_organizer_display_name_not_blank CHECK (btrim(organizer_display_name, E' 　\t\r\n') <> '');
ALTER TABLE event_announcements ADD CONSTRAINT ck_event_announcements_body_not_blank CHECK (btrim(announcement_body, E' 　\t\r\n') <> '');
ALTER TABLE event_questions ADD CONSTRAINT ck_event_questions_body_not_blank CHECK (btrim(question_body, E' 　\t\r\n') <> '');
ALTER TABLE buildings ADD CONSTRAINT ck_buildings_name_not_blank CHECK (btrim(building_name, E' 　\t\r\n') <> '');
ALTER TABLE buildings ADD CONSTRAINT ck_buildings_map_position_not_blank CHECK (btrim(map_position, E' 　\t\r\n') <> '');
ALTER TABLE facilities ADD CONSTRAINT ck_facilities_name_not_blank CHECK (btrim(facility_name, E' 　\t\r\n') <> '');
ALTER TABLE facility_use_plans ADD CONSTRAINT ck_facility_use_plans_comment_not_blank CHECK (btrim(comment, E' 　\t\r\n') <> '');

ALTER TABLE google_accounts ADD CONSTRAINT ck_google_accounts_email
  CHECK (google_email = lower(google_email) AND google_email ~ '^[^@[:space:]]+@[^@[:space:]]+$');
ALTER TABLE admins ADD CONSTRAINT ck_admins_email
  CHECK (admin_email = lower(admin_email) AND admin_email ~ '^[^@[:space:]]+@[^@[:space:]]+$');
```

