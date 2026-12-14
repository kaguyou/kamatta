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
