-- 検索履歴の言葉は、前後の全角スペースも取り除いてから保存する(日本語入力では全角スペースが入りやすい。product-specs/検索.md)。
-- 0011 の CHECK は半角スペースだけを見ていたので、全角スペースも見るものに差し替える。
ALTER TABLE search_histories DROP CONSTRAINT ck_search_histories_keyword;
ALTER TABLE search_histories ADD CONSTRAINT ck_search_histories_keyword CHECK (keyword = btrim(keyword, ' 　') AND keyword <> '');
