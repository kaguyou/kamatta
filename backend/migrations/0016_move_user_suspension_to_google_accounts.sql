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
