-- 操作ログは必ず、誰かの操作として残す(詳細クラス図の多重度 1)。
ALTER TABLE user_operation_logs ALTER COLUMN user_id SET NOT NULL;
ALTER TABLE admin_operation_logs ALTER COLUMN admin_id SET NOT NULL;
