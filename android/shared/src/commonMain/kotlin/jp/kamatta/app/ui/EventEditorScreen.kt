package jp.kamatta.app.ui

// sd09 イベント投稿・編集画面(fragment_event_new.xml / fragment_event_edit.xml。部屋の欄は product-specs/施設.md により置かず、施設から選ぶ)。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.EventVenueTypeOption
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_calendar_20
import jp.kamatta.app.generated.resources.ic_camera_24
import jp.kamatta.app.generated.resources.ic_chevron_down_14
import jp.kamatta.app.generated.resources.ic_clock
import jp.kamatta.app.generated.resources.ic_close_14
import jp.kamatta.app.generated.resources.ic_globe_16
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
                    // 申込締切は 1 つの欄: 日付を選んだら続けて時刻を選ぶ(fragment_event_new.xml et8)
                    presenter.selectDeadlineDateMillis(millis)
                    activePicker = ActiveEventPicker.DEADLINE_TIME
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
                value = formatEventEditorDate(ui.dateText),
                placeholder = "日付を選択",
                error = ui.fieldErrors[EventField.DATE],
                icon = Res.drawable.ic_calendar_20,
                onClick = { activePicker = ActiveEventPicker.DATE },
            )

            Label("開催時間", required = true)
            // fragment_event_new_error.xml: 開始・終了のどちらかに問題があれば両方を赤くし、理由は行の下に出す
            val timeErrors = listOfNotNull(ui.fieldErrors[EventField.START], ui.fieldErrors[EventField.END]).distinct()
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = ui.startTimeText,
                        placeholder = "開始",
                        error = null,
                        isErrorBorder = timeErrors.isNotEmpty(),
                        centered = true,
                        contentDescription = "開始時刻",
                        onClick = { activePicker = ActiveEventPicker.START_TIME },
                    )
                }
                Text(
                    "〜",
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.padding(horizontal = 8.dp),
                )
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = ui.endTimeText,
                        placeholder = "終了",
                        error = null,
                        isErrorBorder = timeErrors.isNotEmpty(),
                        centered = true,
                        contentDescription = "終了時刻",
                        onClick = { activePicker = ActiveEventPicker.END_TIME },
                    )
                }
            }
            timeErrors.forEach { FieldError(it) }

            Label("開場時刻", required = false)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = ui.doorsOpenText,
                        placeholder = "例：16:30",
                        error = ui.fieldErrors[EventField.DOORS_OPEN],
                        contentDescription = "開場時刻",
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

            // 公開範囲(初期値: 学内全体。fragment_event_new.xml btn3: ic_globe_16 の角丸 20 のボタン。押すとメニュー)
            Label("公開範囲", required = false)
            VisibilityButton(
                wholeCampus = ui.visibility == "whole_campus",
                onSelectWholeCampus = presenter::setVisibilityWholeCampus,
                onSelectDepartments = presenter::setVisibilitySelectedDepartments,
            )
            if (ui.visibility == "selected_departments") {
                Column {
                    ui.departments.forEach { d ->
                        EventCheckboxRow(
                            label = "${d.college} ${d.departmentName}",
                            checked = d.departmentId in ui.selectedDepartmentIds,
                            onToggle = { presenter.toggleDepartment(d.departmentId) },
                        )
                    }
                }
                ui.fieldErrors[EventField.VISIBILITY]?.let { FieldError(it) }
            }

            // sd09-15・24〜26: 人数制限(編集では押せない)と、ありなら横に定員(fragment_event_new_filled.xml / fragment_event_edit.xml)
            Row(verticalAlignment = Alignment.Bottom) {
                Column(modifier = Modifier.weight(1f)) {
                    Label("人数制限", required = false)
                    Row(modifier = Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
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
                }
                if (ui.hasCapacity) {
                    Column(modifier = Modifier.weight(1f).padding(start = 12.dp)) {
                        Label("定員", required = true)
                        Row(modifier = Modifier.padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                            KamattaTextField(
                                value = ui.capacityText,
                                onValueChange = presenter::updateCapacity,
                                placeholder = "人数",
                                isError = ui.fieldErrors[EventField.CAPACITY] != null,
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                                contentDescription = "定員（人）",
                                modifier = Modifier.weight(1f),
                            )
                            Text(
                                "人",
                                fontSize = KamattaTextSize.T14,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.TextPrimary,
                                modifier = Modifier.padding(start = 8.dp),
                            )
                        }
                    }
                }
            }
            if (ui.isEdit) {
                // fragment_event_edit.xml: 押せない理由と、定員を減らせる下限(sd09-16)
                Row(modifier = Modifier.padding(top = 6.dp)) {
                    CapacityNote("人数制限のあり・なしは変更できません", Modifier.weight(1f))
                    if (ui.hasCapacity) {
                        CapacityNote(
                            "現在の参加人数（${ui.currentParticipantCount}人）より少なくはできません",
                            Modifier.weight(1f).padding(start = 12.dp),
                        )
                    } else {
                        Spacer(Modifier.weight(1f))
                    }
                }
            }
            ui.fieldErrors[EventField.CAPACITY]?.let { FieldError(it) }

            Label("申込締切", required = false)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(modifier = Modifier.weight(1f)) {
                    PickerField(
                        value = formatEventEditorDeadline(ui.deadlineText),
                        placeholder = "未設定（開始日時まで受け付けます）",
                        error = null,
                        isErrorBorder = ui.fieldErrors[EventField.DEADLINE] != null,
                        icon = Res.drawable.ic_clock,
                        contentDescription = "申込締切",
                        onClick = { activePicker = ActiveEventPicker.DEADLINE_DATE },
                    )
                }
                if (ui.deadlineText.isNotBlank()) {
                    KamattaTextButton(
                        "クリア",
                        onClick = presenter::clearDeadline,
                        color = KamattaColors.TextSecondary,
                        modifier = Modifier.padding(start = 8.dp),
                    )
                }
            }
            ui.fieldErrors[EventField.DEADLINE]?.let { FieldError(it) }
                ?: FieldHelper("開始日時より前にしてください")

            Label("説明", required = false)
            Field(
                ui.description,
                presenter::updateDescription,
                "内容・持ち物・対象（例：新入生向け）などを書いてください",
                ui.fieldErrors[EventField.DESCRIPTION],
                singleLine = false,
            )
        }

        // 下部の投稿ボタン(bg_white_edge_t_2: 白・上に border の線・内側 16/11/16/22)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .background(KamattaColors.White)
                .topBorder(KamattaColors.Border)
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
        Row(modifier = Modifier.align(Alignment.TopEnd).padding(top = 8.dp, end = 8.dp)) {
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
    // 押せないとき(編集の人数制限): 選択中は c_dde0e8 の地に text_secondary、未選択は surface_variant に text_hint(fragment_event_edit.xml)
    val bg = when {
        selected && enabled -> KamattaColors.Primary
        selected -> KamattaColors.CDDE0E8
        enabled -> KamattaColors.PrimaryContainer
        else -> KamattaColors.SurfaceVariant
    }
    val fg = when {
        selected && enabled -> KamattaColors.TextPrimary
        selected -> KamattaColors.TextSecondary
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

/**
 * 学内: 建物 → 階 → 施設、または屋外の場所を選ぶ(product-specs/施設.md)。
 * 建物・階・施設はプルダウン(fragment_event_new.xml sp1: ic_chevron_down_22。未選択は「選択してください」)。
 */
@Composable
private fun FacilitySelector(ui: EventEditorUiState, presenter: EventEditorPresenter) {
    val scope = rememberCoroutineScope()
    var open by remember { mutableStateOf<String?>(null) }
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
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            EventDropdownField(
                value = ui.buildings.firstOrNull { it.buildingId == ui.selectedBuildingId }?.buildingName,
                placeholder = "建物",
                contentDescription = "建物",
                expanded = open == "building",
                onExpand = { open = "building" },
                onDismiss = { open = null },
                modifier = Modifier.weight(2f),
            ) {
                ui.buildings.forEach { b ->
                    KamattaMenuItem(b.buildingName, onClick = {
                        open = null
                        scope.launch { presenter.selectBuilding(b.buildingId) }
                    })
                }
            }
            EventDropdownField(
                value = ui.selectedFloor?.let { "${it}F" },
                placeholder = "階",
                contentDescription = "階",
                expanded = open == "floor",
                onExpand = { open = "floor" },
                onDismiss = { open = null },
                enabled = ui.floors.isNotEmpty(),
                modifier = Modifier.weight(1f),
            ) {
                ui.floors.forEach { f ->
                    KamattaMenuItem("${f}F", onClick = {
                        open = null
                        scope.launch { presenter.selectFloor(f) }
                    })
                }
            }
        }
    }
    if (ui.facilities.isEmpty()) {
        FieldHelper("選べる施設がありません")
    } else {
        EventDropdownField(
            value = ui.facilities.firstOrNull { it.facilityId == ui.selectedFacilityId }?.facilityName,
            placeholder = "選択してください",
            contentDescription = "施設",
            expanded = open == "facility",
            onExpand = { open = "facility" },
            onDismiss = { open = null },
            isError = ui.fieldErrors[EventField.FACILITY] != null,
        ) {
            ui.facilities.forEach { fac ->
                KamattaMenuItem(fac.facilityName, onClick = {
                    open = null
                    presenter.selectFacility(fac.facilityId)
                })
            }
        }
    }
    ui.fieldErrors[EventField.FACILITY]?.let { FieldError(it) }
}

/**
 * 公開範囲のボタン(fragment_event_new.xml btn3: 白地・border の線・角丸 20・高さ 40・ic_globe_16 + 13sp + ic_chevron_down_14)。
 * 押すと「学内全体」「選んだ学科だけ」のメニューを開く。
 */
@Composable
private fun VisibilityButton(
    wholeCampus: Boolean,
    onSelectWholeCampus: () -> Unit,
    onSelectDepartments: () -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    val label = if (wholeCampus) "学内全体" else "選んだ学科だけ"
    val shape = RoundedCornerShape(20.dp)
    Box {
        Row(
            modifier = Modifier
                .heightIn(min = 40.dp)
                .clip(shape)
                .background(KamattaColors.White)
                .border(1.dp, KamattaColors.Border, shape)
                .clickable(role = Role.DropdownList) { open = true }
                .semantics { contentDescription = "公開範囲：$label" }
                .padding(horizontal = 15.dp, vertical = 1.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            KamattaIcon(Res.drawable.ic_globe_16, null, 16.dp, KamattaColors.TextPrimary)
            Spacer(Modifier.width(6.dp))
            Text(label, fontSize = KamattaTextSize.T13, color = KamattaColors.TextPrimary)
            Spacer(Modifier.width(6.dp))
            KamattaIcon(Res.drawable.ic_chevron_down_14, null, 14.dp, KamattaColors.TextPrimary)
        }
        KamattaDropdownMenu(expanded = open, onDismiss = { open = false }) {
            KamattaMenuItem("学内全体", onClick = {
                open = false
                onSelectWholeCampus()
            })
            KamattaMenuItem("選んだ学科だけ", onClick = {
                open = false
                onSelectDepartments()
            })
        }
    }
}

/** 人数制限・定員の下の注記(11sp・text_secondary・行の高さ 16.5)。 */
@Composable
private fun CapacityNote(text: String, modifier: Modifier = Modifier) {
    Text(text, fontSize = KamattaTextSize.T11, color = KamattaColors.TextSecondary, lineHeight = 16.5.sp, modifier = modifier)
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
    centered: Boolean = false,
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
                .padding(start = 15.dp, end = if (icon != null) 12.dp else 15.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = value.ifBlank { placeholder },
                fontSize = KamattaTextSize.T15,
                color = if (value.isNotBlank()) KamattaColors.TextPrimary else KamattaColors.TextHint,
                maxLines = 1,
                textAlign = if (centered) TextAlign.Center else TextAlign.Start,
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
