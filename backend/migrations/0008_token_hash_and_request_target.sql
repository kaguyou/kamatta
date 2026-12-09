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
