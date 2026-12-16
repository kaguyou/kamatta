-- 管理者の権限(1=全権限、2=閲覧のみ)をなくす(ADR-0049)。
-- 管理者に上下は無い。管理者の追加・停止は、管理操作権限申請(ほかの管理者 2 名の承認)で守る。
-- 権限で止める画面・処理がどこにも無く、値を入れても何も変わらない列だった。
ALTER TABLE admins DROP CONSTRAINT ck_admins_role;
ALTER TABLE admins DROP COLUMN role;
