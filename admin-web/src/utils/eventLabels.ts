// イベントの参加人数の書き方(P2-Admin-Events の「56 / 60人」「12人」)
export function participantsLabel(ev: {
  has_capacity: boolean;
  capacity: number | null;
  participant_count: number;
}): string {
  return ev.has_capacity && ev.capacity != null
    ? `${ev.participant_count} / ${ev.capacity}人`
    : `${ev.participant_count}人`;
}
