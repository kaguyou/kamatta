// イベント画面(sd36)とイベントカレンダー(sd38)で共通の部品
import type { AdminEventDetail, AdminEventDisplayStatus } from "../api/adminEvents";
import { eventDisplayStatusLabel } from "../api/adminEvents";
import { formatEventPeriod } from "../utils/dateFormat";
import { participantsLabel } from "../utils/eventLabels";
import { Dialog } from "./Dialog";
import { KeyValue } from "./KeyValue";

/** 状態のバッジ: 開催前 = 黄、中止 = 赤地に白、終了 = 灰(P2-Admin-Events) */
export function EventStatusPill({ status }: { status: AdminEventDisplayStatus }) {
  const cls = status === "canceled" ? "pl x" : status === "ended" ? "pl n" : "pl y";
  return <span className={cls}>{eventDisplayStatusLabel(status)}</span>;
}

type EventDetailDialogProps = {
  detail: AdminEventDetail;
  deleting: boolean;
  onDelete: () => void;
  onClose: () => void;
};

/** 「詳細」で開くイベントの詳細(デザインには詳細の画面が無いので、停止申請と同じダイアログの形にする) */
export function EventDetailDialog({ detail, deleting, onDelete, onClose }: EventDetailDialogProps) {
  return (
    <Dialog title={detail.event_title} label="イベント詳細" size="lg" onClose={onClose}>
      <div className="row" style={{ gap: 8 }}>
        <EventStatusPill status={detail.display_status} />
        {detail.report_count > 0 && <span className="pl r">通報 {detail.report_count}件</span>}
      </div>
      <div className="kv" style={{ marginTop: 8 }}>
        <KeyValue label="主催">{detail.organizer_display_name}</KeyValue>
        <KeyValue label="日時">{formatEventPeriod(detail.starts_at, detail.ends_at)}</KeyValue>
        <KeyValue label="場所">{detail.place_display}</KeyValue>
        <KeyValue label="参加">
          {participantsLabel(detail)}
          {!detail.has_capacity && "（定員なし）"}
        </KeyValue>
        <KeyValue label="公開範囲">
          {detail.visibility === 2
            ? `学科限定（${detail.visibility_department_names.join("・") || "指定あり"}）`
            : "学内全体"}
        </KeyValue>
        <KeyValue label="通報">
          計 {detail.report_count}件（未対応 {detail.pending_report_count}件）
        </KeyValue>
        {detail.cancel_reason && <KeyValue label="中止理由">{detail.cancel_reason}</KeyValue>}
        <KeyValue label="説明">
          <span className="pre">{detail.description ?? "—"}</span>
        </KeyValue>
      </div>
      <div className="row acts">
        <button type="button" className="btn s" onClick={onClose}>
          閉じる
        </button>
        <button type="button" className="btn d" disabled={deleting} onClick={onDelete}>
          {deleting ? "削除中..." : "このイベントを削除"}
        </button>
      </div>
    </Dialog>
  );
}
