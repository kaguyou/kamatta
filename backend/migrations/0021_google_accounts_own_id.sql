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
