-- 「投稿かイベントのどちらか片方」「投稿か DM のどちらか片方」を指す表を、親ごとに分ける(ADR-0047)。
-- 分けた表は、親のキーを使った複合キーにする(いいねID・共有ID・公開先ID・ファイルID はなくなる)。
-- 「どちらか片方」の CHECK と、空の列を含む重複禁止は要らなくなる。
-- 今の行は分けた表に写してから、元の表を消す(まだ業務データは無いが、念のため)。

-- いいね(取り消しは物理削除、アカウント削除は論理削除: ADR-0009)
CREATE TABLE post_likes (
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    post_id             BIGINT NOT NULL REFERENCES posts (post_id),
    liked_at            TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    PRIMARY KEY (user_id, post_id),
    CONSTRAINT ck_post_likes_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE post_likes IS '投稿いいね';
CREATE INDEX idx_post_likes_post_id ON post_likes (post_id);

CREATE TABLE event_likes (
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    event_id            BIGINT NOT NULL REFERENCES events (event_id),
    liked_at            TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    PRIMARY KEY (user_id, event_id),
    CONSTRAINT ck_event_likes_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE event_likes IS 'イベントいいね';
CREATE INDEX idx_event_likes_event_id ON event_likes (event_id);

-- 共有
CREATE TABLE post_shares (
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    post_id             BIGINT NOT NULL REFERENCES posts (post_id),
    shared_at           TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    PRIMARY KEY (user_id, post_id),
    CONSTRAINT ck_post_shares_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE post_shares IS '投稿共有';
CREATE INDEX idx_post_shares_post_id ON post_shares (post_id);

CREATE TABLE event_shares (
    user_id             BIGINT NOT NULL REFERENCES users (user_id),
    event_id            BIGINT NOT NULL REFERENCES events (event_id),
    shared_at           TIMESTAMPTZ NOT NULL,
    is_deleted          BOOLEAN NOT NULL DEFAULT false,
    deleted_at          TIMESTAMPTZ,
    PRIMARY KEY (user_id, event_id),
    CONSTRAINT ck_event_shares_deleted CHECK (is_deleted = (deleted_at IS NOT NULL))
);
COMMENT ON TABLE event_shares IS 'イベント共有';
CREATE INDEX idx_event_shares_event_id ON event_shares (event_id);

-- 公開先(公開範囲が「選んだ学科だけ」のときに見られる学科。product-specs/アカウントと設定.md)
CREATE TABLE post_visibility_targets (
    post_id             BIGINT NOT NULL REFERENCES posts (post_id),
    department_id       BIGINT NOT NULL REFERENCES departments (department_id),
    PRIMARY KEY (post_id, department_id)
);
COMMENT ON TABLE post_visibility_targets IS '投稿公開先';
CREATE INDEX idx_post_visibility_targets_department_id ON post_visibility_targets (department_id);

CREATE TABLE event_visibility_targets (
    event_id            BIGINT NOT NULL REFERENCES events (event_id),
    department_id       BIGINT NOT NULL REFERENCES departments (department_id),
    PRIMARY KEY (event_id, department_id)
);
COMMENT ON TABLE event_visibility_targets IS 'イベント公開先';
CREATE INDEX idx_event_visibility_targets_department_id ON event_visibility_targets (department_id);

-- 写真・動画(写真 4 枚まで か 動画 1 つ。混ぜないことは行をまたぐので ctl で確かめる: product-specs/投稿とDM.md)
-- 表示順の入れ替え(UPDATE)が途中の重複で落ちないように、主キーは DEFERRABLE(文の終わりに検査)。
-- DEFERRABLE な主キーは ON CONFLICT の対象にできない。入れ直すときは DELETE してから INSERT する
CREATE TABLE post_media_files (
    post_id             BIGINT NOT NULL REFERENCES posts (post_id),
    sort_order          INTEGER NOT NULL,
    kind                INTEGER NOT NULL,
    file_url            VARCHAR(500) NOT NULL,
    CONSTRAINT post_media_files_pkey PRIMARY KEY (post_id, sort_order) DEFERRABLE INITIALLY IMMEDIATE,
    CONSTRAINT ck_post_media_files_kind CHECK (kind IN (1, 2)),                                   -- 1=写真 2=動画
    CONSTRAINT ck_post_media_files_sort_order CHECK (sort_order BETWEEN 1 AND CASE kind WHEN 2 THEN 1 ELSE 4 END)
);
COMMENT ON TABLE post_media_files IS '投稿の写真・動画';

CREATE TABLE direct_message_media_files (
    direct_message_id   BIGINT NOT NULL REFERENCES direct_messages (direct_message_id),
    sort_order          INTEGER NOT NULL,
    kind                INTEGER NOT NULL,
    file_url            VARCHAR(500) NOT NULL,
    CONSTRAINT direct_message_media_files_pkey PRIMARY KEY (direct_message_id, sort_order) DEFERRABLE INITIALLY IMMEDIATE,
    CONSTRAINT ck_direct_message_media_files_kind CHECK (kind IN (1, 2)),                         -- 1=写真 2=動画
    CONSTRAINT ck_direct_message_media_files_sort_order CHECK (sort_order BETWEEN 1 AND CASE kind WHEN 2 THEN 1 ELSE 4 END)
);
COMMENT ON TABLE direct_message_media_files IS 'ダイレクトメッセージの写真・動画';

-- 今の行を写す
INSERT INTO post_likes SELECT user_id, post_id, liked_at, is_deleted, deleted_at FROM likes WHERE post_id IS NOT NULL;
INSERT INTO event_likes SELECT user_id, event_id, liked_at, is_deleted, deleted_at FROM likes WHERE event_id IS NOT NULL;
INSERT INTO post_shares SELECT user_id, post_id, shared_at, is_deleted, deleted_at FROM shares WHERE post_id IS NOT NULL;
INSERT INTO event_shares SELECT user_id, event_id, shared_at, is_deleted, deleted_at FROM shares WHERE event_id IS NOT NULL;
INSERT INTO post_visibility_targets SELECT post_id, department_id FROM visibility_targets WHERE post_id IS NOT NULL;
INSERT INTO event_visibility_targets SELECT event_id, department_id FROM visibility_targets WHERE event_id IS NOT NULL;
INSERT INTO post_media_files SELECT post_id, sort_order, kind, file_url FROM media_files WHERE post_id IS NOT NULL;
INSERT INTO direct_message_media_files SELECT direct_message_id, sort_order, kind, file_url FROM media_files WHERE direct_message_id IS NOT NULL;

DROP TABLE likes;
DROP TABLE shares;
DROP TABLE visibility_targets;
DROP TABLE media_files;

-- 足した表は RLS を有効にする(ポリシーなし: ADR-0036)
ALTER TABLE post_likes ENABLE ROW LEVEL SECURITY;
ALTER TABLE event_likes ENABLE ROW LEVEL SECURITY;
ALTER TABLE post_shares ENABLE ROW LEVEL SECURITY;
ALTER TABLE event_shares ENABLE ROW LEVEL SECURITY;
ALTER TABLE post_visibility_targets ENABLE ROW LEVEL SECURITY;
ALTER TABLE event_visibility_targets ENABLE ROW LEVEL SECURITY;
ALTER TABLE post_media_files ENABLE ROW LEVEL SECURITY;
ALTER TABLE direct_message_media_files ENABLE ROW LEVEL SECURITY;
