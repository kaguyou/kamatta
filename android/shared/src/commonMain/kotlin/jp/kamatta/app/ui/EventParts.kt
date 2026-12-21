package jp.kamatta.app.ui

// sd07・sd08・sd09 のイベント画面だけで使う表示の決まり(純粋な関数)と小さな部品。
// 第 2 段 B で足した。後で親が共通(KamattaComponents.kt)へまとめる候補。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.EventDetailDto
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_check
import jp.kamatta.app.generated.resources.ic_chevron_down_22
import jp.kamatta.app.generated.resources.ic_close_16
import jp.kamatta.app.generated.resources.ic_send
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.formatJstEventDateTime
import jp.kamatta.app.util.formatJstMonthDayTime
import jp.kamatta.app.util.formatJstTime
import jp.kamatta.app.util.splitJstDateTime

// ---------------------------------------------------------------------------
// sd07 イベント一覧: 絞り込みのチップ(fragment_events.xml btn4・btn5)
// ---------------------------------------------------------------------------

/** 外せる絞り込みの条件の種類。 */
enum class EventFilterPart { COLLEGE, DEPARTMENT, GRADE }

/** 絞り込みのチップ 1 つ(表示する文字と、押したら外す条件)。 */
data class EventFilterChip(val label: String, val part: EventFilterPart)

/** 絞り込みの条件を、外せるチップの並び(カレッジ・学科・学年の順)にする。 */
fun eventFilterChips(filter: PostFilter): List<EventFilterChip> = buildList {
    filter.college?.let { add(EventFilterChip(it, EventFilterPart.COLLEGE)) }
    if (filter.departmentId != null) {
        add(EventFilterChip(filter.departmentName ?: "学科", EventFilterPart.DEPARTMENT))
    }
    filter.grade?.let { add(EventFilterChip("${it}年", EventFilterPart.GRADE)) }
}

/** 条件を 1 つ外した絞り込み。学科はカレッジの中から選ぶので、カレッジを外すと学科も外す。 */
fun PostFilter.withoutPart(part: EventFilterPart): PostFilter = when (part) {
    EventFilterPart.COLLEGE -> copy(college = null, departmentId = null, departmentName = null)
    EventFilterPart.DEPARTMENT -> copy(departmentId = null, departmentName = null)
    EventFilterPart.GRADE -> copy(grade = null)
}

// ---------------------------------------------------------------------------
// sd08 イベント詳細: 情報の行・参加の欄・参加者の行・中止の注記
// ---------------------------------------------------------------------------

/** 情報の 1 行(見出し・値・右の札)。 */
data class EventInfoRow(val label: String, val value: String, val badge: String? = null)

/** 情報の行と、見出しの幅(4 文字の「申込締切」があれば 52dp、無ければ 36dp: fragment_event_detail.xml / _host.xml)。 */
data class EventInfoRows(val rows: List<EventInfoRow>, val labelWidthDp: Int)

/**
 * sd08 のイベント情報の行。
 * - 日時は「11/14 (金) 17:00〜19:00（16:30 開場）」(終了時刻は XML に無いが、仕様の項目なので残す)
 * - 主催者の画面では「主催」を出さず、申込締切は入れたときだけ出す(fragment_event_detail_host.xml)
 * - 定員は人数制限ありなら「60名（残り4名）」(中止したら残りは出さない)、なしなら「制限なし」(fragment_event_detail_open.xml)
 * - 申込締切を過ぎたら「締切済み」の札(fragment_event_detail_closed.xml)
 */
fun eventInfoRows(ev: EventDetailDto): EventInfoRows {
    val rows = buildList {
        val time = buildString {
            append(formatJstEventDateTime(ev.startsAt))
            append("〜")
            append(formatJstTime(ev.endsAt))
            ev.doorsOpenAt?.let { append("（${formatJstTime(it)} 開場）") }
        }
        add(EventInfoRow("日時", time))
        add(EventInfoRow("場所", ev.venueSummary()))
        if (!ev.isOrganizer) add(EventInfoRow("主催", ev.organizerDisplayName))
        val capacity = ev.capacity
        val capacityText = if (ev.hasCapacity && capacity != null) {
            val rest = ev.remainingCapacity
            "${capacity}名" + if (!ev.isCanceled && rest != null) "（残り${rest}名）" else ""
        } else {
            "制限なし"
        }
        add(EventInfoRow("定員", capacityText))
        val deadline = ev.entryDeadline
        if (deadline != null || !ev.isOrganizer) {
            add(
                EventInfoRow(
                    label = "申込締切",
                    value = deadline?.let(::formatJstEventDateTime) ?: "開始日時まで",
                    badge = if (ev.isEntryClosed && !ev.isCanceled) "締切済み" else null,
                ),
            )
        }
    }
    return EventInfoRows(rows, labelWidthDp = if (rows.any { it.label.length >= 4 }) 52 else 36)
}

/** 参加の欄の主ボタン。 */
enum class JoinPrimary { NONE, JOIN, JOINED, CLOSED }

/** 参加の欄(主ボタン・下の「参加を取り消す」・人数制限なしの注記)。 */
data class JoinSection(val primary: JoinPrimary, val showCancelLink: Boolean, val showNoCapacityNote: Boolean)

/**
 * sd08-17〜19 の参加の欄を、レイアウトの状態に合わせて出し分ける(既存の [JoinButtonState] から作る)。
 * - 参加中: 押せない「参加中」+ 文字だけの「参加を取り消す」(fragment_event_detail_joined.xml)
 * - 参加中で受付終了: 押せない「受付終了」+「参加を取り消す」(fragment_event_detail_closed.xml。締切の後も取り消せる)
 * - 未参加で人数制限なし: 「参加希望」+「人数制限はありません。いつでも取り消せます」(fragment_event_detail_open.xml)
 */
fun joinSection(state: EventDetailUiState): JoinSection {
    val ev = state.event ?: return JoinSection(JoinPrimary.NONE, showCancelLink = false, showNoCapacityNote = false)
    return when (state.joinButton) {
        JoinButtonState.HIDDEN -> JoinSection(JoinPrimary.NONE, showCancelLink = false, showNoCapacityNote = false)
        JoinButtonState.JOIN -> JoinSection(JoinPrimary.JOIN, showCancelLink = false, showNoCapacityNote = !ev.hasCapacity)
        JoinButtonState.CLOSED -> JoinSection(JoinPrimary.CLOSED, showCancelLink = false, showNoCapacityNote = false)
        JoinButtonState.CANCEL -> JoinSection(
            primary = if (ev.isEntryClosed) JoinPrimary.CLOSED else JoinPrimary.JOINED,
            showCancelLink = true,
            showNoCapacityNote = false,
        )
    }
}

/**
 * 参加者の行の文字。中止したら「56人が参加していました」、誰もいなければ「まだ参加者はいません」
 * (fragment_event_detail_host_canceled.xml / _host_empty.xml)、それ以外は [participantLabel]。
 */
fun eventParticipantText(ev: EventDetailDto): String = when {
    ev.isCanceled -> "${ev.participantCount}人が参加していました"
    ev.participantCount == 0L -> "まだ参加者はいません"
    else -> participantLabel(ev.hasCapacity, ev.capacity, ev.participantCount)
}

/**
 * 中止の枠の下の注記(主催者だけ。fragment_event_detail_host_canceled.xml の c_7a1c12 の 2 行)。
 * 中止日時が無ければ人数だけ書く。
 */
fun eventCanceledNotes(ev: EventDetailDto): List<String> {
    if (!ev.isCanceled || !ev.isOrganizer) return emptyList()
    val notified = "参加していた${ev.participantCount}人に通知しました" +
        (ev.canceledAt?.let { " · ${formatJstMonthDayTime(it)}" } ?: "")
    return listOf(notified, "片付ける場合は、イベント情報の … から削除できます")
}

/** 中止の確認の文言(fragment_event_host_cancel.xml)。 */
fun cancelEventDialogMessage(participantCount: Long): String =
    "参加中の${participantCount}人に、中止のお知らせが届きます。イベントは「中止」と表示されて残り、参加の受付は止まります。中止は取り消せません。"

/** 画面下の入力の帯で何を書いているか(sd08-66・88・106)。 */
sealed interface EventComposerTarget {
    data object Announcement : EventComposerTarget
    data object Question : EventComposerTarget
    data class Reply(val questionId: Long, val authorDisplayName: String) : EventComposerTarget
}

/** 入力の帯の題と、入力欄の薄い文字(fragment_event_detail_host_reply.xml「伊藤 蓮さんの質問に返信」「返信を入力」)。 */
fun eventComposerTexts(target: EventComposerTarget): Pair<String, String> = when (target) {
    EventComposerTarget.Announcement -> "参加者全員へのお知らせ" to "お知らせを入力"
    EventComposerTarget.Question -> "主催者への質問" to "質問を入力"
    is EventComposerTarget.Reply -> "${target.authorDisplayName}さんの質問に返信" to "返信を入力"
}

// ---------------------------------------------------------------------------
// sd09 イベント投稿・編集: 日付の表示
// ---------------------------------------------------------------------------

/** 日付欄の表示(`2026-11-18` → 「11/18 (水)」。fragment_event_new_filled.xml)。読めなければそのまま。 */
fun formatEventEditorDate(dateYmd: String): String {
    val d = JstDate.parse(dateYmd) ?: return dateYmd
    return "${d.month}/${d.day} (${d.dayOfWeekLabel()})"
}

/** 申込締切欄の表示(`2026-11-17 23:59` → 「11/17 (火) 23:59」)。空なら空、読めなければそのまま。 */
fun formatEventEditorDeadline(raw: String): String {
    if (raw.isBlank()) return ""
    val (date, time) = splitJstDateTime(raw) ?: return raw
    return "${formatEventEditorDate(date)} $time"
}

// ---------------------------------------------------------------------------
// 部品
// ---------------------------------------------------------------------------

/** 札の地の色の組(背景・文字)。 */
internal object EventBadgeColors {
    /** 「あなたが主催」(bg_r10_primary_container・on_primary_container)。 */
    val Host = KamattaColors.PrimaryContainer to KamattaColors.OnPrimaryContainer

    /** 詳細の「中止」(bg_r10_error_container・error_dark)。 */
    val Canceled = KamattaColors.ErrorContainer to KamattaColors.ErrorDark

    /** 「締切済み」(bg_r7_surface_variant・text_secondary)。 */
    val Closed = KamattaColors.SurfaceVariant to KamattaColors.TextSecondary
}

/** 詳細の題の横の札(11sp 太字・角丸 10・左右 9 上下 2。fragment_event_detail_host.xml「あなたが主催」)。 */
@Composable
internal fun EventTitleBadge(label: String, colors: Pair<Color, Color>, modifier: Modifier = Modifier) {
    Text(
        text = label,
        fontSize = KamattaTextSize.T11,
        fontWeight = FontWeight.Bold,
        color = colors.second,
        maxLines = 1,
        modifier = modifier
            .clip(RoundedCornerShape(10.dp))
            .background(colors.first)
            .padding(horizontal = 9.dp, vertical = 2.dp),
    )
}

/** 「参加中」(押せない。primary_container の地・primary の 2dp の線・角丸 12・高さ 48・15sp 太字 + ic_check)。 */
@Composable
internal fun JoinedIndicator(modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(12.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(shape)
            .background(KamattaColors.PrimaryContainer)
            .border(2.dp, KamattaColors.Primary, shape)
            .semantics { contentDescription = "参加中" }
            .padding(horizontal = 17.dp, vertical = 1.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("参加中", fontSize = KamattaTextSize.T15, fontWeight = FontWeight.Bold, color = KamattaColors.OnPrimaryContainer)
        Spacer(Modifier.width(6.dp))
        KamattaIcon(Res.drawable.ic_check, null, 18.dp, KamattaColors.OnPrimaryContainer)
    }
}

/** 空の枠(fragment_event_detail_host_empty.xml: 白地・border_strong の線・角丸 14・13sp。お知らせは内側 15・text_hint、質問は 25・text_secondary)。 */
@Composable
internal fun EventEmptyBox(text: String, padding: Dp, color: Color, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(14.dp)
    Text(
        text = text,
        fontSize = KamattaTextSize.T13,
        color = color,
        textAlign = TextAlign.Center,
        modifier = modifier
            .fillMaxWidth()
            .clip(shape)
            .background(KamattaColors.White)
            .border(1.dp, KamattaColors.BorderStrong, shape)
            .padding(padding),
    )
}

/**
 * 画面下の入力の帯(fragment_event_detail_host_reply.xml: 白・上に border の線・影 5・内側 12/7/12/10)。
 * 上の行は何への入力かと ✕(入力をやめる)、下の行は角丸 22 の入力欄(14sp・高さ 44)と 44dp の primary の丸の送信。
 */
@Composable
internal fun EventComposerBar(
    title: String,
    placeholder: String,
    value: String,
    onValueChange: (String) -> Unit,
    error: String?,
    sendEnabled: Boolean,
    onSend: () -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .shadow(5.dp)
            .background(KamattaColors.White)
            .topBorder(KamattaColors.Border)
            .padding(start = 12.dp, top = 7.dp, end = 12.dp, bottom = 10.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth().heightIn(min = 28.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(
                title,
                fontSize = KamattaTextSize.T12,
                color = KamattaColors.TextSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Box(
                modifier = Modifier
                    .minimumInteractiveComponentSize()
                    .size(width = 32.dp, height = 28.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .clickable(role = Role.Button, onClick = onClose)
                    .semantics { contentDescription = "入力をやめる" },
                contentAlignment = Alignment.Center,
            ) {
                KamattaIcon(Res.drawable.ic_close_16, null, 16.dp, KamattaColors.TextSecondary)
            }
        }
        Row(modifier = Modifier.padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            val shape = RoundedCornerShape(22.dp)
            BasicTextField(
                value = value,
                onValueChange = onValueChange,
                textStyle = LocalTextStyle.current.copy(fontSize = KamattaTextSize.T14, color = KamattaColors.TextPrimary),
                cursorBrush = SolidColor(KamattaColors.OnPrimaryContainer),
                maxLines = 5,
                modifier = Modifier.weight(1f).semantics { contentDescription = placeholder },
                decorationBox = { inner ->
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 44.dp)
                            .clip(shape)
                            .background(KamattaColors.White)
                            .border(1.dp, KamattaColors.BorderStrong, shape)
                            .padding(horizontal = 17.dp, vertical = 11.dp),
                        contentAlignment = Alignment.CenterStart,
                    ) {
                        if (value.isEmpty()) {
                            Text(placeholder, fontSize = KamattaTextSize.T14, color = KamattaColors.TextHint, maxLines = 1)
                        }
                        inner()
                    }
                },
            )
            Spacer(Modifier.width(8.dp))
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .background(if (sendEnabled) KamattaColors.Primary else KamattaColors.Border)
                    .clickable(enabled = sendEnabled, role = Role.Button, onClick = onSend)
                    .semantics { contentDescription = "送信" },
                contentAlignment = Alignment.Center,
            ) {
                KamattaIcon(
                    Res.drawable.ic_send,
                    null,
                    20.dp,
                    if (sendEnabled) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
                )
            }
        }
        // sd08-85・105・125: 本文が空・長すぎるときは欄の下に理由を出す
        error?.let { FieldError(it) }
    }
}

/**
 * プルダウンの見た目の欄(fragment_event_new.xml sp1: 入力欄と同じ白地・border_strong の線・角丸 12・高さ 48・15sp、
 * 右に ic_chevron_down_22。未選択は text_hint。エラーは error_field の地に error の線)。押すと [menu] を開く。
 */
@Composable
internal fun EventDropdownField(
    value: String?,
    placeholder: String,
    contentDescription: String,
    expanded: Boolean,
    onExpand: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    isError: Boolean = false,
    enabled: Boolean = true,
    menu: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(12.dp)
    Box(modifier = modifier) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .clip(shape)
                .background(if (isError) KamattaColors.ErrorField else KamattaColors.White)
                .border(1.dp, if (isError) KamattaColors.Error else KamattaColors.BorderStrong, shape)
                .clickable(enabled = enabled, role = Role.DropdownList, onClick = onExpand)
                .semantics { this.contentDescription = "$contentDescription：${value ?: placeholder}" }
                .padding(start = 15.dp, end = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = value ?: placeholder,
                fontSize = KamattaTextSize.T15,
                color = if (value != null && enabled) KamattaColors.TextPrimary else KamattaColors.TextHint,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(6.dp))
            KamattaIcon(Res.drawable.ic_chevron_down_22, null, 22.dp, KamattaColors.TextSecondary)
        }
        KamattaDropdownMenu(expanded = expanded, onDismiss = onDismiss, content = menu)
    }
}

/** チェックボックスの行(学科の公開先。20dp・角丸 5、選択中は primary の地に ic_check、未選択は白地に border_strong の線・高さ 48)。 */
@Composable
internal fun EventCheckboxRow(label: String, checked: Boolean, onToggle: () -> Unit, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(5.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(8.dp))
            .toggleable(value = checked, role = Role.Checkbox, onValueChange = { onToggle() })
            .padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(20.dp)
                .clip(shape)
                .background(if (checked) KamattaColors.Primary else KamattaColors.White)
                .border(1.dp, if (checked) KamattaColors.Primary else KamattaColors.BorderStrong, shape),
            contentAlignment = Alignment.Center,
        ) {
            if (checked) KamattaIcon(Res.drawable.ic_check, null, 14.dp, KamattaColors.TextPrimary)
        }
        Spacer(Modifier.width(10.dp))
        Text(label, fontSize = KamattaTextSize.T14, color = KamattaColors.TextPrimary)
    }
}
