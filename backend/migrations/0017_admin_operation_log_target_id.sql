-- 管理者操作ログの 対象 を、文字(target VARCHAR、空でもよい)から 対象ID(target_id、空は不可)に変える(ADR-0051)。
-- 操作種別ごとに、どの表の ID を入れるかは docs/design-docs/admin-operation-log-targets.md(種別 1〜13)。
-- 種別で対象の表が決まるので、対象の種類は持たない。ログは対象が消えても残すので、外部キーは付けない。
-- ID の列はどれも BIGINT なので、対象ID も BIGINT にする(ER 図では INT と書く)。
-- 管理者操作ログを書く処理はまだ無く、行は無い。行があると NOT NULL の列を足せずに失敗する(文字の対象から ID は作れないので、それでよい)。
ALTER TABLE admin_operation_logs DROP COLUMN target;
ALTER TABLE admin_operation_logs ADD COLUMN target_id BIGINT NOT NULL;

-- 管理者操作種別は 1〜13(0009 では「数が多いので DB では縛らない」としていたが、一覧が決まったので縛る)
ALTER TABLE admin_operation_logs ADD CONSTRAINT ck_admin_operation_logs_operation CHECK (operation BETWEEN 1 AND 13);
