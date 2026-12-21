package jp.kamatta.app.ui

// sd12 予定の追加・編集画面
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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Switch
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.SCHEDULE_MEMO_MAX_LENGTH
import jp.kamatta.app.data.ScheduleCategoryOption
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_calendar_18
import jp.kamatta.app.generated.resources.ic_check
import jp.kamatta.app.generated.resources.ic_clock_18
import jp.kamatta.app.generated.resources.ic_delete
import jp.kamatta.app.generated.resources.ic_delete_16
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
                    FieldLabel("タイトル")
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
                    FieldLabel("カテゴリ")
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
                                    CategoryButton(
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
                    Switch(
                        checked = state.allDay,
                        onCheckedChange = { presenter.toggleAllDay(it) },
                    )
                }

                // 開始日時
                Column {
                    FieldLabel("開始")
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        KamattaTextField(
                            value = state.startDateText,
                            onValueChange = { presenter.updateStartDate(it) },
                            placeholder = "YYYY-MM-DD",
                            isError = state.timeError != null,
                            contentDescription = "開始日",
                            trailing = { KamattaIcon(Res.drawable.ic_calendar_18, null, 18.dp, KamattaColors.TextSecondary) },
                            modifier = Modifier.weight(1f),
                        )
                        if (!state.allDay) {
                            KamattaTextField(
                                value = state.startTimeText,
                                onValueChange = { presenter.updateStartTime(it) },
                                placeholder = "10:00",
                                isError = state.timeError != null,
                                contentDescription = "開始時刻",
                                trailing = { KamattaIcon(Res.drawable.ic_clock_18, null, 18.dp, KamattaColors.TextSecondary) },
                                modifier = Modifier.width(116.dp),
                            )
                        }
                    }
                }

                // 終了日時
                Column {
                    FieldLabel("終了")
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        KamattaTextField(
                            value = state.endDateText,
                            onValueChange = { presenter.updateEndDate(it) },
                            placeholder = "YYYY-MM-DD",
                            isError = state.timeError != null,
                            contentDescription = "終了日",
                            trailing = { KamattaIcon(Res.drawable.ic_calendar_18, null, 18.dp, KamattaColors.TextSecondary) },
                            modifier = Modifier.weight(1f),
                        )
                        if (!state.allDay) {
                            KamattaTextField(
                                value = state.endTimeText,
                                onValueChange = { presenter.updateEndTime(it) },
                                placeholder = "11:00",
                                isError = state.timeError != null,
                                contentDescription = "終了時刻",
                                trailing = { KamattaIcon(Res.drawable.ic_clock_18, null, 18.dp, KamattaColors.TextSecondary) },
                                modifier = Modifier.width(116.dp),
                            )
                        }
                    }
                    state.timeError?.let { err -> FieldError(err) }
                }

                // 場所(任意)
                Column {
                    FieldLabel("場所")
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
                    FieldLabel("メモ")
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

/**
 * カテゴリの 1 つ(fragment_calendar_new.xml btn2〜7: 高さ 44・角丸 12)。
 * 未選択は白地にカテゴリ色の線と丸 10dp + 13sp、選択中はカテゴリ色の地に白のチェック 14dp + 白の太字。
 */
@Composable
private fun CategoryButton(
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
        )
    }
}
