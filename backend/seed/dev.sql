-- ローカル開発用の初期データ(マイグレーションではない。本番には流さない)。
-- 読み込み: make db-seed(make db-up 後に backend を起動してマイグレーションを当ててから実行する)。
-- 何度流しても安全(ON CONFLICT DO NOTHING)。
--
-- 利用中の管理者 3 名(google_account_id は NULL のまま → 初回ログイン時に sd24 で自動紐づけされる):
--   dev:admin1:dev-admin@g.neec.ac.jp   (product-specs/アカウントと設定.md)
--   dev:admin2:dev-admin2@g.neec.ac.jp
--   dev:admin3:dev-admin3@g.neec.ac.jp
-- 権限申請(sd30・sd31・sd33)は申請者 1 名 + 承認者 2 名の計 3 名で動作確認できる。

INSERT INTO admins (admin_email, admin_name, admin_status, created_at)
VALUES
    ('dev-admin@g.neec.ac.jp', '管理者 太郎', 1, NOW()),
    ('dev-admin2@g.neec.ac.jp', '管理者 花子', 1, NOW()),
    ('dev-admin3@g.neec.ac.jp', '管理者 次郎', 1, NOW())
ON CONFLICT (admin_email) DO NOTHING;

-- 停止済みアカウント画面(sd32)の動作確認用サンプルユーザー 1 名
INSERT INTO google_accounts (google_account_id, google_email, user_status, suspend_reason, suspended_at)
VALUES ('dev-suspended-user-1', 'a024c9999@g.neec.ac.jp', 2, '開発用テスト: 規約違反', NOW())
ON CONFLICT (google_account_id) DO NOTHING;

INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
VALUES ('dev-suspended-user-1', 1, 1, 'a024c9999', true, NOW())
ON CONFLICT (google_account_id, generation) DO NOTHING;

INSERT INTO profiles (user_id, display_name)
SELECT u.user_id, '停止テスト学生'
  FROM users u
 WHERE u.google_account_id = 'dev-suspended-user-1'
   AND u.generation = 1
ON CONFLICT (user_id) DO NOTHING;

-- 公開先選択(sd04)・絞り込み(sd10)の動作確認用サンプル学科
INSERT INTO departments (college, department_name)
VALUES
    ('ITカレッジ', 'ITスペシャリスト科'),
    ('ITカレッジ', 'AIシステム科'),
    ('ITカレッジ', '情報処理科'),
    ('デザインカレッジ', 'グラフィックデザイン科'),
    ('クリエイターズカレッジ', 'ゲームクリエイター科'),
    ('テクノロジーカレッジ', '電子・電気科')
ON CONFLICT (college, department_name) DO NOTHING;
