-- 通知に「起こした人」を足し(ADR-0039)、ダイレクトメッセージ通報の表を足す(ADR-0037)。

-- 起こした人がいない通知(前日のお知らせなど)があるので NULL 可
ALTER TABLE notifications ADD COLUMN actor_user_id BIGINT REFERENCES users (user_id);
CREATE INDEX idx_notifications_actor_user_id ON notifications (actor_user_id);

CREATE TABLE direct_message_reports (
    report_id           BIGINT PRIMARY KEY REFERENCES reports (report_id),
    direct_message_id   BIGINT NOT NULL REFERENCES direct_messages (direct_message_id)
);
COMMENT ON TABLE direct_message_reports IS 'ダイレクトメッセージ通報';
CREATE INDEX idx_direct_message_reports_direct_message_id ON direct_message_reports (direct_message_id);

ALTER TABLE direct_message_reports ENABLE ROW LEVEL SECURITY;
