-- 通報理由の番号を決めて CHECK を付ける(product-specs/通報.md。0009 では未定だったので付けていなかった)。
ALTER TABLE reports ADD CONSTRAINT ck_reports_reason CHECK (report_reason BETWEEN 1 AND 7);
-- 1=嫌がらせ・誹謗中傷 2=個人情報の晒し 3=不適切な表現 4=性的なコンテンツ 5=なりすまし 6=スパム 7=その他

-- その他 なら詳細が必須(sd06)。空白・改行・タブだけも不可
ALTER TABLE reports ADD CONSTRAINT ck_reports_other_detail CHECK (
    report_reason <> 7 OR btrim(COALESCE(report_detail, ''), E' 　\t\r\n') <> ''
);
