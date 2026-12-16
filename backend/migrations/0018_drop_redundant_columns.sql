-- ほかの列や行から分かる列・入力も使い道も無い列を消し、アンケート投票の主キーと下書きの列名を直す(ADR-0052)。

-- プロフィール: サークル・部活は入力する画面が無く、絞り込みにも使わない。書きたい人は自己紹介に書く
-- 削除フラグ・削除日時は ユーザー と必ず同じになる(アカウント削除のときに両方に付けていた)。ユーザー のほうを見る
ALTER TABLE profiles DROP CONSTRAINT ck_profiles_deleted;
ALTER TABLE profiles
    DROP COLUMN circle,
    DROP COLUMN club,
    DROP COLUMN is_deleted,
    DROP COLUMN deleted_at;

-- 通知種別設定: 行があればオフ、無ければオン(ADR-0019)。オンの行が残っていると、列を消したあとオフと読まれるので先に消す
DELETE FROM notification_type_settings WHERE is_on;
ALTER TABLE notification_type_settings DROP COLUMN is_on;
COMMENT ON TABLE notification_type_settings IS '通知種別設定(行がある種別はオフ)';

-- 管理操作権限申請: 承認数は 申請承認記録 の行を数える
ALTER TABLE admin_operation_permission_requests DROP CONSTRAINT ck_admin_operation_permission_requests_approval_count;
ALTER TABLE admin_operation_permission_requests DROP COLUMN approval_count;

-- 投稿: 公開フラグ(真=公開)を 下書きフラグ(真=下書き)に変える。真偽の意味が逆になるので、今の値を反転する
ALTER TABLE posts RENAME COLUMN is_published TO is_draft;
UPDATE posts SET is_draft = NOT is_draft;

-- アンケート投票: 1 人 1 票なので、主キーを ユーザーID + 投稿ID にする。重複禁止(ak_poll_votes_post_user)は主キーが兼ねる
-- 選択肢表示順は、アンケート選択肢を指すふつうの外部キーとして残す
ALTER TABLE poll_votes DROP CONSTRAINT poll_votes_pkey;
ALTER TABLE poll_votes ADD CONSTRAINT poll_votes_pkey PRIMARY KEY (user_id, post_id);
ALTER TABLE poll_votes DROP CONSTRAINT ak_poll_votes_post_user;
