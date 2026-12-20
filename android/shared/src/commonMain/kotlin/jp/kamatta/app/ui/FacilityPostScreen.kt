package jp.kamatta.app.ui

// sd14 施設の投稿画面
import androidx.compose.foundation.background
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.USE_PLAN_COMMENT_MAX_LENGTH
import kotlinx.coroutines.launch

/**
 * sd14 施設の投稿画面。
 * product-specs/施設.md に従い、場所は登録済みの施設から選ぶ(手入力欄は置かない)。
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

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            // sd14-8〜9: 場所の種類(建物の中 / 屋外)
            Column {
                FieldLabel("場所")
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    ModeButton(
                        label = "建物の中",
                        selected = state.placeMode == PlaceMode.INDOOR,
                        onClick = { scope.launch { presenter.selectPlaceMode(PlaceMode.INDOOR) } },
                        modifier = Modifier.weight(1f),
                    )
                    ModeButton(
                        label = "屋外",
                        selected = state.placeMode == PlaceMode.OUTDOOR,
                        onClick = { scope.launch { presenter.selectPlaceMode(PlaceMode.OUTDOOR) } },
                        modifier = Modifier.weight(1f),
                    )
                }
            }

            if (state.placeMode == PlaceMode.INDOOR) {
                // 建物を選ぶ(sd14-10〜15)
                Column {
                    FieldLabel("建物")
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(top = 6.dp).horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        state.buildings.forEach { b ->
                            OptionChip(
                                label = b.buildingName,
                                selected = state.selectedBuildingId == b.buildingId,
                                onClick = { scope.launch { presenter.selectBuilding(b.buildingId) } },
                            )
                        }
                    }
                }

                // 階を選ぶ
                Column {
                    FieldLabel("階")
                    if (state.floors.isEmpty()) {
                        FieldHelper("階が登録されていません")
                    } else {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(top = 6.dp).horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            state.floors.forEach { floor ->
                                OptionChip(
                                    label = "${floor}F",
                                    selected = state.selectedFloor == floor,
                                    onClick = { scope.launch { presenter.selectFloor(floor) } },
                                )
                            }
                        }
                    }
                }
            }

            // 施設を選ぶ(部屋 / 屋外の選択肢)
            Column {
                FieldLabel(if (state.placeMode == PlaceMode.INDOOR) "施設（部屋）" else "屋外の場所")
                if (state.facilities.isEmpty()) {
                    FieldHelper("選べる施設がありません")
                } else {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(top = 6.dp).horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        state.facilities.forEach { fac ->
                            OptionChip(
                                label = fac.facilityName,
                                selected = state.selectedFacilityId == fac.facilityId,
                                onClick = { presenter.selectFacility(fac.facilityId) },
                            )
                        }
                    }
                }
            }

            // 日付(YYYY-MM-DD)
            Column {
                FieldLabel("日付（YYYY-MM-DD）")
                KamattaTextField(
                    value = state.dateText,
                    onValueChange = presenter::updateDate,
                    placeholder = "例: 2026-12-17",
                    contentDescription = "日付",
                    modifier = Modifier.padding(top = 6.dp),
                )
            }

            // 利用時間(開始〜終了)
            Column {
                FieldLabel("利用時間（HH:MM）")
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    KamattaTextField(
                        value = state.startTimeText,
                        onValueChange = presenter::updateStartTime,
                        placeholder = "11:00",
                        contentDescription = "開始時刻",
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        "〜",
                        fontSize = KamattaTextSize.T12,
                        color = KamattaColors.TextSecondary,
                        modifier = Modifier.padding(horizontal = 8.dp),
                    )
                    KamattaTextField(
                        value = state.endTimeText,
                        onValueChange = presenter::updateEndTime,
                        placeholder = "13:00",
                        contentDescription = "終了時刻",
                        modifier = Modifier.weight(1f),
                    )
                }
            }

            // ひとこと(必須・50文字以内)
            Column {
                FieldLabel("ひとこと（${USE_PLAN_COMMENT_MAX_LENGTH}文字以内）", required = true)
                KamattaTextField(
                    value = state.comment,
                    onValueChange = presenter::updateComment,
                    placeholder = "例：友達と勉強会",
                    singleLine = false,
                    minHeight = 104.dp,
                    contentDescription = "ひとこと",
                    modifier = Modifier.padding(top = 6.dp),
                )
            }

            // 入力の誤り(どの欄かは presenter の文言で示す)
            state.validationError?.let { msg -> FieldError(msg) }
            state.errorMessage?.let { msg -> ErrorBanner(msg) }

            Spacer(modifier = Modifier.height(8.dp))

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
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

/** 場所の種類の切り替え(fragment_post_free.xml btn2・btn3: 選択中は primary、未選択は primary_container。高さ 48・角丸 12・14sp 太字)。 */
@Composable
private fun ModeButton(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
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
            fontSize = KamattaTextSize.T14,
            fontWeight = FontWeight.Bold,
            color = if (selected) KamattaColors.TextPrimary else KamattaColors.OnPrimaryContainer,
        )
    }
}
