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
INSERT INTO google_accounts (google_sub, google_email, user_status, suspend_reason, suspended_at)
VALUES ('dev-suspended-user-1', 'a024c9999@g.neec.ac.jp', 2, '開発用テスト: 規約違反', NOW())
ON CONFLICT (google_sub) DO NOTHING;

INSERT INTO users (google_account_id, generation, user_type, student_number, notify_on, created_at)
SELECT google_account_id, 1, 1, 'a024c9999', true, NOW()
  FROM google_accounts
 WHERE google_sub = 'dev-suspended-user-1'
ON CONFLICT (google_account_id, generation) DO NOTHING;

INSERT INTO profiles (user_id, display_name)
SELECT u.user_id, '停止テスト学生'
  FROM users u
  JOIN google_accounts g ON g.google_account_id = u.google_account_id
 WHERE g.google_sub = 'dev-suspended-user-1'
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

-- 施設・学内マップ(sd13・sd14・sd37)の開発用サンプルデータ(本番の施設マスタは Issue #84 で未決)
INSERT INTO buildings (building_name, map_position)
VALUES
    ('3号館', 'x:65,y:55'),
    ('6号館', 'x:25,y:30'),
    ('学生食堂', 'x:45,y:75')
ON CONFLICT (building_name) DO NOTHING;

INSERT INTO floors (building_id, floor_number)
SELECT b.building_id, f.floor_number
  FROM buildings b
  CROSS JOIN (VALUES (1), (2), (3), (4), (5)) AS f(floor_number)
 WHERE b.building_name = '3号館'
ON CONFLICT (building_id, floor_number) DO NOTHING;

INSERT INTO floors (building_id, floor_number)
SELECT b.building_id, f.floor_number
  FROM buildings b
  CROSS JOIN (VALUES (1), (2), (3)) AS f(floor_number)
 WHERE b.building_name = '6号館'
ON CONFLICT (building_id, floor_number) DO NOTHING;

INSERT INTO floors (building_id, floor_number)
SELECT b.building_id, 1
  FROM buildings b
 WHERE b.building_name = '学生食堂'
ON CONFLICT (building_id, floor_number) DO NOTHING;

-- 3号館の共有施設(facility_kind = 2)と部屋(facility_kind = 1)
INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
SELECT b.building_id, v.floor_number, v.facility_name, v.facility_kind
  FROM buildings b
  CROSS JOIN (VALUES
      (2, '自習スペース', 2),
      (4, '図書館', 2),
      (5, '学生ラウンジ', 2),
      (1, '101', 1),
      (2, '201', 1),
      (3, '302', 1),
      (3, '305', 1),
      (3, '308', 1)
  ) AS v(floor_number, facility_name, facility_kind)
 WHERE b.building_name = '3号館'
ON CONFLICT (building_id, floor_number, facility_name) DO NOTHING;

-- 6号館の共有施設と部屋
INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
SELECT b.building_id, v.floor_number, v.facility_name, v.facility_kind
  FROM buildings b
  CROSS JOIN (VALUES
      (2, 'PCルーム', 2),
      (1, '601', 1),
      (2, '実習室', 1)
  ) AS v(floor_number, facility_name, facility_kind)
 WHERE b.building_name = '6号館'
ON CONFLICT (building_id, floor_number, facility_name) DO NOTHING;

-- 学生食堂の共有施設
INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
SELECT b.building_id, 1, '食堂ホール', 2
  FROM buildings b
 WHERE b.building_name = '学生食堂'
ON CONFLICT (building_id, floor_number, facility_name) DO NOTHING;

-- 屋外施設(building_id IS NULL, floor_number IS NULL, facility_kind = 1)
INSERT INTO facilities (building_id, floor_number, facility_name, facility_kind)
VALUES
    (NULL, NULL, '中央広場', 1),
    (NULL, NULL, '中庭', 1),
    (NULL, NULL, 'グラウンド', 1)
ON CONFLICT (facility_name) WHERE building_id IS NULL DO NOTHING;
