package jp.kamatta.app.ui

// sd14 施設の投稿画面
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.USE_PLAN_COMMENT_MAX_LENGTH
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.formatHourMinute
import jp.kamatta.app.util.parseHourMinute
import kotlinx.coroutines.launch

/**
 * sd14 施設の投稿画面(fragment_post_free.xml パターン A・fragment_usage_room.xml パターン B)。
 * product-specs/施設.md に従い、場所は登録済みの施設から選ぶ(手入力欄は置かない)。建物・階・部屋はプルダウンで選ぶ。
 */
@Composable
fun FacilityPostScreen(
    presenter: FacilityPostPresenter,
    onBack: () -> Unit,
    onSubmitted: () -> Unit,
    onSessionExpired: () -> Unit,
) {
    val state by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()
    // 開いているピッカー(日付・開始・終了)
    var picker by remember { mutableStateOf<FacilityPicker?>(null) }

    LaunchedEffect(presenter) {
        presenter.loadInitial()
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
        // ヘッダー(fragment_post_free.xml / fragment_usage_room.xml: 戻る + 「投稿する」)
        BackTopBar(title = "投稿する", onBack = onBack)

        if (state.isLoading) {
            LoadingBox()
            return
        }

        // 中身(左右 16・上 12)は縦に動かし、「投稿する」は下に固定する(XML は間の Space で下に寄せている)
        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(start = 16.dp, top = 12.dp, end = 16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            // sd14-8〜9: 場所の種類(建物の中 / 屋外。btn2・btn3)
            Column {
                FieldLabel("場所")
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    SegmentChoiceButton(
                        label = "建物の中",
                        selected = state.placeMode == PlaceMode.INDOOR,
                        onClick = { scope.launch { presenter.selectPlaceMode(PlaceMode.INDOOR) } },
                        modifier = Modifier.weight(1f),
                    )
                    SegmentChoiceButton(
                        label = "屋外",
                        selected = state.placeMode == PlaceMode.OUTDOOR,
                        onClick = { scope.launch { presenter.selectPlaceMode(PlaceMode.OUTDOOR) } },
                        modifier = Modifier.weight(1f),
                    )
                }
            }

            if (state.placeMode == PlaceMode.INDOOR) {
                // 建物(sd14-10〜15。sp1 のプルダウン)
                Column {
                    FieldLabel("建物")
                    DropdownSelectField(
                        selectedText = state.buildings.firstOrNull { it.buildingId == state.selectedBuildingId }?.buildingName,
                        placeholder = "選択してください",
                        options = state.buildings.map { it.buildingName },
                        onSelect = { index -> scope.launch { presenter.selectBuilding(state.buildings[index].buildingId) } },
                        contentDescription = "建物",
                        modifier = Modifier.padding(top = 6.dp),
                    )
                }

                // 階(sp2 のプルダウン)と部屋(XML は手入力欄だが、登録済みの施設から選ぶ: 施設.md)を横に並べる
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Column(modifier = Modifier.weight(1f)) {
                        FieldLabel("階")
                        DropdownSelectField(
                            selectedText = state.selectedFloor?.let { "${it}F" },
                            placeholder = if (state.floors.isEmpty()) "なし" else "選択",
                            options = state.floors.map { "${it}F" },
                            onSelect = { index -> scope.launch { presenter.selectFloor(state.floors[index]) } },
                            contentDescription = "階",
                            modifier = Modifier.padding(top = 6.dp),
                        )
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        FieldLabel("部屋")
                        FacilitySelectField(state = state, onSelect = presenter::selectFacility, contentDescription = "部屋")
                    }
                }
            } else {
                // 屋外の場所(施設として登録した選択肢から選ぶ)
                Column {
                    FieldLabel("屋外の場所")
                    FacilitySelectField(state = state, onSelect = presenter::selectFacility, contentDescription = "屋外の場所")
                }
            }

            // 日付(et2: 押すと日付のピッカー。「11/18 (水)」)
            Column {
                FieldLabel("日付")
                PickerField(
                    text = formatPickerDate(state.dateText) ?: state.dateText,
                    placeholder = "日付を選ぶ",
                    contentDescription = "日付",
                    onClick = { picker = FacilityPicker.Date },
                    modifier = Modifier.padding(top = 6.dp),
                )
            }

            // 利用時間(et3〜et4: 開始〜終了。中央寄せ・間に 12sp の「〜」)
            Column {
                FieldLabel("利用時間")
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    PickerField(
                        text = state.startTimeText,
                        placeholder = "開始",
                        contentDescription = "開始時刻",
                        onClick = { picker = FacilityPicker.Start },
                        centered = true,
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        "〜",
                        fontSize = KamattaTextSize.T12,
                        color = KamattaColors.TextSecondary,
                        modifier = Modifier.padding(horizontal = 8.dp),
                    )
                    PickerField(
                        text = state.endTimeText,
                        placeholder = "終了",
                        contentDescription = "終了時刻",
                        onClick = { picker = FacilityPicker.End },
                        centered = true,
                        modifier = Modifier.weight(1f),
                    )
                }
            }

            // ひとこと(必須。et5: 高さ 104 の複数行。上限は presenter が確かめる)
            Column {
                FieldLabelWithNote("ひとこと", "（必須）", KamattaColors.ErrorDark)
                KamattaTextField(
                    value = state.comment,
                    onValueChange = presenter::updateComment,
                    placeholder = "例：友達と勉強会",
                    singleLine = false,
                    minHeight = 104.dp,
                    contentDescription = "ひとこと",
                    modifier = Modifier.padding(top = 6.dp),
                )
                FieldHelper("${USE_PLAN_COMMENT_MAX_LENGTH}文字以内")
            }

            // sd14-26: 入力が必要な項目を表示する(どの欄かは presenter の文言で示す)
            state.validationError?.let { msg -> FieldError(msg) }
            state.errorMessage?.let { msg -> ErrorBanner(msg) }
        }

        // 「投稿する」(btn4: 高さ 48・角丸 12・上 10・左右下 16)。XML は入力が揃うまで灰色だが、sd14-26 のため押せるまま
        KamattaButton(
            text = if (state.isSubmitting) "投稿中..." else "投稿する",
            onClick = {
                scope.launch {
                    if (presenter.submit()) {
                        onSubmitted()
                    }
                }
            },
            enabled = !state.isSubmitting,
            modifier = Modifier.fillMaxWidth().padding(start = 16.dp, top = 10.dp, end = 16.dp, bottom = 16.dp),
        )
    }

    when (val p = picker) {
        FacilityPicker.Date -> KamattaDatePickerDialog(
            initial = JstDate.parse(state.dateText),
            onDismiss = { picker = null },
            onConfirm = { date ->
                picker = null
                presenter.updateDate(date.toIsoDate())
            },
        )
        FacilityPicker.Start, FacilityPicker.End -> {
            val isStart = p == FacilityPicker.Start
            val (h, m) = parseHourMinute(if (isStart) state.startTimeText else state.endTimeText) ?: (11 to 0)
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
}

/** どのピッカーを開いているか。 */
private enum class FacilityPicker { Date, Start, End }

/** 施設(部屋・屋外の場所)のプルダウン。選べる施設が無ければ「なし」で押せない。 */
@Composable
private fun FacilitySelectField(
    state: FacilityPostUiState,
    onSelect: (Long) -> Unit,
    contentDescription: String,
) {
    DropdownSelectField(
        selectedText = state.facilities.firstOrNull { it.facilityId == state.selectedFacilityId }?.facilityName,
        placeholder = if (state.facilities.isEmpty()) "なし" else "選択",
        options = state.facilities.map { it.facilityName },
        onSelect = { index -> onSelect(state.facilities[index].facilityId) },
        contentDescription = contentDescription,
        enabled = state.facilities.isNotEmpty(),
        modifier = Modifier.padding(top = 6.dp),
    )
}
