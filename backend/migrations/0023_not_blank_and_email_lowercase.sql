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
