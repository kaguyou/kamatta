package jp.kamatta.app.ui

// sd09 イベント投稿・編集画面(fragment_event_new.xml / fragment_event_edit.xml。部屋の欄は product-specs/施設.md により置かず、施設から選ぶ)。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.EventVenueTypeOption
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_calendar_20
import jp.kamatta.app.generated.resources.ic_camera_24
import jp.kamatta.app.generated.resources.ic_clock
import jp.kamatta.app.generated.resources.ic_close_14
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.parseHourMinute
import jp.kamatta.app.util.toUtcMidnightMillis
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.DrawableResource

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
        // sd09-13・17: 見出し(fragment_event_new.xml / fragment_event_edit.xml: 戻る + 「イベント投稿」/「イベント編集」)
        BackTopBar(title = ui.heading, onBack = onBack)

        if (ui.isLoading) {
            LoadingBox()
            return@Column
        }
        ui.cannotEditMessage?.let { msg ->
            // sd09-12: 編集できないことを表示し、前の画面へ戻る
            EmptyStateBox(
                text = msg,
                modifier = Modifier.padding(16.dp),
                action = { KamattaTextButton("前の画面へ戻る", onClick = onBack) },
            )
            return@Column
        }

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(start = 16.dp, top = 4.dp, end = 16.dp, bottom = 20.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            ui.errorMessage?.let { ErrorBanner(it, modifier = Modifier.padding(top = 10.dp)) }

            // sd09-20〜23: カバー画像(任意。選んだ画像または登録済み画像を枠いっぱいに表示する)
            Label("カバー画像", required = false)
            CoverPicker(
                showsCover = ui.showsCover,
                existingCoverUrl = ui.existingCoverUrl,
                newCoverBytes = ui.newCover?.bytes,
                onPick = { scope.launch { presenter.pickCover() } },
                onRemove = presenter::removeCover,
            )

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
                icon = Res.drawable.ic_calendar_20,
                onClick = { activePicker = ActiveEventPicker.DATE },
            )

            Label("開催時間", required = true)
            Row(verticalAlignment = Alignment.Top) {
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = ui.startTimeText,
                        placeholder = "開始",
                        error = ui.fieldErrors[EventField.START],
                        contentDescription = "開始時刻",
                        onClick = { activePicker = ActiveEventPicker.START_TIME },
                    )
                }
                Text(
                    "〜",
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.padding(start = 8.dp, end = 8.dp, top = 15.dp),
                )
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = ui.endTimeText,
                        placeholder = "終了",
                        error = ui.fieldErrors[EventField.END],
                        contentDescription = "終了時刻",
                        onClick = { activePicker = ActiveEventPicker.END_TIME },
                    )
                }
            }

            Label("開場時刻", required = false)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = ui.doorsOpenText,
                        placeholder = "未設定（タップして選択）",
                        error = ui.fieldErrors[EventField.DOORS_OPEN],
                        icon = Res.drawable.ic_clock,
                        onClick = { activePicker = ActiveEventPicker.DOORS_OPEN_TIME },
                    )
                }
                if (ui.doorsOpenText.isNotBlank()) {
                    KamattaTextButton(
                        "クリア",
                        onClick = presenter::clearDoorsOpen,
                        color = KamattaColors.TextSecondary,
                        modifier = Modifier.padding(start = 8.dp),
                    )
                }
            }
            if (ui.fieldErrors[EventField.DOORS_OPEN] == null) {
                FieldHelper("開始時刻より前の時刻を入れてください")
            }

            // 開催形式(product-specs/イベント.md。初期値は学内)
            Label("場所", required = true)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                EventVenueTypeOption.entries.forEach { type ->
                    ChoiceButton(
                        label = type.label,
                        selected = ui.venueType == type,
                        onClick = { presenter.selectVenueType(type) },
                        modifier = Modifier.weight(1f),
                    )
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
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ChoiceButton(
                    label = "学内全体",
                    selected = ui.visibility == "whole_campus",
                    onClick = presenter::setVisibilityWholeCampus,
                    modifier = Modifier.weight(1f),
                )
                ChoiceButton(
                    label = "選んだ学科だけ",
                    selected = ui.visibility == "selected_departments",
                    onClick = presenter::setVisibilitySelectedDepartments,
                    modifier = Modifier.weight(1f),
                )
            }
            if (ui.visibility == "selected_departments") {
                ui.departments.forEach { d ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(
                            checked = d.departmentId in ui.selectedDepartmentIds,
                            onCheckedChange = { presenter.toggleDepartment(d.departmentId) },
                        )
                        Text("${d.college} ${d.departmentName}", fontSize = KamattaTextSize.T13, color = KamattaColors.TextPrimary)
                    }
                }
                ui.fieldErrors[EventField.VISIBILITY]?.let { FieldError(it) }
            }

            // sd09-15・24〜26: 人数制限(編集では押せない)
            Label("人数制限", required = false)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ChoiceButton(
                    label = "なし",
                    selected = !ui.hasCapacity,
                    onClick = { presenter.setHasCapacity(false) },
                    enabled = !ui.isEdit,
                    modifier = Modifier.weight(1f),
                )
                ChoiceButton(
                    label = "あり",
                    selected = ui.hasCapacity,
                    onClick = { presenter.setHasCapacity(true) },
                    enabled = !ui.isEdit,
                    modifier = Modifier.weight(1f),
                )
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
                        icon = Res.drawable.ic_calendar_20,
                        onClick = { activePicker = ActiveEventPicker.DEADLINE_DATE },
                    )
                }
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = ui.deadlineTimeText,
                        placeholder = "時刻を選択",
                        error = null,
                        isErrorBorder = ui.fieldErrors[EventField.DEADLINE] != null,
                        icon = Res.drawable.ic_clock,
                        onClick = { activePicker = ActiveEventPicker.DEADLINE_TIME },
                    )
                }
                if (ui.deadlineText.isNotBlank()) {
                    KamattaTextButton("クリア", onClick = presenter::clearDeadline, color = KamattaColors.TextSecondary)
                }
            }
            ui.fieldErrors[EventField.DEADLINE]?.let { FieldError(it) }
                ?: FieldHelper("未設定の場合は開始日時まで受け付けます")

            Label("説明", required = false)
            Field(
                ui.description,
                presenter::updateDescription,
                "内容・持ち物・対象（例：新入生向け）などを書いてください",
                ui.fieldErrors[EventField.DESCRIPTION],
                singleLine = false,
            )
        }

        // 下部の投稿ボタン(bg_white_edge_t_2: 白・上に divider の線・内側 16/11/16/22)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .background(KamattaColors.White)
                .topBorder(KamattaColors.Divider)
                .padding(start = 16.dp, top = 11.dp, end = 16.dp, bottom = 22.dp),
        ) {
            KamattaButton(
                text = if (ui.isSubmitting) "送信中..." else ui.submitLabel,
                onClick = { scope.launch { if (presenter.submit()) onSaved() } },
                enabled = !ui.isSubmitting,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

/**
 * カバー画像の欄(fragment_event_new.xml btn2 / fragment_event_new_filled.xml)。
 * 未設定は白地・border_strong の線・角丸 14・高さ 201.5 の枠に 48dp の丸とカメラ、設定済みは画像の右上に「変更」と ✕。
 */
@Composable
private fun CoverPicker(
    showsCover: Boolean,
    existingCoverUrl: String?,
    newCoverBytes: ByteArray?,
    onPick: () -> Unit,
    onRemove: () -> Unit,
) {
    val shape = RoundedCornerShape(14.dp)
    if (!showsCover) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .height(201.5.dp)
                .clip(shape)
                .background(KamattaColors.White)
                .border(1.dp, KamattaColors.BorderStrong, shape)
                .clickable(onClick = onPick)
                .semantics { contentDescription = "カバー画像を追加" },
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(
                modifier = Modifier.size(48.dp).clip(CircleShape).background(KamattaColors.PrimaryContainer),
                contentAlignment = Alignment.Center,
            ) {
                KamattaIcon(Res.drawable.ic_camera_24, null, 24.dp, KamattaColors.OnPrimaryContainer)
            }
            Spacer(Modifier.height(6.dp))
            Text("カバー画像を追加", fontSize = KamattaTextSize.T14, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            Spacer(Modifier.height(6.dp))
            Text("横長（16:9）の画像がおすすめです", fontSize = KamattaTextSize.T12, color = KamattaColors.TextSecondary)
        }
        return
    }
    Box(modifier = Modifier.fillMaxWidth().height(201.5.dp).clip(shape)) {
        KamattaAsyncImage(
            rawUrl = existingCoverUrl,
            localBytes = newCoverBytes,
            contentDescription = "カバー画像のプレビュー",
            modifier = Modifier.fillMaxSize().background(KamattaColors.SurfaceVariant),
            fallbackText = "カバー画像を読み込めませんでした",
        )
        Row(modifier = Modifier.align(Alignment.TopEnd).padding(10.dp)) {
            Box(
                modifier = Modifier
                    .heightIn(min = 32.dp)
                    .clip(RoundedCornerShape(16.dp))
                    .background(KamattaColors.TextPrimaryAB8)
                    .clickable(onClick = onPick)
                    .padding(horizontal = 12.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text("変更", fontSize = KamattaTextSize.T12, fontWeight = FontWeight.Bold, color = KamattaColors.White)
            }
            Spacer(Modifier.width(6.dp))
            Box(
                modifier = Modifier
                    .size(32.dp)
                    .clip(CircleShape)
                    .background(KamattaColors.TextPrimaryAB8)
                    .clickable(onClick = onRemove)
                    .semantics { contentDescription = "画像を外す" },
                contentAlignment = Alignment.Center,
            ) {
                KamattaIcon(Res.drawable.ic_close_14, null, 14.dp, KamattaColors.White)
            }
        }
    }
}

/** 2〜3 択の切り替え(fragment_event_new.xml 人数制限 btn4・btn5: 選択中は primary、未選択は primary_container。高さ 48・角丸 12・14sp 太字)。 */
@Composable
private fun ChoiceButton(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val bg = when {
        selected -> KamattaColors.Primary
        enabled -> KamattaColors.PrimaryContainer
        else -> KamattaColors.SurfaceVariant
    }
    val fg = when {
        selected -> KamattaColors.TextPrimary
        enabled -> KamattaColors.OnPrimaryContainer
        else -> KamattaColors.TextHint
    }
    Box(
        modifier = modifier
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(bg)
            .clickable(enabled = enabled, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, fontSize = KamattaTextSize.T14, fontWeight = FontWeight.Bold, color = fg, maxLines = 1)
    }
}

/** 学内: 建物 → 階 → 施設、または屋外の場所を選ぶ(product-specs/施設.md)。 */
@Composable
private fun FacilitySelector(ui: EventEditorUiState, presenter: EventEditorPresenter) {
    val scope = rememberCoroutineScope()
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        ChoiceButton(
            "建物の中",
            ui.placeMode == PlaceMode.INDOOR,
            { scope.launch { presenter.selectPlaceMode(PlaceMode.INDOOR) } },
            Modifier.weight(1f),
        )
        ChoiceButton(
            "屋外",
            ui.placeMode == PlaceMode.OUTDOOR,
            { scope.launch { presenter.selectPlaceMode(PlaceMode.OUTDOOR) } },
            Modifier.weight(1f),
        )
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
        FieldHelper("選べる施設がありません")
    } else {
        Row(modifier = Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ui.facilities.forEach { fac ->
                EventPill(fac.facilityName, ui.selectedFacilityId == fac.facilityId, { presenter.selectFacility(fac.facilityId) })
            }
        }
    }
    ui.fieldErrors[EventField.FACILITY]?.let { FieldError(it) }
}

/** sd09-18: 必須の項目には必須の印を付ける(見出し 13sp 太字 + 「必須」の印。上の欄との間 16)。 */
@Composable
private fun Label(text: String, required: Boolean) {
    FieldLabel(text, modifier = Modifier.padding(top = 10.dp), required = required)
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
    Column {
        KamattaTextField(
            value = value,
            onValueChange = onValueChange,
            placeholder = placeholder,
            isError = error != null,
            singleLine = singleLine,
            minHeight = if (singleLine) 48.dp else 110.dp,
            contentDescription = placeholder,
        )
        when {
            error != null -> FieldError(error)
            help != null -> FieldHelper(help)
        }
    }
}

/**
 * sd09: タップで Material3 ピッカーを開く日時欄(問題があれば赤枠と理由を表示: sd09-67・69)。
 * 見た目は入力欄と同じ(白地・border_strong の線・角丸 12・高さ 48・15sp)で、右に [icon](20dp)を出す。
 */
@Composable
private fun PickerField(
    value: String,
    placeholder: String,
    error: String?,
    onClick: () -> Unit,
    isErrorBorder: Boolean = error != null,
    icon: DrawableResource? = null,
    contentDescription: String = placeholder,
) {
    val shape = RoundedCornerShape(12.dp)
    Column {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .clip(shape)
                .background(if (isErrorBorder) KamattaColors.ErrorField else KamattaColors.White)
                .border(1.dp, if (isErrorBorder) KamattaColors.Error else KamattaColors.BorderStrong, shape)
                .clickable(onClick = onClick)
                .semantics { this.contentDescription = contentDescription }
                .padding(start = 15.dp, end = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = value.ifBlank { placeholder },
                fontSize = KamattaTextSize.T15,
                color = if (value.isNotBlank()) KamattaColors.TextPrimary else KamattaColors.TextHint,
                maxLines = 1,
                modifier = Modifier.weight(1f),
            )
            if (icon != null) {
                KamattaIcon(icon, null, 20.dp, KamattaColors.TextSecondary)
            }
        }
        error?.let { FieldError(it) }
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
