package jp.kamatta.app.ui

// sd09 イベント投稿・編集画面(fragment_event_new.xml / fragment_event_edit.xml。部屋の欄は product-specs/施設.md により置かず、施設から選ぶ)。
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberTimePickerState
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.EventVenueTypeOption
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.parseHourMinute
import jp.kamatta.app.util.toUtcMidnightMillis
import kotlinx.coroutines.launch

private enum class ActiveEventPicker {
    DATE,
    START_TIME,
    END_TIME,
    DOORS_OPEN_TIME,
    DEADLINE_DATE,
    DEADLINE_TIME,
}

@Composable
fun EventEditorScreen(
    presenter: EventEditorPresenter,
    onBack: () -> Unit,
    onSaved: () -> Unit,
    onSessionExpired: () -> Unit,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()
    var activePicker by remember { mutableStateOf<ActiveEventPicker?>(null) }

    LaunchedEffect(presenter) { presenter.loadInitial() }
    LaunchedEffect(ui.sessionExpired) { if (ui.sessionExpired) onSessionExpired() }

    when (activePicker) {
        ActiveEventPicker.DATE -> {
            EventDatePickerDialog(
                initialSelectedDateMillis = JstDate.parse(ui.dateText)?.toUtcMidnightMillis(),
                onDismiss = { activePicker = null },
                onConfirm = { millis ->
                    presenter.selectDateMillis(millis)
                    activePicker = null
                },
            )
        }
        ActiveEventPicker.START_TIME -> {
            val (h, m) = parseHourMinute(ui.startTimeText) ?: (17 to 0)
            EventTimePickerDialog(
                title = "開始時刻を選択",
                initialHour = h,
                initialMinute = m,
                onDismiss = { activePicker = null },
                onConfirm = { hour, minute ->
                    presenter.selectStartTime(hour, minute)
                    activePicker = null
                },
            )
        }
        ActiveEventPicker.END_TIME -> {
            val (h, m) = parseHourMinute(ui.endTimeText) ?: (19 to 0)
            EventTimePickerDialog(
                title = "終了時刻を選択",
                initialHour = h,
                initialMinute = m,
                onDismiss = { activePicker = null },
                onConfirm = { hour, minute ->
                    presenter.selectEndTime(hour, minute)
                    activePicker = null
                },
            )
        }
        ActiveEventPicker.DOORS_OPEN_TIME -> {
            val (h, m) = parseHourMinute(ui.doorsOpenText)
                ?: parseHourMinute(ui.startTimeText)
                ?: (16 to 30)
            EventTimePickerDialog(
                title = "開場時刻を選択",
                initialHour = h,
                initialMinute = m,
                onDismiss = { activePicker = null },
                onConfirm = { hour, minute ->
                    presenter.selectDoorsOpenTime(hour, minute)
                    activePicker = null
                },
            )
        }
        ActiveEventPicker.DEADLINE_DATE -> {
            val initialMillis = JstDate.parse(ui.deadlineDateText)?.toUtcMidnightMillis()
                ?: JstDate.parse(ui.dateText)?.toUtcMidnightMillis()
            EventDatePickerDialog(
                initialSelectedDateMillis = initialMillis,
                onDismiss = { activePicker = null },
                onConfirm = { millis ->
                    presenter.selectDeadlineDateMillis(millis)
                    activePicker = null
                },
            )
        }
        ActiveEventPicker.DEADLINE_TIME -> {
            val (h, m) = parseHourMinute(ui.deadlineTimeText) ?: (23 to 59)
            EventTimePickerDialog(
                title = "申込締切時刻を選択",
                initialHour = h,
                initialMinute = m,
                onDismiss = { activePicker = null },
                onConfirm = { hour, minute ->
                    presenter.selectDeadlineTime(hour, minute)
                    activePicker = null
                },
            )
        }
        null -> Unit
    }

    Column(modifier = Modifier.fillMaxSize().background(KamattaColors.Background)) {
        Surface(color = KamattaColors.Surface) {
            Column {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(onClick = onBack) {
                        Text("戻る", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                    }
                    // sd09-13・17: 見出し
                    Text(ui.heading, fontSize = 18.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        }

        if (ui.isLoading) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
            return@Column
        }
        ui.cannotEditMessage?.let { msg ->
            // sd09-12: 編集できないことを表示し、前の画面へ戻る
            Column(
                modifier = Modifier.fillMaxSize().padding(24.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(msg, fontWeight = FontWeight.Bold, color = KamattaColors.TextSecondary)
                TextButton(onClick = onBack) { Text("前の画面へ戻る") }
            }
            return@Column
        }

        Column(
            modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            ui.errorMessage?.let {
                Surface(shape = RoundedCornerShape(10.dp), color = KamattaColors.ErrorContainer) {
                    Text(it, fontSize = 13.sp, color = KamattaColors.ErrorDark, modifier = Modifier.fillMaxWidth().padding(12.dp))
                }
            }

            // sd09-20〜23: カバー画像(任意。選んだ画像または登録済み画像を枠いっぱいに表示する)
            Label("カバー画像", required = false)
            if (ui.showsCover) {
                KamattaAsyncImage(
                    rawUrl = ui.existingCoverUrl,
                    localBytes = ui.newCover?.bytes,
                    contentDescription = "カバー画像のプレビュー",
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(176.dp)
                        .clip(RoundedCornerShape(12.dp)),
                    fallbackText = "カバー画像を読み込めませんでした",
                )
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = when {
                        ui.newCover != null -> "選んだ画像: ${ui.newCover?.fileName}"
                        ui.showsCover -> "登録済みの画像"
                        else -> "横長（16:9）の画像がおすすめです"
                    },
                    fontSize = 13.sp,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = { scope.launch { presenter.pickCover() } }) {
                    Text(if (ui.showsCover) "変更" else "カバー画像を追加")
                }
                if (ui.showsCover) {
                    TextButton(onClick = presenter::removeCover) { Text("×", color = KamattaColors.Error) }
                }
            }

            Label("イベント名", required = true)
            Field(ui.title, presenter::updateTitle, "例：新歓交流会", ui.fieldErrors[EventField.TITLE])

            Label("主催者の表示名", required = false)
            Field(
                ui.organizerDisplayName,
                presenter::updateOrganizerDisplayName,
                "例：ITカレッジ 学生会",
                null,
                help = "空欄の場合はあなたの名前で表示されます",
            )

            Label("日付", required = true)
            PickerField(
                value = ui.dateText,
                placeholder = "日付を選択",
                error = ui.fieldErrors[EventField.DATE],
                onClick = { activePicker = ActiveEventPicker.DATE },
            )

            Label("開催時間", required = true)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.Top) {
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = ui.startTimeText,
                        placeholder = "開始時刻を選択",
                        error = ui.fieldErrors[EventField.START],
                        onClick = { activePicker = ActiveEventPicker.START_TIME },
                    )
                }
                Text("〜", modifier = Modifier.padding(top = 14.dp))
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = ui.endTimeText,
                        placeholder = "終了時刻を選択",
                        error = ui.fieldErrors[EventField.END],
                        onClick = { activePicker = ActiveEventPicker.END_TIME },
                    )
                }
            }

            Label("開場時刻", required = false)
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = ui.doorsOpenText,
                        placeholder = "未設定（タップして選択）",
                        error = ui.fieldErrors[EventField.DOORS_OPEN],
                        onClick = { activePicker = ActiveEventPicker.DOORS_OPEN_TIME },
                    )
                }
                if (ui.doorsOpenText.isNotBlank()) {
                    TextButton(onClick = presenter::clearDoorsOpen) {
                        Text("クリア", fontSize = 13.sp, color = KamattaColors.TextSecondary)
                    }
                }
            }

            // 開催形式(product-specs/イベント.md。初期値は学内)
            Label("場所", required = true)
            Row(verticalAlignment = Alignment.CenterVertically) {
                EventVenueTypeOption.entries.forEach { type ->
                    RadioButton(selected = ui.venueType == type, onClick = { presenter.selectVenueType(type) })
                    Text(type.label, fontSize = 14.sp)
                }
            }
            if (ui.venueType == EventVenueTypeOption.ON_CAMPUS) {
                FacilitySelector(ui, presenter)
            } else {
                Field(
                    ui.place,
                    presenter::updatePlace,
                    if (ui.venueType == EventVenueTypeOption.ONLINE) "使うものや URL" else "開催場所",
                    ui.fieldErrors[EventField.PLACE],
                )
            }

            // 公開範囲(初期値: 学内全体)
            Label("公開範囲", required = false)
            Row(verticalAlignment = Alignment.CenterVertically) {
                RadioButton(selected = ui.visibility == "whole_campus", onClick = presenter::setVisibilityWholeCampus)
                Text("学内全体", fontSize = 14.sp)
                RadioButton(
                    selected = ui.visibility == "selected_departments",
                    onClick = presenter::setVisibilitySelectedDepartments,
                )
                Text("選んだ学科だけ", fontSize = 14.sp)
            }
            if (ui.visibility == "selected_departments") {
                ui.departments.forEach { d ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(
                            checked = d.departmentId in ui.selectedDepartmentIds,
                            onCheckedChange = { presenter.toggleDepartment(d.departmentId) },
                        )
                        Text("${d.college} ${d.departmentName}", fontSize = 13.sp)
                    }
                }
                ui.fieldErrors[EventField.VISIBILITY]?.let { ErrorText(it) }
            }

            // sd09-15・24〜26: 人数制限(編集では押せない)
            Label("人数制限", required = false)
            Row(verticalAlignment = Alignment.CenterVertically) {
                RadioButton(selected = !ui.hasCapacity, onClick = { presenter.setHasCapacity(false) }, enabled = !ui.isEdit)
                Text("なし", fontSize = 14.sp)
                RadioButton(selected = ui.hasCapacity, onClick = { presenter.setHasCapacity(true) }, enabled = !ui.isEdit)
                Text("あり", fontSize = 14.sp)
            }
            if (ui.hasCapacity) {
                Field(
                    ui.capacityText,
                    presenter::updateCapacity,
                    "定員（人）",
                    ui.fieldErrors[EventField.CAPACITY],
                    // sd09-16: 現在の参加人数より少なくできない
                    help = if (ui.isEdit) "現在の参加人数（${ui.currentParticipantCount}人）より少なくできません" else null,
                )
            }

            Label("申込締切", required = false)
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = ui.deadlineDateText,
                        placeholder = "日付を選択",
                        error = null,
                        isErrorBorder = ui.fieldErrors[EventField.DEADLINE] != null,
                        onClick = { activePicker = ActiveEventPicker.DEADLINE_DATE },
                    )
                }
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = ui.deadlineTimeText,
                        placeholder = "時刻を選択",
                        error = null,
                        isErrorBorder = ui.fieldErrors[EventField.DEADLINE] != null,
                        onClick = { activePicker = ActiveEventPicker.DEADLINE_TIME },
                    )
                }
                if (ui.deadlineText.isNotBlank()) {
                    TextButton(onClick = presenter::clearDeadline) {
                        Text("クリア", fontSize = 13.sp, color = KamattaColors.TextSecondary)
                    }
                }
            }
            ui.fieldErrors[EventField.DEADLINE]?.let { ErrorText(it) } ?: Text(
                text = "未設定の場合は開始日時まで受け付けます",
                fontSize = 12.sp,
                color = KamattaColors.TextSecondary,
            )

            Label("説明", required = false)
            Field(
                ui.description,
                presenter::updateDescription,
                "内容・持ち物・対象（例：新入生向け）などを書いてください",
                ui.fieldErrors[EventField.DESCRIPTION],
                singleLine = false,
            )

            Button(
                onClick = { scope.launch { if (presenter.submit()) onSaved() } },
                enabled = !ui.isSubmitting,
                modifier = Modifier.fillMaxWidth().height(48.dp),
                shape = RoundedCornerShape(12.dp),
                colors = ButtonDefaults.buttonColors(containerColor = KamattaColors.Primary, contentColor = KamattaColors.TextPrimary),
            ) {
                Text(if (ui.isSubmitting) "送信中..." else ui.submitLabel, fontSize = 15.sp, fontWeight = FontWeight.Bold)
            }
        }
    }
}

/** 学内: 建物 → 階 → 施設、または屋外の場所を選ぶ(product-specs/施設.md)。 */
@Composable
private fun FacilitySelector(ui: EventEditorUiState, presenter: EventEditorPresenter) {
    val scope = rememberCoroutineScope()
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        EventPill("建物の中", ui.placeMode == PlaceMode.INDOOR, { scope.launch { presenter.selectPlaceMode(PlaceMode.INDOOR) } })
        EventPill("屋外", ui.placeMode == PlaceMode.OUTDOOR, { scope.launch { presenter.selectPlaceMode(PlaceMode.OUTDOOR) } })
    }
    if (ui.placeMode == PlaceMode.INDOOR) {
        Row(modifier = Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ui.buildings.forEach { b ->
                EventPill(b.buildingName, ui.selectedBuildingId == b.buildingId, { scope.launch { presenter.selectBuilding(b.buildingId) } })
            }
        }
        Row(modifier = Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ui.floors.forEach { f ->
                EventPill("${f}F", ui.selectedFloor == f, { scope.launch { presenter.selectFloor(f) } })
            }
        }
    }
    if (ui.facilities.isEmpty()) {
        Text("選べる施設がありません", fontSize = 12.sp, color = KamattaColors.TextSecondary)
    } else {
        Row(modifier = Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ui.facilities.forEach { fac ->
                EventPill(fac.facilityName, ui.selectedFacilityId == fac.facilityId, { presenter.selectFacility(fac.facilityId) })
            }
        }
    }
    ui.fieldErrors[EventField.FACILITY]?.let { ErrorText(it) }
}

/** sd09-18: 必須の項目には必須の印を付ける。 */
@Composable
private fun Label(text: String, required: Boolean) {
    Row {
        Text(text, fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
        Text(
            if (required) "（必須）" else "（任意）",
            fontSize = 13.sp,
            color = if (required) KamattaColors.Error else KamattaColors.TextSecondary,
        )
    }
}

/** sd09-67・69: 問題のある欄は枠を赤くし、欄の下に理由を出す。 */
@Composable
private fun Field(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    error: String?,
    help: String? = null,
    singleLine: Boolean = true,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        placeholder = { Text(placeholder, fontSize = 13.sp) },
        isError = error != null,
        singleLine = singleLine,
        supportingText = (error ?: help)?.let { msg -> { Text(msg) } },
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun ErrorText(text: String) {
    Text(text, fontSize = 12.sp, color = KamattaColors.Error)
}

/** sd09: タップで Material3 ピッカーを開く日時欄(問題があれば赤枠と理由を表示: sd09-67・69)。 */
@Composable
private fun PickerField(
    value: String,
    placeholder: String,
    error: String?,
    onClick: () -> Unit,
    isErrorBorder: Boolean = error != null,
) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .clickable(onClick = onClick),
            shape = RoundedCornerShape(8.dp),
            color = KamattaColors.Surface,
            border = BorderStroke(
                width = 1.dp,
                color = if (isErrorBorder) KamattaColors.Error else KamattaColors.Border,
            ),
        ) {
            Text(
                text = value.ifBlank { placeholder },
                fontSize = 14.sp,
                color = if (value.isNotBlank()) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 14.dp),
            )
        }
        error?.let { ErrorText(it) }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun EventDatePickerDialog(
    initialSelectedDateMillis: Long?,
    onDismiss: () -> Unit,
    onConfirm: (Long) -> Unit,
) {
    val pickerState = rememberDatePickerState(initialSelectedDateMillis = initialSelectedDateMillis)
    DatePickerDialog(
        onDismissRequest = onDismiss,
        confirmButton = {
            TextButton(
                onClick = { pickerState.selectedDateMillis?.let(onConfirm) },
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

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun EventTimePickerDialog(
    title: String,
    initialHour: Int,
    initialMinute: Int,
    onDismiss: () -> Unit,
    onConfirm: (Int, Int) -> Unit,
) {
    val pickerState = rememberTimePickerState(
        initialHour = initialHour,
        initialMinute = initialMinute,
        is24Hour = true,
    )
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
