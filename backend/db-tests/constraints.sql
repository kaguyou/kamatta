-- マイグレーションを全部流した DB に対して、制約が効いているかを確かめる(scripts/test-migrations.sh が流す)。
--   1. RLS が無効な表が無い(ADR-0036)
--   2. 全部の表に正しい行が入る(下の「正しい行」。入らなければ、ここで止まる)
--   3. 制約ごとに「その制約だけに違反する」書き込みをして、**その名前の制約で**弾かれる
--   4. テストの無い CHECK・重複禁止が無い(制約を足したら、ここに違反の例を足す)
-- 違反の例は、正しい行を 1 か所だけ壊す形で書く。CHECK は名前の順に調べられるので、
-- 別の制約に先に引っかからない壊し方を選ぶ(期待と違う制約で弾かれたら、それも失敗にする)。

\set ON_ERROR_STOP on
SET client_min_messages = warning;

-- 1. RLS ------------------------------------------------------------------------
DO $$
DECLARE t text;
BEGIN
  SELECT string_agg(c.relname, ', ' ORDER BY c.relname) INTO t
  FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
  WHERE n.nspname = 'public' AND c.relkind IN ('r', 'p') AND NOT c.relrowsecurity;
  IF t IS NOT NULL THEN
    RAISE EXCEPTION 'RLS が無効な表がある: %(ADR-0036)', t;
  END IF;
END $$;

-- 2. 正しい行 -------------------------------------------------------------------
-- 自動採番の列も番号を決めて入れる(下の違反の例から番号で指すため)
INSERT INTO google_accounts (google_account_id, google_sub, google_email)
  OVERRIDING SYSTEM VALUE VALUES
  (1, 'g1', 'student1@example.com'), (2, 'g2', 'student2@example.com'), (3, 'g3', 'admin1@example.com');
INSERT INTO users (user_id, google_account_id, generation, user_type, student_number, notify_on, created_at)
  OVERRIDING SYSTEM VALUE VALUES
  (1, 1, 1, 1, 'a024c0001', true, '2026-12-01 10:00+09'),
  (2, 2, 1, 1, 'a024c0002', true, '2026-12-01 10:00+09');
INSERT INTO admins (admin_id, google_account_id, admin_email, admin_name, admin_status, created_at)
  OVERRIDING SYSTEM VALUE VALUES
  (1, 3, 'admin1@example.com', '管理者1', 1, '2026-12-01 10:00+09'),
  (2, NULL, 'admin2@example.com', '管理者2', 1, '2026-12-01 10:00+09');
INSERT INTO auto_login_tokens (user_id, admin_id, logged_in_at, token_hash, expires_at) VALUES
  (1, NULL, '2026-12-01 10:00+09', repeat('a', 64), '2026-12-31 10:00+09');
INSERT INTO user_operation_logs (log_id, user_id, logged_at, operation)
  OVERRIDING SYSTEM VALUE VALUES (1, 1, '2026-12-01 10:00+09', 1);
INSERT INTO admin_operation_logs (log_id, admin_id, logged_at, operation, target_id)
  OVERRIDING SYSTEM VALUE VALUES (1, 1, '2026-12-01 10:00+09', 1, 1);  -- ログイン: 対象は自分の管理者ID
INSERT INTO admin_operation_permission_requests
  (request_id, requester_id, requested_operation, target_detail, request_reason, requested_at, request_status, target_admin_id)
  OVERRIDING SYSTEM VALUE VALUES (1, 1, 1, '投稿 1', '不適切', '2026-12-01 10:00+09', 1, NULL);
INSERT INTO request_approvals (approver_id, request_id, decided_at) VALUES (2, 1, '2026-12-01 11:00+09');
INSERT INTO departments (department_id, college, department_name) OVERRIDING SYSTEM VALUE VALUES
  (1, 'IT カレッジ', '情報処理科'), (2, 'IT カレッジ', 'ゲーム制作科');
INSERT INTO profiles (user_id, display_name, department_id, grade) VALUES (1, '学生1', 1, 1);
INSERT INTO user_notification_settings (target_user_id, setter_id, created_at) VALUES (2, 1, '2026-12-01 10:00+09');
INSERT INTO notification_type_settings (user_id, notification_kind) VALUES (1, 1);  -- 行がある = いいねの通知はオフ
INSERT INTO search_histories (user_id, keyword, searched_at) VALUES (1, '学園祭', '2026-12-01 10:00+09');
INSERT INTO buildings (building_id, building_name, map_position) OVERRIDING SYSTEM VALUE VALUES (1, '1 号館', 'A1');
INSERT INTO floors (building_id, floor_number) VALUES (1, 1), (1, 2);
INSERT INTO facilities (facility_id, building_id, floor_number, facility_name, facility_kind) OVERRIDING SYSTEM VALUE VALUES
  (1, 1, 1, '101 教室', 1), (2, NULL, NULL, 'グラウンド', 2);
INSERT INTO direct_message_rooms (direct_message_room_id, member1_id, member2_id, created_at)
  OVERRIDING SYSTEM VALUE VALUES (1, 1, 2, '2026-12-01 10:00+09');
INSERT INTO direct_messages (direct_message_id, direct_message_room_id, sender_id, message_body, sent_at)
  OVERRIDING SYSTEM VALUE VALUES (1, 1, 1, 'こんにちは', '2026-12-01 10:00+09');
INSERT INTO user_schedules (schedule_id, user_id, schedule_title, category, starts_at, ends_at, all_day)
  OVERRIDING SYSTEM VALUE VALUES (1, 1, '授業', 1, '2026-12-01 10:00+09', '2026-12-01 11:00+09', false);
INSERT INTO posts (post_id, author_id, post_body, posted_at, visibility, is_draft, is_pinned)
  OVERRIDING SYSTEM VALUE VALUES
  (1, 1, 'アンケートです', '2026-12-01 10:00+09', 1, false, false),
  (2, 2, '学科だけに公開', '2026-12-01 10:00+09', 2, false, false);
INSERT INTO poll_options (post_id, sort_order, option_text) VALUES (1, 1, 'はい'), (1, 2, 'いいえ');
INSERT INTO poll_votes (user_id, post_id, sort_order, voted_at) VALUES (1, 1, 1, '2026-12-01 10:00+09');
INSERT INTO events (event_id, organizer_id, facility_id, event_title, organizer_display_name, starts_at, ends_at,
                    visibility, has_capacity, capacity, event_status, posted_at, venue_type, event_place)
  OVERRIDING SYSTEM VALUE VALUES
  (1, 1, 1, '勉強会', '学生1', '2026-12-10 10:00+09', '2026-12-10 12:00+09', 1, true, 10, 1, '2026-12-01 10:00+09', 1, NULL),
  (2, 1, NULL, 'オンライン交流会', '学生1', '2026-12-10 10:00+09', '2026-12-10 12:00+09', 2, false, NULL, 1, '2026-12-01 10:00+09', 2, 'オンライン');
INSERT INTO event_participations (user_id, event_id, participation_status, applied_at) VALUES (2, 1, 1, '2026-12-01 10:00+09');
INSERT INTO event_announcements (announcement_id, event_id, author_id, announcement_body, posted_at)
  OVERRIDING SYSTEM VALUE VALUES (1, 1, 1, 'お知らせ', '2026-12-01 10:00+09');
INSERT INTO event_questions (question_id, event_id, author_id, reply_to_id, question_body, posted_at)
  OVERRIDING SYSTEM VALUE VALUES (1, 1, 2, NULL, '質問です', '2026-12-01 10:00+09');
INSERT INTO notifications (notification_id, to_user_id, post_id, event_id, notification_kind, notification_detail, created_at, actor_user_id)
  OVERRIDING SYSTEM VALUE VALUES (1, 1, 1, NULL, 1, 'いいねされた', '2026-12-01 10:00+09', 2);
INSERT INTO post_media_files (post_id, sort_order, file_kind, file_url) VALUES
  (1, 1, 1, 'https://example.com/1.jpg'), (1, 2, 1, 'https://example.com/2.jpg');
INSERT INTO direct_message_media_files (direct_message_id, sort_order, file_kind, file_url) VALUES
  (1, 1, 1, 'https://example.com/3.jpg');
INSERT INTO post_likes (user_id, post_id, liked_at) VALUES (1, 1, '2026-12-01 10:00+09');
INSERT INTO event_likes (user_id, event_id, liked_at) VALUES (1, 1, '2026-12-01 10:00+09');
INSERT INTO post_shares (user_id, post_id, shared_at) VALUES (1, 1, '2026-12-01 10:00+09');
INSERT INTO event_shares (user_id, event_id, shared_at) VALUES (1, 1, '2026-12-01 10:00+09');
INSERT INTO reports (report_id, reporter_id, report_reason, reported_at, report_status) OVERRIDING SYSTEM VALUE VALUES
  (1, 1, 1, '2026-12-01 10:00+09', 1), (2, 1, 1, '2026-12-01 10:00+09', 1), (3, 1, 1, '2026-12-01 10:00+09', 1),
  (4, 1, 1, '2026-12-01 10:00+09', 1), (5, 1, 1, '2026-12-01 10:00+09', 1);
UPDATE reports SET report_reason = 7, report_detail = '理由の詳細' WHERE report_id = 5;  -- その他は詳細があれば入る
INSERT INTO post_reports (report_id, post_id) VALUES (1, 2);
INSERT INTO event_reports (report_id, event_id) VALUES (2, 1);
INSERT INTO user_reports (report_id, reported_user_id) VALUES (3, 2);
INSERT INTO question_reports (report_id, question_id) VALUES (4, 1);
INSERT INTO direct_message_reports (report_id, direct_message_id) VALUES (5, 1);
INSERT INTO facility_use_plans (use_plan_id, author_id, facility_id, comment, posted_at, starts_at, ends_at)
  OVERRIDING SYSTEM VALUE VALUES (1, 1, 1, 'ゼミで使う', '2026-12-01 10:00+09', '2026-12-10 10:00+09', '2026-12-10 11:00+09');
INSERT INTO congestion_statuses (facility_id, user_id, level, selected_at) VALUES (1, 1, 1, '2026-12-01 10:00+09');
INSERT INTO follows (followee_id, follower_id, followed_at) VALUES (2, 1, '2026-12-01 10:00+09');
INSERT INTO post_visibility_targets (post_id, department_id) VALUES (2, 1);
INSERT INTO event_visibility_targets (event_id, department_id) VALUES (2, 1);

-- 番号を決めて入れたので、自動採番の続きを最大値の次に進める
-- (進めないと、違反の例の INSERT が狙った制約より先に主キーの重複で弾かれる)
DO $$
DECLARE r record;
BEGIN
  FOR r IN SELECT table_name, column_name FROM information_schema.columns
           WHERE table_schema = 'public' AND is_identity = 'YES' LOOP
    EXECUTE format('SELECT setval(pg_get_serial_sequence(%L, %L), (SELECT max(%I) FROM %I))',
                   r.table_name, r.column_name, r.column_name, r.table_name);
  END LOOP;
END $$;

-- 正しい行が全部の表に入ったこと(表を足したら、上に正しい行を足す)
DO $$
DECLARE t text; n bigint; empty text := '';
BEGIN
  FOR t IN SELECT tablename FROM pg_tables WHERE schemaname = 'public' ORDER BY tablename LOOP
    EXECUTE format('SELECT count(*) FROM %I', t) INTO n;
    IF n = 0 THEN empty := empty || ' ' || t; END IF;
  END LOOP;
  IF empty <> '' THEN
    RAISE EXCEPTION '正しい行が入っていない表がある:%(backend/db-tests/constraints.sql の「正しい行」に足す)', empty;
  END IF;
END $$;

-- 写真・動画の表示順は 1 文で入れ替えられる(主キーが DEFERRABLE なので、途中の重複で落ちない: ADR-0047)。
-- 入れ替えて、もう一度入れ替えて元に戻す。落ちたら ON_ERROR_STOP でここで止まる
UPDATE post_media_files SET sort_order = 3 - sort_order WHERE post_id = 1;
UPDATE post_media_files SET sort_order = 3 - sort_order WHERE post_id = 1;

-- 3. 違反の例 -------------------------------------------------------------------
CREATE TEMP TABLE case_results (expected text, statement text, got text, ok boolean);

-- statement を実行し、expected の名前の制約で弾かれたかを記録する(実行した変更は取り消される)
CREATE FUNCTION pg_temp.expect_violation(expected text, statement text) RETURNS void
LANGUAGE plpgsql AS $$
DECLARE got text; state text;
BEGIN
  BEGIN
    EXECUTE statement;
    got := '(弾かれなかった)';
    RAISE SQLSTATE 'P0001' USING MESSAGE = 'rollback';  -- 通ってしまった変更も取り消す
  EXCEPTION
    WHEN integrity_constraint_violation THEN
      GET STACKED DIAGNOSTICS got = CONSTRAINT_NAME, state = RETURNED_SQLSTATE;
      got := coalesce(nullif(got, ''), '(名前なし: ' || state || ')');
    WHEN raise_exception THEN
      NULL;  -- 上の「通ってしまった」の取り消し
  END;
  INSERT INTO case_results VALUES (expected, statement, got, got = expected);
END $$;

\o /dev/null
-- 重複禁止
SELECT pg_temp.expect_violation('ak_admins_email', $q$UPDATE admins SET admin_email = 'admin1@example.com' WHERE admin_id = 2$q$);
SELECT pg_temp.expect_violation('ak_admins_google_account', $q$UPDATE admins SET google_account_id = 3 WHERE admin_id = 2$q$);
SELECT pg_temp.expect_violation('ak_google_accounts_sub', $q$INSERT INTO google_accounts (google_sub, google_email) VALUES ('g1', 'other@example.com')$q$);
SELECT pg_temp.expect_violation('ak_buildings_name', $q$INSERT INTO buildings (building_name, map_position) VALUES ('1 号館', 'B2')$q$);
SELECT pg_temp.expect_violation('ak_departments_name', $q$UPDATE departments SET department_name = '情報処理科' WHERE department_id = 2$q$);
SELECT pg_temp.expect_violation('ak_direct_message_rooms_members', $q$INSERT INTO direct_message_rooms (member1_id, member2_id, created_at) VALUES (1, 2, now())$q$);
SELECT pg_temp.expect_violation('ak_facilities_floor_name', $q$INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind) VALUES (1, 1, '101 教室', 1)$q$);
SELECT pg_temp.expect_violation('ak_users_google_account_generation', $q$INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at) VALUES (1, 1, 1, 'a024c0001', true, now())$q$);
-- アンケート投票は 1 人 1 票(ADR-0052)。別の選択肢でも 2 票目は主キーで弾く
SELECT pg_temp.expect_violation('poll_votes_pkey', $q$INSERT INTO poll_votes (user_id, post_id, sort_order, voted_at) VALUES (1, 1, 2, now())$q$);
-- 親ごとに分けた表(ADR-0047)は、重複禁止を主キーが兼ねる。下の 4 で数える対象(CHECK・UNIQUE)ではないが、念のため確かめる
SELECT pg_temp.expect_violation('post_likes_pkey', $q$INSERT INTO post_likes (user_id, post_id, liked_at) VALUES (1, 1, now())$q$);
SELECT pg_temp.expect_violation('event_likes_pkey', $q$INSERT INTO event_likes (user_id, event_id, liked_at) VALUES (1, 1, now())$q$);
SELECT pg_temp.expect_violation('post_shares_pkey', $q$INSERT INTO post_shares (user_id, post_id, shared_at) VALUES (1, 1, now())$q$);
SELECT pg_temp.expect_violation('event_shares_pkey', $q$INSERT INTO event_shares (user_id, event_id, shared_at) VALUES (1, 1, now())$q$);
SELECT pg_temp.expect_violation('post_visibility_targets_pkey', $q$INSERT INTO post_visibility_targets (post_id, department_id) VALUES (2, 1)$q$);
SELECT pg_temp.expect_violation('event_visibility_targets_pkey', $q$INSERT INTO event_visibility_targets (event_id, department_id) VALUES (2, 1)$q$);
SELECT pg_temp.expect_violation('post_media_files_pkey', $q$UPDATE post_media_files SET sort_order = 1 WHERE sort_order = 2$q$);  -- DEFERRABLE でも文の終わりで弾く
SELECT pg_temp.expect_violation('direct_message_media_files_pkey', $q$INSERT INTO direct_message_media_files (direct_message_id, sort_order, file_kind, file_url) VALUES (1, 1, 1, 'https://example.com/4.jpg')$q$);

-- 管理者・権限申請・自動ログイン
SELECT pg_temp.expect_violation('ck_admin_operation_logs_operation', $q$UPDATE admin_operation_logs SET operation = 14 WHERE log_id = 1$q$);
SELECT pg_temp.expect_violation('ck_admin_operation_permission_requests_operation', $q$UPDATE admin_operation_permission_requests SET requested_operation = 3 WHERE request_id = 1$q$);
SELECT pg_temp.expect_violation('ck_admin_operation_permission_requests_status', $q$UPDATE admin_operation_permission_requests SET request_status = 3 WHERE request_id = 1$q$);
SELECT pg_temp.expect_violation('ck_admin_operation_permission_requests_target', $q$UPDATE admin_operation_permission_requests SET requested_operation = 2 WHERE request_id = 1$q$);
SELECT pg_temp.expect_violation('ck_admins_status', $q$UPDATE admins SET admin_status = 3 WHERE admin_id = 1$q$);
SELECT pg_temp.expect_violation('ck_auto_login_tokens_expiry', $q$UPDATE auto_login_tokens SET expires_at = logged_in_at$q$);
SELECT pg_temp.expect_violation('ck_auto_login_tokens_hash', $q$UPDATE auto_login_tokens SET token_hash = repeat('g', 64)$q$);
SELECT pg_temp.expect_violation('ck_auto_login_tokens_owner', $q$UPDATE auto_login_tokens SET admin_id = 1$q$);  -- 持ち主が 2 人
SELECT pg_temp.expect_violation('ck_auto_login_tokens_owner', $q$UPDATE auto_login_tokens SET user_id = NULL$q$);  -- 持ち主なし

-- 利用者・プロフィール・通知
SELECT pg_temp.expect_violation('ck_google_accounts_suspend', $q$UPDATE google_accounts SET user_status = 2 WHERE google_account_id = 1$q$);  -- 停止なのに理由なし
SELECT pg_temp.expect_violation('ck_google_accounts_user_status', $q$UPDATE google_accounts SET user_status = 3 WHERE google_account_id = 1$q$);
SELECT pg_temp.expect_violation('ck_users_deleted', $q$UPDATE users SET is_deleted = true WHERE user_id = 1$q$);  -- 削除フラグだけ真
-- 学籍番号も空にして、区分と学籍番号の組み合わせ(ck_users_student_number_by_type)には当たらないようにする
SELECT pg_temp.expect_violation('ck_users_user_type', $q$UPDATE users SET user_type = 3, student_number = NULL WHERE user_id = 1$q$);
-- 学籍番号は 英字 1・数字 3・英字 1・数字 4(大文字も不可。backend が小文字にしてから入れる)
SELECT pg_temp.expect_violation('ck_users_student_number', $q$UPDATE users SET student_number = 'c0123456' WHERE user_id = 1$q$);
SELECT pg_temp.expect_violation('ck_users_student_number', $q$UPDATE users SET student_number = 'A024C0001' WHERE user_id = 1$q$);
-- 必須の文字列は、前後の空白(半角・全角スペース、タブ、改行)を除いて 1 文字以上(0023)
SELECT pg_temp.expect_violation('ck_google_accounts_sub_not_blank', $q$UPDATE google_accounts SET google_sub = ' '$q$);
SELECT pg_temp.expect_violation('ck_profiles_display_name_not_blank', $q$UPDATE profiles SET display_name = '　'$q$);
SELECT pg_temp.expect_violation('ck_departments_college_not_blank', $q$UPDATE departments SET college = ''$q$);
SELECT pg_temp.expect_violation('ck_departments_name_not_blank', $q$UPDATE departments SET department_name = ' '$q$);
SELECT pg_temp.expect_violation('ck_admins_name_not_blank', $q$UPDATE admins SET admin_name = E'\t'$q$);
SELECT pg_temp.expect_violation('ck_admin_operation_permission_requests_target_detail_not_blank', $q$UPDATE admin_operation_permission_requests SET target_detail = ' '$q$);
SELECT pg_temp.expect_violation('ck_admin_operation_permission_requests_reason_not_blank', $q$UPDATE admin_operation_permission_requests SET request_reason = E'\n'$q$);
SELECT pg_temp.expect_violation('ck_notifications_detail_not_blank', $q$UPDATE notifications SET notification_detail = ''$q$);
SELECT pg_temp.expect_violation('ck_user_schedules_title_not_blank', $q$UPDATE user_schedules SET schedule_title = '　 '$q$);
SELECT pg_temp.expect_violation('ck_posts_body_not_blank', $q$UPDATE posts SET post_body = ' ', is_draft = false$q$);
SELECT pg_temp.expect_violation('ck_poll_options_text_not_blank', $q$UPDATE poll_options SET option_text = ''$q$);
SELECT pg_temp.expect_violation('ck_events_title_not_blank', $q$UPDATE events SET event_title = ' '$q$);
SELECT pg_temp.expect_violation('ck_events_organizer_display_name_not_blank', $q$UPDATE events SET organizer_display_name = ''$q$);
SELECT pg_temp.expect_violation('ck_event_announcements_body_not_blank', $q$UPDATE event_announcements SET announcement_body = '　'$q$);
SELECT pg_temp.expect_violation('ck_event_questions_body_not_blank', $q$UPDATE event_questions SET question_body = ' '$q$);
SELECT pg_temp.expect_violation('ck_buildings_name_not_blank', $q$UPDATE buildings SET building_name = ''$q$);
SELECT pg_temp.expect_violation('ck_buildings_map_position_not_blank', $q$UPDATE buildings SET map_position = ' '$q$);
SELECT pg_temp.expect_violation('ck_facilities_name_not_blank', $q$UPDATE facilities SET facility_name = '　'$q$);
SELECT pg_temp.expect_violation('ck_facility_use_plans_comment_not_blank', $q$UPDATE facility_use_plans SET comment = ''$q$);
-- 下書きの投稿は本文が空でもよい(違反しない)
UPDATE posts SET is_draft = true, post_body = '' WHERE post_id = 1;
UPDATE posts SET is_draft = false, post_body = 'アンケートです' WHERE post_id = 1;
-- メールアドレスは小文字で、@ を 1 つ含む(0023)
SELECT pg_temp.expect_violation('ck_google_accounts_email', $q$UPDATE google_accounts SET google_email = 'Student1@example.com'$q$);
SELECT pg_temp.expect_violation('ck_google_accounts_email', $q$UPDATE google_accounts SET google_email = 'student1.example.com'$q$);
SELECT pg_temp.expect_violation('ck_admins_email', $q$UPDATE admins SET admin_email = 'Admin1@example.com'$q$);
SELECT pg_temp.expect_violation('ck_admins_email', $q$UPDATE admins SET admin_email = 'admin 1@example.com'$q$);
-- 学生なら学籍番号が入り、教職員なら空
SELECT pg_temp.expect_violation('ck_users_student_number_by_type', $q$UPDATE users SET student_number = NULL WHERE user_id = 1$q$);
SELECT pg_temp.expect_violation('ck_users_student_number_by_type', $q$UPDATE users SET user_type = 2 WHERE user_id = 1$q$);
SELECT pg_temp.expect_violation('ck_profiles_follower_count', $q$UPDATE profiles SET follower_count = -1 WHERE user_id = 1$q$);
SELECT pg_temp.expect_violation('ck_profiles_following_count', $q$UPDATE profiles SET following_count = -1 WHERE user_id = 1$q$);
SELECT pg_temp.expect_violation('ck_profiles_grade', $q$UPDATE profiles SET grade = 0 WHERE user_id = 1$q$);
SELECT pg_temp.expect_violation('ck_user_notification_settings_not_self', $q$INSERT INTO user_notification_settings (target_user_id, setter_id, created_at) VALUES (1, 1, now())$q$);
SELECT pg_temp.expect_violation('ck_notification_type_settings_kind', $q$UPDATE notification_type_settings SET notification_kind = 10$q$);
SELECT pg_temp.expect_violation('ck_notifications_kind', $q$UPDATE notifications SET notification_kind = 13$q$);
SELECT pg_temp.expect_violation('ck_notifications_target', $q$UPDATE notifications SET event_id = 1$q$);  -- 投稿とイベントの両方
SELECT pg_temp.expect_violation('ck_follows_deleted', $q$UPDATE follows SET is_deleted = true$q$);
SELECT pg_temp.expect_violation('ck_follows_not_self', $q$INSERT INTO follows (followee_id, follower_id, followed_at) VALUES (1, 1, now())$q$);
SELECT pg_temp.expect_violation('ck_search_histories_keyword', $q$UPDATE search_histories SET keyword = '　学園祭'$q$);  -- 前に全角スペース
SELECT pg_temp.expect_violation('ck_search_histories_keyword', $q$UPDATE search_histories SET keyword = ''$q$);
SELECT pg_temp.expect_violation('ck_user_schedules_category', $q$UPDATE user_schedules SET category = 7$q$);
SELECT pg_temp.expect_violation('ck_user_schedules_deleted', $q$UPDATE user_schedules SET is_deleted = true$q$);
SELECT pg_temp.expect_violation('ck_user_schedules_time_order', $q$UPDATE user_schedules SET ends_at = starts_at - interval '1 hour'$q$);
SELECT pg_temp.expect_violation('ck_user_schedules_time_order', $q$UPDATE user_schedules SET ends_at = starts_at$q$);  -- 終日でないのに同じ時刻

-- DM
SELECT pg_temp.expect_violation('ck_direct_message_rooms_member_order', $q$UPDATE direct_message_rooms SET member1_id = 2, member2_id = 1$q$);  -- 逆順
SELECT pg_temp.expect_violation('ck_direct_message_rooms_member_order', $q$UPDATE direct_message_rooms SET member2_id = 1$q$);  -- 自分 1 人
SELECT pg_temp.expect_violation('ck_direct_messages_deleted', $q$UPDATE direct_messages SET is_deleted = true$q$);

-- 投稿・アンケート・写真
SELECT pg_temp.expect_violation('ck_posts_deleted', $q$UPDATE posts SET is_deleted = true WHERE post_id = 1$q$);
SELECT pg_temp.expect_violation('ck_posts_like_count', $q$UPDATE posts SET like_count = -1 WHERE post_id = 1$q$);
SELECT pg_temp.expect_violation('ck_posts_share_count', $q$UPDATE posts SET share_count = -1 WHERE post_id = 1$q$);
SELECT pg_temp.expect_violation('ck_posts_visibility', $q$UPDATE posts SET visibility = 3 WHERE post_id = 1$q$);
SELECT pg_temp.expect_violation('ck_poll_options_sort_order', $q$INSERT INTO poll_options (post_id, sort_order, option_text) VALUES (1, 5, '5 番目')$q$);
SELECT pg_temp.expect_violation('ck_post_media_files_kind', $q$UPDATE post_media_files SET file_kind = 3 WHERE sort_order = 1$q$);
SELECT pg_temp.expect_violation('ck_post_media_files_sort_order', $q$UPDATE post_media_files SET sort_order = 5 WHERE sort_order = 2$q$);
SELECT pg_temp.expect_violation('ck_post_media_files_sort_order', $q$UPDATE post_media_files SET file_kind = 2 WHERE sort_order = 2$q$);  -- 動画は 1 本だけ
SELECT pg_temp.expect_violation('ck_direct_message_media_files_kind', $q$UPDATE direct_message_media_files SET file_kind = 3$q$);
SELECT pg_temp.expect_violation('ck_direct_message_media_files_sort_order', $q$UPDATE direct_message_media_files SET sort_order = 5$q$);
SELECT pg_temp.expect_violation('ck_post_likes_deleted', $q$UPDATE post_likes SET is_deleted = true$q$);
SELECT pg_temp.expect_violation('ck_event_likes_deleted', $q$UPDATE event_likes SET is_deleted = true$q$);
SELECT pg_temp.expect_violation('ck_post_shares_deleted', $q$UPDATE post_shares SET is_deleted = true$q$);
SELECT pg_temp.expect_violation('ck_event_shares_deleted', $q$UPDATE event_shares SET is_deleted = true$q$);
SELECT pg_temp.expect_violation('ck_reports_other_detail', $q$UPDATE reports SET report_reason = 7 WHERE report_id = 1$q$);  -- その他なのに詳細なし
SELECT pg_temp.expect_violation('ck_reports_other_detail', $q$UPDATE reports SET report_reason = 7, report_detail = E' 　\t\r\n' WHERE report_id = 1$q$);  -- 空白と改行だけ
SELECT pg_temp.expect_violation('ck_reports_reason', $q$UPDATE reports SET report_reason = 8 WHERE report_id = 1$q$);
SELECT pg_temp.expect_violation('ck_reports_status', $q$UPDATE reports SET report_status = 3 WHERE report_id = 1$q$);

-- イベント
SELECT pg_temp.expect_violation('ck_events_cancel', $q$UPDATE events SET event_status = 2 WHERE event_id = 1$q$);  -- 中止なのに理由なし
SELECT pg_temp.expect_violation('ck_events_capacity', $q$UPDATE events SET has_capacity = false WHERE event_id = 1$q$);
SELECT pg_temp.expect_violation('ck_events_capacity_min', $q$UPDATE events SET capacity = 0 WHERE event_id = 1$q$);
SELECT pg_temp.expect_violation('ck_events_deleted', $q$UPDATE events SET is_deleted = true WHERE event_id = 1$q$);
SELECT pg_temp.expect_violation('ck_events_like_count', $q$UPDATE events SET like_count = -1 WHERE event_id = 1$q$);
SELECT pg_temp.expect_violation('ck_events_share_count', $q$UPDATE events SET share_count = -1 WHERE event_id = 1$q$);
SELECT pg_temp.expect_violation('ck_events_status', $q$UPDATE events SET event_status = 3 WHERE event_id = 1$q$);
SELECT pg_temp.expect_violation('ck_events_time_order', $q$UPDATE events SET ends_at = starts_at WHERE event_id = 1$q$);
SELECT pg_temp.expect_violation('ck_events_time_order', $q$UPDATE events SET doors_open_at = starts_at WHERE event_id = 1$q$);
SELECT pg_temp.expect_violation('ck_events_time_order', $q$UPDATE events SET entry_deadline = starts_at WHERE event_id = 1$q$);
SELECT pg_temp.expect_violation('ck_events_venue', $q$UPDATE events SET event_place = '体育館' WHERE event_id = 1$q$);  -- 学内の施設なのに場所の文字も
SELECT pg_temp.expect_violation('ck_events_venue', $q$UPDATE events SET facility_id = 1 WHERE event_id = 2$q$);  -- 学外なのに施設
SELECT pg_temp.expect_violation('ck_events_venue_type', $q$UPDATE events SET venue_type = 4 WHERE event_id = 2$q$);
SELECT pg_temp.expect_violation('ck_events_visibility', $q$UPDATE events SET visibility = 3 WHERE event_id = 1$q$);
SELECT pg_temp.expect_violation('ck_event_participations_deleted', $q$UPDATE event_participations SET is_deleted = true$q$);
SELECT pg_temp.expect_violation('ck_event_participations_status', $q$UPDATE event_participations SET participation_status = 3$q$);
SELECT pg_temp.expect_violation('ck_event_announcements_deleted', $q$UPDATE event_announcements SET is_deleted = true$q$);
SELECT pg_temp.expect_violation('ck_event_questions_deleted', $q$UPDATE event_questions SET is_deleted = true$q$);

-- 施設・利用予定・混雑度
SELECT pg_temp.expect_violation('ck_facilities_floor', $q$UPDATE facilities SET floor_number = NULL WHERE facility_id = 1$q$);
SELECT pg_temp.expect_violation('ck_facilities_kind', $q$UPDATE facilities SET facility_kind = 3 WHERE facility_id = 1$q$);
SELECT pg_temp.expect_violation('facilities_building_id_floor_number_fkey', $q$UPDATE facilities SET floor_number = 9 WHERE facility_id = 1$q$);  -- 無い階
SELECT pg_temp.expect_violation('ck_facility_use_plans_deleted', $q$UPDATE facility_use_plans SET is_deleted = true$q$);
SELECT pg_temp.expect_violation('ck_facility_use_plans_time_order', $q$UPDATE facility_use_plans SET ends_at = starts_at$q$);
SELECT pg_temp.expect_violation('ck_congestion_statuses_deleted', $q$UPDATE congestion_statuses SET is_deleted = true$q$);
SELECT pg_temp.expect_violation('ck_congestion_statuses_level', $q$UPDATE congestion_statuses SET level = 4$q$);

\o
SET client_min_messages = notice;  -- 最後の「OK」を出す
-- 4. 結果 -----------------------------------------------------------------------
DO $$
DECLARE r record; bad int := 0; missing text; total int;
BEGIN
  FOR r IN SELECT * FROM case_results WHERE NOT ok LOOP
    bad := bad + 1;
    RAISE WARNING '期待は % で弾かれること。実際: %。書き込み: %', r.expected, r.got, r.statement;
  END LOOP;

  -- テストの無い CHECK・重複禁止
  SELECT string_agg(c.conname, ', ' ORDER BY c.conname) INTO missing
  FROM pg_constraint c JOIN pg_namespace n ON n.oid = c.connamespace
  WHERE n.nspname = 'public' AND c.contype IN ('c', 'u')
    AND c.conname NOT IN (SELECT expected FROM case_results);
  IF missing IS NOT NULL THEN
    bad := bad + 1;
    RAISE WARNING '違反の例が無い制約がある: %(backend/db-tests/constraints.sql の「違反の例」に足す)', missing;
  END IF;

  SELECT count(*) INTO total FROM case_results;
  IF bad > 0 THEN
    RAISE EXCEPTION '制約のテストが % 件失敗した(違反の例 % 件)', bad, total;
  END IF;
  RAISE NOTICE 'OK: 違反の例 % 件がすべて期待した制約で弾かれた', total;
END $$;
