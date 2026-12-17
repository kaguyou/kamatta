package jp.kamatta.app.ui

// sd14 施設の投稿画面
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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
        // ヘッダー
        Surface(color = KamattaColors.Surface) {
            Column {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(onClick = onBack) {
                        Text("戻る", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                    }
                    Text(
                        text = "施設の投稿",
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        modifier = Modifier.padding(start = 8.dp),
                    )
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        }

        if (state.isLoading) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
            return
        }

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // sd14-8〜9: 場所の種類(建物の中 / 屋外)
            Text("場所", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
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

            if (state.placeMode == PlaceMode.INDOOR) {
                // 建物を選ぶ(sd14-10〜15)
                Text("建物", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    state.buildings.forEach { b ->
                        SelectablePill(
                            label = b.buildingName,
                            selected = state.selectedBuildingId == b.buildingId,
                            onClick = { scope.launch { presenter.selectBuilding(b.buildingId) } },
                        )
                    }
                }

                // 階を選ぶ
                Text("階", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
                if (state.floors.isEmpty()) {
                    Text("階が登録されていません", fontSize = 12.sp, color = KamattaColors.TextSecondary)
                } else {
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        state.floors.forEach { floor ->
                            SelectablePill(
                                label = "${floor}F",
                                selected = state.selectedFloor == floor,
                                onClick = { scope.launch { presenter.selectFloor(floor) } },
                            )
                        }
                    }
                }
            }

            // 施設を選ぶ(部屋 / 屋外の選択肢)
            Text(
                text = if (state.placeMode == PlaceMode.INDOOR) "施設（部屋）" else "屋外の場所",
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
            )
            if (state.facilities.isEmpty()) {
                Text(
                    text = "選べる施設がありません",
                    fontSize = 12.sp,
                    color = KamattaColors.TextSecondary,
                )
            } else {
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    state.facilities.forEach { fac ->
                        SelectablePill(
                            label = fac.facilityName,
                            selected = state.selectedFacilityId == fac.facilityId,
                            onClick = { presenter.selectFacility(fac.facilityId) },
                        )
                    }
                }
            }

            // 日付(YYYY-MM-DD)
            Text("日付（YYYY-MM-DD）", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            OutlinedTextField(
                value = state.dateText,
                onValueChange = presenter::updateDate,
                singleLine = true,
                placeholder = { Text("例: 2026-12-17") },
                modifier = Modifier.fillMaxWidth(),
            )

            // 利用時間(開始〜終了)
            Text("利用時間（HH:MM）", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedTextField(
                    value = state.startTimeText,
                    onValueChange = presenter::updateStartTime,
                    singleLine = true,
                    placeholder = { Text("11:00") },
                    modifier = Modifier.weight(1f),
                )
                Text("〜", color = KamattaColors.TextSecondary)
                OutlinedTextField(
                    value = state.endTimeText,
                    onValueChange = presenter::updateEndTime,
                    singleLine = true,
                    placeholder = { Text("13:00") },
                    modifier = Modifier.weight(1f),
                )
            }

            // ひとこと(必須・50文字以内)
            Text(
                text = "ひとこと（必須・${USE_PLAN_COMMENT_MAX_LENGTH}文字以内）",
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
            )
            OutlinedTextField(
                value = state.comment,
                onValueChange = presenter::updateComment,
                placeholder = { Text("例：友達と勉強会") },
                minLines = 3,
                modifier = Modifier.fillMaxWidth(),
            )

            state.validationError?.let { msg ->
                Text(msg, color = KamattaColors.ErrorDark, fontSize = 13.sp)
            }
            state.errorMessage?.let { msg ->
                Text(msg, color = KamattaColors.ErrorDark, fontSize = 13.sp)
            }

            Spacer(modifier = Modifier.height(8.dp))

            Button(
                onClick = {
                    scope.launch {
                        if (presenter.submit()) {
                            onSubmitted()
                        }
                    }
                },
                enabled = !state.isSubmitting,
                modifier = Modifier.fillMaxWidth().height(48.dp),
                shape = RoundedCornerShape(12.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = KamattaColors.Primary,
                    contentColor = KamattaColors.TextPrimary,
                ),
            ) {
                Text(
                    text = if (state.isSubmitting) "投稿中..." else "投稿する",
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
        }
    }
}

@Composable
private fun ModeButton(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(
        onClick = onClick,
        modifier = modifier,
        shape = RoundedCornerShape(12.dp),
        color = if (selected) KamattaColors.Primary else KamattaColors.PrimaryContainer,
    ) {
        Box(
            modifier = Modifier.padding(vertical = 12.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = label,
                fontSize = 14.sp,
                fontWeight = FontWeight.Bold,
                color = if (selected) KamattaColors.TextPrimary else KamattaColors.OnPrimaryContainer,
            )
        }
    }
}

@Composable
private fun SelectablePill(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(12.dp),
        color = if (selected) KamattaColors.Primary else KamattaColors.Surface,
        border = if (selected) null else BorderStroke(1.dp, KamattaColors.BorderStrong),
    ) {
        Text(
            text = label,
            fontSize = 14.sp,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
        )
    }
}
