package jp.kamatta.app.ui

// sd11〜sd14(カレンダー・予定の追加・編集・学内マップ・施設の投稿)で使う表示の関数と部品。
// 第 2 段 C で足した。2 画面以上で使うもの(選択ボタン・プルダウン・ピッカーの欄)は、後で KamattaComponents.kt へまとめる候補。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.ScheduleCategoryOption
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_check
import jp.kamatta.app.generated.resources.ic_chevron_down_22
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.formatJstTime
import jp.kamatta.app.util.jstDateFromUtcMidnightMillis
import jp.kamatta.app.util.parseIsoToJstDateTime
import jp.kamatta.app.util.toUtcMidnightMillis
import org.jetbrains.compose.resources.DrawableResource

// ---------------------------------------------------------------------------
// カテゴリの色
// ---------------------------------------------------------------------------

/** カテゴリの色の組: 丸・線の色 [main]、札・札の地 [container]、札の文字 [onContainer]。 */
internal data class CategoryColors(val main: Color, val container: Color, val onContainer: Color)

/** カテゴリ番号(1〜6)ごとの固定色(`colors.xml` の cat_*・`docs/product-specs/予定.md`)。 */
internal fun scheduleCategoryColor(categoryCode: Int): Color = scheduleCategoryColors(categoryCode).main

/**
 * カテゴリ番号ごとの色の組(`fragment_calendar.xml` の予定の行の札: 授業 c_e3f0fa/c_0b4f85・課題・試験 c_fbe9e0/c_8f3610・
 * イベント c_fff3d1/c_6b4800・プライベート c_f7e6f1/c_7d3567)。XML に例の無いバイトは success_container/success(cat_part_time と同じ緑)、
 * その他は surface_variant/text_secondary にした。
 */
internal fun scheduleCategoryColors(categoryCode: Int): CategoryColors = when (categoryCode) {
    ScheduleCategoryOption.CLASS.code -> CategoryColors(KamattaColors.CategoryClass, KamattaColors.CE3F0FA, KamattaColors.C0B4F85)
    ScheduleCategoryOption.ASSIGNMENT.code ->
        CategoryColors(KamattaColors.CategoryAssignment, KamattaColors.CFBE9E0, KamattaColors.C8F3610)
    ScheduleCategoryOption.EVENT.code -> CategoryColors(KamattaColors.CategoryEvent, KamattaColors.CFFF3D1, KamattaColors.C6B4800)
    ScheduleCategoryOption.PART_TIME.code ->
        CategoryColors(KamattaColors.CategoryPartTime, KamattaColors.SuccessContainer, KamattaColors.Success)
    ScheduleCategoryOption.PRIVATE.code -> CategoryColors(KamattaColors.CategoryPrivate, KamattaColors.CF7E6F1, KamattaColors.C7D3567)
    else -> CategoryColors(KamattaColors.CategoryOther, KamattaColors.SurfaceVariant, KamattaColors.TextSecondary)
}

/** 主催者が中止したイベント(event_status = 2)か。 */
internal fun CalendarDayEntry.isCanceledEvent(): Boolean = this is CalendarDayEntry.Event && item.eventStatus == 2

/**
 * 週表示の札の色(`fragment_calendar_week.xml`: 左 3dp の線・地・文字)。
 * イベントは primary / c_fff0b8 / c_6b4600、バイトは c_2f9e5b / success_container / success(XML の 2 種類)、
 * ほかのカテゴリは [scheduleCategoryColors]、中止のイベントは error / error_container / error_dark(「3限 休講」の札)。
 */
internal fun weekBlockColors(entry: CalendarDayEntry): CategoryColors = when {
    entry.isCanceledEvent() -> CategoryColors(KamattaColors.Error, KamattaColors.ErrorContainer, KamattaColors.ErrorDark)
    entry.categoryCode == ScheduleCategoryOption.EVENT.code ->
        CategoryColors(KamattaColors.Primary, KamattaColors.CFFF0B8, KamattaColors.C6B4600)
    entry.categoryCode == ScheduleCategoryOption.PART_TIME.code ->
        CategoryColors(KamattaColors.C2F9E5B, KamattaColors.SuccessContainer, KamattaColors.Success)
    else -> scheduleCategoryColors(entry.categoryCode)
}

// ---------------------------------------------------------------------------
// カレンダーの表示の文言
// ---------------------------------------------------------------------------

/** 予定の行の左の時刻の列(`fragment_calendar.xml`: 上 14sp「13:00」、下 11sp「〜14:00」)。終日は「終日」だけ。 */
internal fun dayEntryTimeLabels(entry: CalendarDayEntry): Pair<String, String?> =
    if (entry.allDay) {
        "終日" to null
    } else {
        formatJstTime(entry.startsAt) to "〜${formatJstTime(entry.endsAt)}"
    }

/** 予定の行の題名の下(「3号館 201 · 自分で追加」「中央図書館 3F 305 · 参加中」「中庭 · 主催者が中止しました」)。 */
internal fun dayEntrySubtitle(entry: CalendarDayEntry): String {
    val (place, status) = when (entry) {
        is CalendarDayEntry.Schedule -> entry.item.place to "自分で追加"
        is CalendarDayEntry.Event -> entry.item.place to when {
            entry.isCanceledEvent() -> "主催者が中止しました"
            entry.item.isParticipating -> "参加中"
            else -> entry.item.organizerDisplayName
        }
    }
    return if (place.isNullOrBlank()) status else "$place · $status"
}

/** 予定の行の右端の札(カテゴリ名。イベントは「イベント」)。 */
internal fun dayEntryCategoryLabel(entry: CalendarDayEntry): String = when (entry) {
    is CalendarDayEntry.Schedule -> entry.item.categoryLabel
    is CalendarDayEntry.Event -> ScheduleCategoryOption.EVENT.label
}

/** 予定一覧の見出し(「今日 11月12日（木）」)。 */
internal fun daySectionTitle(date: JstDate, today: JstDate): String {
    val prefix = if (date == today) "今日 " else ""
    return "$prefix${date.month}月${date.day}日（${date.dayOfWeekLabel()}）"
}

/** 予定一覧の見出しの件数(「予定 5件」・絞り込み中は「予定 1件 · 課題・試験のみ」)。 */
internal fun daySectionCount(count: Int, selectedCategory: Int?): String {
    val suffix = selectedCategory?.let { " · ${ScheduleCategoryOption.fromCode(it).label}のみ" }.orEmpty()
    return "予定 ${count}件$suffix"
}

/** 期間の題名(`fragment_calendar.xml`「2026年 11月」・`fragment_calendar_week.xml`「2026年 11月9日〜15日」。[year] は小さく灰色)。 */
internal data class PeriodTitle(val year: String, val rest: String)

/** 月表示の題名。 */
internal fun monthPeriodTitle(year: Int, month: Int): PeriodTitle = PeriodTitle("${year}年", "${month}月")

/** 日曜 [sunday] から始まる週の題名。月をまたぐと「11月29日〜12月5日」。 */
internal fun weekPeriodTitle(sunday: JstDate): PeriodTitle {
    val saturday = sunday.plusDays(6)
    val end = if (saturday.month == sunday.month) "${saturday.day}日" else "${saturday.month}月${saturday.day}日"
    return PeriodTitle("${sunday.year}年", "${sunday.month}月${sunday.day}日〜$end")
}

/** ピッカーの欄に出す日付(`fragment_calendar_new.xml`「11/12 (木)」)。`YYYY-MM-DD` でなければ null。 */
internal fun formatPickerDate(isoDate: String): String? {
    val date = JstDate.parse(isoDate) ?: return null
    return "${date.month}/${date.day} (${date.dayOfWeekLabel()})"
}

// ---------------------------------------------------------------------------
// 学内マップの表示の文言
// ---------------------------------------------------------------------------

/** 学内マップの利用予定の行の時刻(`fragment_map.xml`「13:00」)。今日でなければ「12/24 13:00」。 */
internal fun mapEntryTimeLabel(startsAtIso: String, today: JstDate): String {
    val dt = parseIsoToJstDateTime(startsAtIso) ?: return startsAtIso
    return if (dt.date == today) dt.timeText() else "${dt.date.month}/${dt.date.day} ${dt.timeText()}"
}

/** 共有施設の今の混雑の札(`fragment_map_shared.xml`「空いている」)。まだ誰も選んでいなければ「未集計」。 */
internal fun congestionBadgeLabel(currentLevelLabel: String?): String = currentLevelLabel ?: "未集計"

// ---------------------------------------------------------------------------
// 部品(共通へまとめる候補)
// ---------------------------------------------------------------------------

/**
 * 2〜5 択の選択ボタン(`fragment_post_free.xml` btn2・btn3「建物の中 / 屋外」、`fragment_map.xml` btn13〜「1F」)。
 * 高さ 48・角丸 12・太字。選択中は primary の地に text_primary、未選択は primary_container の地に on_primary_container。
 * 親の計画の `ChoiceButton` / `ModeButton` の候補。
 */
@Composable
internal fun SegmentChoiceButton(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    fontSize: TextUnit = KamattaTextSize.T14,
) {
    Box(
        modifier = modifier
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (selected) KamattaColors.Primary else KamattaColors.PrimaryContainer)
            .clickable(role = Role.RadioButton, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            fontSize = fontSize,
            fontWeight = FontWeight.Bold,
            color = if (selected) KamattaColors.TextPrimary else KamattaColors.OnPrimaryContainer,
            maxLines = 1,
        )
    }
}

/**
 * 予定のカテゴリの 1 つ(`fragment_calendar_new.xml` btn2〜7: 高さ 44・角丸 12)。
 * 未選択は白地にカテゴリ色の線と丸 10dp + 13sp、選択中はカテゴリ色の地に白のチェック 14dp + 白の太字。
 * 親の計画の `CategoryButton` の候補。
 */
@Composable
internal fun ScheduleCategoryButton(
    label: String,
    color: Color,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(12.dp)
    Row(
        modifier = modifier
            .heightIn(min = 44.dp)
            .clip(shape)
            .background(if (selected) color else KamattaColors.White)
            .border(1.dp, color, shape)
            .clickable(role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 5.dp, vertical = 1.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (selected) {
            KamattaIcon(Res.drawable.ic_check, null, 14.dp, KamattaColors.White)
        } else {
            Box(modifier = Modifier.size(10.dp).clip(CircleShape).background(color))
        }
        Spacer(modifier = Modifier.width(6.dp))
        Text(
            text = label,
            fontSize = KamattaTextSize.T13,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
            color = if (selected) KamattaColors.White else KamattaColors.TextPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * カレンダーのカテゴリの絞り込み(`fragment_calendar.xml` btn6〜12・`fragment_calendar_filter.xml`: 高さ 36・角丸 18・左右 15・13sp)。
 * 未選択は白地に c_d5d9e3 の線と丸 8dp、選択中はカテゴリ色の地に白の丸 + 白の太字(「すべて」は text_primary の地で丸なし)。
 * 親の計画の `CategoryChip` の候補。
 */
@Composable
internal fun ScheduleCategoryChip(
    label: String,
    selected: Boolean,
    selectedColor: Color,
    dotColor: Color?,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(18.dp)
    Row(
        modifier = Modifier
            .heightIn(min = 36.dp)
            .clip(shape)
            .background(if (selected) selectedColor else KamattaColors.White)
            .border(1.dp, if (selected) selectedColor else KamattaColors.CD5D9E3, shape)
            .clickable(role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 15.dp, vertical = 1.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (dotColor != null) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(if (selected) KamattaColors.White else dotColor),
            )
            Spacer(modifier = Modifier.width(6.dp))
        }
        Text(
            text = label,
            fontSize = KamattaTextSize.T13,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
            color = if (selected) KamattaColors.White else KamattaColors.TextPrimary,
            maxLines = 1,
        )
    }
}

/**
 * 入力欄の見出しに色違いの注記を続ける(`fragment_calendar_new.xml`「タイトル」+ error の「*」、「場所」+ text_secondary の「（任意）」、
 * `fragment_post_free.xml`「ひとこと」+ error_dark の「（必須）」)。13sp 太字・text_primary。
 */
@Composable
internal fun FieldLabelWithNote(
    text: String,
    note: String,
    noteColor: Color,
    modifier: Modifier = Modifier,
) {
    Text(
        text = buildAnnotatedString {
            append(text)
            withStyle(SpanStyle(color = noteColor)) { append(note) }
        },
        fontSize = KamattaTextSize.T13,
        fontWeight = FontWeight.Bold,
        color = KamattaColors.TextPrimary,
        modifier = modifier,
    )
}

/** 入力欄の形の土台(白地・border_strong の線・角丸 12・高さ 48・左右 15。エラーは error_field の地に error の線)。 */
private fun Modifier.fieldFrame(isError: Boolean): Modifier {
    val shape = RoundedCornerShape(12.dp)
    return this
        .fillMaxWidth()
        .heightIn(min = 48.dp)
        .clip(shape)
        .background(if (isError) KamattaColors.ErrorField else KamattaColors.White)
        .border(1.dp, if (isError) KamattaColors.Error else KamattaColors.BorderStrong, shape)
}

/**
 * 押すとピッカーを開く欄(`fragment_calendar_new.xml` et2〜et5: `inputType=none`・右に 18dp のアイコン、
 * `fragment_post_free.xml` et2〜et4)。[text] が空なら [placeholder] を text_hint で出す。
 */
@Composable
internal fun PickerField(
    text: String,
    placeholder: String,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    isError: Boolean = false,
    trailingIcon: DrawableResource? = null,
    centered: Boolean = false,
) {
    Row(
        modifier = modifier
            .fieldFrame(isError)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { this.contentDescription = "$contentDescription ${text.ifEmpty { placeholder }}" }
            .padding(start = 15.dp, end = if (trailingIcon != null) 12.dp else 15.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = text.ifEmpty { placeholder },
            fontSize = KamattaTextSize.T15,
            color = if (text.isEmpty()) KamattaColors.TextHint else KamattaColors.TextPrimary,
            maxLines = 1,
            textAlign = if (centered) TextAlign.Center else TextAlign.Start,
            modifier = Modifier.weight(1f),
        )
        if (trailingIcon != null) {
            Spacer(Modifier.width(9.dp))
            KamattaIcon(trailingIcon, null, 18.dp, KamattaColors.TextSecondary)
        }
    }
}

/**
 * プルダウン(`fragment_post_free.xml` sp1・sp2: 入力欄の形・右に ic_chevron_down_22・未選択は text_secondary の「選択してください」)。
 * 押すと欄と同じ幅のメニューで [options] を出し、選んだ番号を [onSelect] に渡す。
 */
@Composable
internal fun DropdownSelectField(
    selectedText: String?,
    placeholder: String,
    options: List<String>,
    onSelect: (Int) -> Unit,
    contentDescription: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    var expanded by remember { mutableStateOf(false) }
    var fieldWidthPx by remember { mutableStateOf(0) }
    val density = LocalDensity.current
    Box(modifier = modifier) {
        Row(
            modifier = Modifier
                .fieldFrame(isError = false)
                .onSizeChanged { fieldWidthPx = it.width }
                .clickable(enabled = enabled && options.isNotEmpty(), role = Role.DropdownList) { expanded = true }
                .semantics { this.contentDescription = "$contentDescription ${selectedText ?: placeholder}" }
                .padding(start = 15.dp, end = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = selectedText ?: placeholder,
                fontSize = KamattaTextSize.T15,
                color = if (selectedText == null) KamattaColors.TextSecondary else KamattaColors.TextPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(7.dp))
            KamattaIcon(Res.drawable.ic_chevron_down_22, null, 22.dp, KamattaColors.TextSecondary)
        }
        KamattaDropdownMenu(
            expanded = expanded,
            onDismiss = { expanded = false },
            modifier = if (fieldWidthPx > 0) Modifier.width(with(density) { fieldWidthPx.toDp() }) else Modifier,
        ) {
            options.forEachIndexed { index, label ->
                KamattaMenuItem(
                    label = label,
                    onClick = {
                        expanded = false
                        onSelect(index)
                    },
                )
            }
        }
    }
}

/** 日付のピッカー(Material3 の DatePicker)。[initial] が null なら未選択で開く。 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun KamattaDatePickerDialog(
    initial: JstDate?,
    onDismiss: () -> Unit,
    onConfirm: (JstDate) -> Unit,
) {
    val pickerState = rememberDatePickerState(initialSelectedDateMillis = initial?.toUtcMidnightMillis())
    DatePickerDialog(
        onDismissRequest = onDismiss,
        confirmButton = {
            TextButton(
                onClick = { pickerState.selectedDateMillis?.let { onConfirm(jstDateFromUtcMidnightMillis(it)) } },
                enabled = pickerState.selectedDateMillis != null,
            ) {
                Text("決定", fontWeight = FontWeight.Bold)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("キャンセル") }
        },
    ) {
        DatePicker(state = pickerState)
    }
}

/** 時刻のピッカー(Material3 の TimePicker・24 時間)。 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun KamattaTimePickerDialog(
    title: String,
    initialHour: Int,
    initialMinute: Int,
    onDismiss: () -> Unit,
    onConfirm: (hour: Int, minute: Int) -> Unit,
) {
    val pickerState = rememberTimePickerState(initialHour = initialHour, initialMinute = initialMinute, is24Hour = true)
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title, fontWeight = FontWeight.Bold) },
        text = {
            Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                TimePicker(state = pickerState)
            }
        },
        confirmButton = {
            TextButton(onClick = { onConfirm(pickerState.hour, pickerState.minute) }) {
                Text("決定", fontWeight = FontWeight.Bold)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("キャンセル") }
        },
    )
}

/** 学内マップで端末の戻るを押したときにすること。 */
internal enum class MapBackAction { CloseMenu, CloseSheet, None }

/**
 * 学内マップの端末の戻る(Android の戻るボタン・ジェスチャー)の行き先。
 * 長押しのメニューが開いていればメニューだけを閉じ、建物・屋外のシートが開いていればシートを閉じる。
 * どちらも無ければ [MapBackAction.None](受けずに、アプリの既定の戻るに任せる)。
 */
internal fun mapBackAction(menuOpen: Boolean, selection: MapSelection): MapBackAction = when {
    menuOpen -> MapBackAction.CloseMenu
    selection != MapSelection.None -> MapBackAction.CloseSheet
    else -> MapBackAction.None
}
