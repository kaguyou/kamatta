-- イベント参加の削除フラグと削除日時をそろえる(ほかの表と同じ形。ADR-0034)。
-- 再参加のときの扱いが未決定だったので付けていなかった。再参加では削除フラグを外し、削除日時を空にすると決めた(product-specs/イベント.md)。
ALTER TABLE event_participations ADD CONSTRAINT ck_event_participations_deleted CHECK (is_deleted = (deleted_at IS NOT NULL));
