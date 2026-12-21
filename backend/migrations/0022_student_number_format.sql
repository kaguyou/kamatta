-- 学籍番号の形と、区分との組み合わせを DB でも守る(product-specs/アカウントと設定.md)。
--   学籍番号: 英小文字 1 文字・数字 3 文字・英小文字 1 文字・数字 4 文字(例 a024c0001)。
--             新規登録で、メールアドレスの @ より前を小文字にして取り出す(ADR-0017)。backend の判定と同じ形
--   区分: 学生(1)なら学籍番号が入り、教職員(2)なら空。学籍番号の形かどうかで学生と教職員を見分けるため
-- 今ある行がこの形に合わないと、このマイグレーションは失敗する(合わない行を直してから流す)。
ALTER TABLE users ADD CONSTRAINT ck_users_student_number
  CHECK (student_number ~ '^[a-z][0-9]{3}[a-z][0-9]{4}$');
ALTER TABLE users ADD CONSTRAINT ck_users_student_number_by_type
  CHECK ((user_type = 1) = (student_number IS NOT NULL));
