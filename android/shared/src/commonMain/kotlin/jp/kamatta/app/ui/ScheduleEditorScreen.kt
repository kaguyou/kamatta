package jp.kamatta.app.ui

// sd12 予定の追加・編集画面
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.SCHEDULE_MEMO_MAX_LENGTH
import jp.kamatta.app.data.ScheduleCategoryOption
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_calendar_18
import jp.kamatta.app.generated.resources.ic_clock_18
import jp.kamatta.app.generated.resources.ic_delete
import jp.kamatta.app.generated.resources.ic_delete_16
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.formatHourMinute
import jp.kamatta.app.util.parseHourMinute
import kotlinx.coroutines.launch

/**
 * sd12 予定の追加・編集画面(`fragment_calendar_new.xml` / `fragment_calendar_edit.xml`)。
 */
@Composable
fun ScheduleEditorScreen(
    presenter: ScheduleEditorPresenter,
    onClose: () -> Unit,
    onSavedOrDeleted: () -> Unit,
    onSessionExpired: () -> Unit,
) {
    val state by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()
    var showDeleteDialog by remember { mutableStateOf(false) }
    // 開いているピッカー(日付・時刻の欄を押すと開く。fragment_calendar_new.xml の inputType=none)
    var picker by remember { mutableStateOf<SchedulePicker?>(null) }

    LaunchedEffect(presenter) {
        presenter.loadIfEditing()
    }

    LaunchedEffect(state.sessionExpired) {
        if (state.sessionExpired) {
            onSessionExpired()
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(KamattaColors.Background),
    ) {
        // ヘッダー(fragment_calendar_new.xml btn1: ✕ + 「予定を追加」/「予定を編集」)
        BackTopBar(
            title = if (state.isEditMode) "予定を編集" else "予定を追加",
            onBack = { if (!state.isSubmitting && !state.isDeleting) onClose() },
            close = true,
        )

        if (state.isLoading) {
            LoadingBox(modifier = Modifier.weight(1f).fillMaxWidth())
        } else {
            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(start = 16.dp, top = 14.dp, end = 16.dp, bottom = 20.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                // タイトル(必須)
                Column {
                    FieldLabelWithNote("タイトル", "*", KamattaColors.Error)
                    KamattaTextField(
                        value = state.title,
                        onValueChange = { presenter.updateTitle(it) },
                        placeholder = "例：情報処理 レポート提出",
                        isError = state.titleError != null,
                        contentDescription = "タイトル",
                        modifier = Modifier.padding(top = 6.dp),
                    )
                    state.titleError?.let { err -> FieldError(err) }
                }

                // カテゴリ(固定 6 種: ADR-0029・sd12-8〜9)
                Column {
                    FieldLabelWithNote("カテゴリ", "*", KamattaColors.Error)
                    Column(
                        modifier = Modifier.padding(top = 6.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        ScheduleCategoryOption.entries.chunked(3).forEach { rowItems ->
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                rowItems.forEach { opt ->
                                    ScheduleCategoryButton(
                                        label = opt.label,
                                        color = scheduleCategoryColor(opt.code),
                                        selected = state.category == opt.code,
                                        onClick = { presenter.selectCategory(opt.code) },
                                        modifier = Modifier.weight(1f),
                                    )
                                }
                            }
                        }
                    }
                }

                // 終日トグル(sd12-10〜12。白・border_strong の線・角丸 12・高さ 52)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 52.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(KamattaColors.White)
                        .border(1.dp, KamattaColors.BorderStrong, RoundedCornerShape(12.dp))
                        .padding(horizontal = 15.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        "終日",
                        fontSize = KamattaTextSize.T14,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        modifier = Modifier.weight(1f),
                    )
                    // MaterialSwitch sw1(オンは primary の地)
                    Switch(
                        checked = state.allDay,
                        onCheckedChange = { presenter.toggleAllDay(it) },
                        colors = SwitchDefaults.colors(
                            checkedTrackColor = KamattaColors.Primary,
                            checkedThumbColor = KamattaColors.White,
                            checkedBorderColor = KamattaColors.Primary,
                            uncheckedTrackColor = KamattaColors.Border,
                            uncheckedThumbColor = KamattaColors.White,
                            uncheckedBorderColor = KamattaColors.Border,
                        ),
                        modifier = Modifier.semantics { contentDescription = "終日" },
                    )
                }

                // 開始日時(日付の欄 + 幅 116 の時刻の欄。押すとピッカー)
                Column {
                    FieldLabel("開始")
                    DateTimePickerRow(
                        dateText = state.startDateText,
                        timeText = state.startTimeText,
                        showTime = !state.allDay,
                        isError = false,
                        dateDescription = "開始日",
                        timeDescription = "開始時刻",
                        onPickDate = { picker = SchedulePicker.StartDate },
                        onPickTime = { picker = SchedulePicker.StartTime },
                    )
                }

                // 終了日時(時刻の誤りは終了の欄を赤くし、下に出す: fragment_calendar_new_error.xml)
                Column {
                    FieldLabel("終了")
                    DateTimePickerRow(
                        dateText = state.endDateText,
                        timeText = state.endTimeText,
                        showTime = !state.allDay,
                        isError = state.timeError != null,
                        dateDescription = "終了日",
                        timeDescription = "終了時刻",
                        onPickDate = { picker = SchedulePicker.EndDate },
                        onPickTime = { picker = SchedulePicker.EndTime },
                    )
                    state.timeError?.let { err -> FieldError(err) }
                }

                // 場所(任意)
                Column {
                    FieldLabelWithNote("場所", "（任意）", KamattaColors.TextSecondary)
                    KamattaTextField(
                        value = state.place,
                        onValueChange = { presenter.updatePlace(it) },
                        placeholder = "例：3号館 201",
                        contentDescription = "場所",
                        modifier = Modifier.padding(top = 6.dp),
                    )
                }

                // メモ(任意)
                Column {
                    FieldLabelWithNote("メモ", "（任意）", KamattaColors.TextSecondary)
                    KamattaTextField(
                        value = state.memo,
                        onValueChange = { presenter.updateMemo(it) },
                        placeholder = "持ち物や連絡事項など",
                        singleLine = false,
                        minHeight = 96.dp,
                        contentDescription = "メモ",
                        modifier = Modifier.padding(top = 6.dp),
                    )
                    FieldHelper("${SCHEDULE_MEMO_MAX_LENGTH}文字まで")
                }

                state.validationError?.let { err -> FieldError(err) }
                state.errorMessage?.let { err -> ErrorBanner(err) }
            }

            // 下部アクションバー(白・上に divider の線・上 11 下 22。編集は「この予定を削除」+「保存する」)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(KamattaColors.White)
                    .topBorder(KamattaColors.Divider)
                    .padding(start = 16.dp, top = if (state.isEditMode) 7.dp else 11.dp, end = 16.dp, bottom = 22.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                if (state.isEditMode) {
                    IconCountButton(
                        icon = Res.drawable.ic_delete_16,
                        text = "この予定を削除",
                        onClick = { if (!state.isSubmitting && !state.isDeleting) showDeleteDialog = true },
                        contentDescription = "この予定を削除",
                        tint = KamattaColors.Error,
                        iconSize = 16.dp,
                        minHeight = 40.dp,
                    )
                    Spacer(modifier = Modifier.height(4.dp))
                }
                KamattaButton(
                    text = when {
                        state.isSubmitting -> "保存中..."
                        state.isEditMode -> "保存する"
                        else -> "追加する"
                    },
                    onClick = {
                        scope.launch {
                            if (presenter.submit()) {
                                onSavedOrDeleted()
                            }
                        }
                    },
                    enabled = !state.isSubmitting && !state.isDeleting,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }

    when (val p = picker) {
        SchedulePicker.StartDate, SchedulePicker.EndDate -> {
            val isStart = p == SchedulePicker.StartDate
            KamattaDatePickerDialog(
                initial = JstDate.parse(if (isStart) state.startDateText else state.endDateText),
                onDismiss = { picker = null },
                onConfirm = { date ->
                    picker = null
                    if (isStart) presenter.updateStartDate(date.toIsoDate()) else presenter.updateEndDate(date.toIsoDate())
                },
            )
        }
        SchedulePicker.StartTime, SchedulePicker.EndTime -> {
            val isStart = p == SchedulePicker.StartTime
            val (h, m) = parseHourMinute(if (isStart) state.startTimeText else state.endTimeText) ?: (10 to 0)
            KamattaTimePickerDialog(
                title = if (isStart) "開始時刻" else "終了時刻",
                initialHour = h,
                initialMinute = m,
                onDismiss = { picker = null },
                onConfirm = { hour, minute ->
                    picker = null
                    val text = formatHourMinute(hour, minute)
                    if (isStart) presenter.updateStartTime(text) else presenter.updateEndTime(text)
                },
            )
        }
        null -> Unit
    }

    if (showDeleteDialog) {
        KamattaDialog(
            title = "予定を削除しますか？",
            message = "この予定を削除します。元に戻せません。",
            icon = Res.drawable.ic_delete,
            confirmText = "削除する",
            confirmEnabled = !state.isDeleting,
            onConfirm = {
                scope.launch {
                    if (presenter.deleteEditingSchedule()) {
                        showDeleteDialog = false
                        onSavedOrDeleted()
                    }
                }
            },
            onDismiss = { if (!state.isDeleting) showDeleteDialog = false },
        )
    }
}

/** どのピッカーを開いているか。 */
private enum class SchedulePicker { StartDate, StartTime, EndDate, EndTime }

/** 日付の欄(残りの幅・ic_calendar_18)と時刻の欄(幅 116・ic_clock_18)を間 8 で並べる。日付は「11/12 (木)」で出す。 */
@Composable
private fun DateTimePickerRow(
    dateText: String,
    timeText: String,
    showTime: Boolean,
    isError: Boolean,
    dateDescription: String,
    timeDescription: String,
    onPickDate: () -> Unit,
    onPickTime: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        PickerField(
            text = formatPickerDate(dateText) ?: dateText,
            placeholder = "日付を選ぶ",
            contentDescription = dateDescription,
            onClick = onPickDate,
            isError = isError,
            trailingIcon = Res.drawable.ic_calendar_18,
            modifier = Modifier.weight(1f),
        )
        if (showTime) {
            PickerField(
                text = timeText,
                placeholder = "時刻",
                contentDescription = timeDescription,
                onClick = onPickTime,
                isError = isError,
                trailingIcon = Res.drawable.ic_clock_18,
                modifier = Modifier.width(116.dp),
            )
        }
    }
}
