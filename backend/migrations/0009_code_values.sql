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
