-- ER 図のチェック(2026-12-10)で見つけた、仕様では決まっているのに DB で守っていなかった決まりを足す。
-- あわせて、検索履歴の主キーを ユーザーID + キーワード にする(ADR-0044)。

-- イベント: 終了は開始より後。開場時刻と申込締切は開始より前(product-specs/イベント.md)
ALTER TABLE events ADD CONSTRAINT ck_events_time_order CHECK (
    ends_at > starts_at
    AND (doors_open_at IS NULL OR doors_open_at < starts_at)
    AND (entry_deadline IS NULL OR entry_deadline < starts_at)
);
-- イベント: 中止(2)なら中止理由と中止日時が入り、開催予定(1)なら空(中止理由は必須: product-specs/イベント.md)
ALTER TABLE events ADD CONSTRAINT ck_events_cancel CHECK (
    (status = 2) = (cancel_reason IS NOT NULL) AND (status = 2) = (canceled_at IS NOT NULL)
);
-- 施設利用予定: 終了は開始より後(同じ時刻は許さない)
ALTER TABLE facility_use_plans ADD CONSTRAINT ck_facility_use_plans_time_order CHECK (ends_at > starts_at);
-- ユーザー予定: 終了は開始より後。終日の予定は時刻を入れない(sd12)ので、1 日だけの終日予定は開始と終了が同じでよい
ALTER TABLE user_schedules ADD CONSTRAINT ck_user_schedules_time_order CHECK (ends_at > starts_at OR (all_day AND ends_at = starts_at));
-- ユーザー: 停止中(2)なら停止理由と停止日時が入り、利用中(1)なら空(停止を解いたら消す。履歴は管理者操作ログに残る)
ALTER TABLE users ADD CONSTRAINT ck_users_suspend CHECK (
    (status = 2) = (suspend_reason IS NOT NULL) AND (status = 2) = (suspended_at IS NOT NULL)
);

-- 検索履歴: 同じ言葉で検索し直したら、検索日時だけを上書きする(行を増やさない。ADR-0044)
DELETE FROM search_histories a USING search_histories b
    WHERE a.user_id = b.user_id AND a.keyword = b.keyword
      AND (a.searched_at, a.search_id) < (b.searched_at, b.search_id);
ALTER TABLE search_histories DROP CONSTRAINT search_histories_pkey;
ALTER TABLE search_histories DROP COLUMN search_id;
ALTER TABLE search_histories ADD PRIMARY KEY (user_id, keyword);
DROP INDEX idx_search_histories_user_id;   -- 主キーの索引(先頭が user_id)で足りる
-- 言葉は前後の空白を取り除いてから保存し、空は保存しない(product-specs/検索.md)。ctl の取り忘れを DB でも止める
ALTER TABLE search_histories ADD CONSTRAINT ck_search_histories_keyword CHECK (keyword = btrim(keyword) AND keyword <> '');
