package jp.kamatta.app.ui

// sd12 予定の追加・編集画面
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.SCHEDULE_MEMO_MAX_LENGTH
import jp.kamatta.app.data.ScheduleCategoryOption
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
        // ヘッダー
        Surface(color = KamattaColors.Surface) {
            Column {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(onClick = onClose, enabled = !state.isSubmitting && !state.isDeleting) {
                        Text("閉じる", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                    }
                    Text(
                        text = if (state.isEditMode) "予定を編集" else "予定を追加",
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
            Box(modifier = Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
        } else {
            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                // タイトル(必須)
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    FieldLabel("タイトル", required = true)
                    OutlinedTextField(
                        value = state.title,
                        onValueChange = { presenter.updateTitle(it) },
                        placeholder = { Text("例：情報処理 レポート提出") },
                        singleLine = true,
                        isError = state.titleError != null,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    state.titleError?.let { err ->
                        Text(err, color = KamattaColors.Error, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    }
                }

                // カテゴリ(固定 6 種: ADR-0029・sd12-8〜9)
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    FieldLabel("カテゴリ", required = true)
                    val categories = ScheduleCategoryOption.entries
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        categories.chunked(3).forEach { rowItems ->
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                rowItems.forEach { opt ->
                                    val isSelected = state.category == opt.code
                                    val color = scheduleCategoryColor(opt.code)
                                    Surface(
                                        shape = RoundedCornerShape(12.dp),
                                        color = if (isSelected) color else KamattaColors.Surface,
                                        border = BorderStroke(1.dp, color),
                                        modifier = Modifier
                                            .weight(1f)
                                            .clickable { presenter.selectCategory(opt.code) },
                                    ) {
                                        Row(
                                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 10.dp),
                                            horizontalArrangement = Arrangement.Center,
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            Box(
                                                modifier = Modifier
                                                    .size(8.dp)
                                                    .clip(CircleShape)
                                                    .background(if (isSelected) Color.White else color),
                                            )
                                            Spacer(modifier = Modifier.width(5.dp))
                                            Text(
                                                text = opt.label,
                                                fontSize = 12.sp,
                                                fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                                                color = if (isSelected) Color.White else KamattaColors.TextPrimary,
                                                maxLines = 1,
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // 終日トグル(sd12-10〜12)
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = KamattaColors.Surface,
                    border = BorderStroke(1.dp, KamattaColors.BorderStrong),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text("終日", fontSize = 14.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
                        Switch(
                            checked = state.allDay,
                            onCheckedChange = { presenter.toggleAllDay(it) },
                        )
                    }
                }

                // 開始日時
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    FieldLabel("開始", required = true)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OutlinedTextField(
                            value = state.startDateText,
                            onValueChange = { presenter.updateStartDate(it) },
                            label = { Text("開始日 (YYYY-MM-DD)") },
                            singleLine = true,
                            isError = state.timeError != null,
                            modifier = Modifier.weight(1f),
                        )
                        if (!state.allDay) {
                            OutlinedTextField(
                                value = state.startTimeText,
                                onValueChange = { presenter.updateStartTime(it) },
                                label = { Text("時刻") },
                                placeholder = { Text("10:00") },
                                singleLine = true,
                                isError = state.timeError != null,
                                modifier = Modifier.width(116.dp),
                            )
                        }
                    }
                }

                // 終了日時
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    FieldLabel("終了", required = true)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OutlinedTextField(
                            value = state.endDateText,
                            onValueChange = { presenter.updateEndDate(it) },
                            label = { Text("終了日 (YYYY-MM-DD)") },
                            singleLine = true,
                            isError = state.timeError != null,
                            modifier = Modifier.weight(1f),
                        )
                        if (!state.allDay) {
                            OutlinedTextField(
                                value = state.endTimeText,
                                onValueChange = { presenter.updateEndTime(it) },
                                label = { Text("時刻") },
                                placeholder = { Text("11:00") },
                                singleLine = true,
                                isError = state.timeError != null,
                                modifier = Modifier.width(116.dp),
                            )
                        }
                    }
                    state.timeError?.let { err ->
                        Text(err, color = KamattaColors.Error, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    }
                }

                // 場所(任意)
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    FieldLabel("場所（任意）", required = false)
                    OutlinedTextField(
                        value = state.place,
                        onValueChange = { presenter.updatePlace(it) },
                        placeholder = { Text("例：3号館 201") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                // メモ(任意)
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    FieldLabel("メモ（任意・${SCHEDULE_MEMO_MAX_LENGTH}文字まで）", required = false)
                    OutlinedTextField(
                        value = state.memo,
                        onValueChange = { presenter.updateMemo(it) },
                        placeholder = { Text("持ち物や連絡事項など") },
                        minLines = 3,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                state.validationError?.let { err ->
                    Text(err, color = KamattaColors.Error, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                }
                state.errorMessage?.let { err ->
                    Surface(
                        shape = RoundedCornerShape(10.dp),
                        color = KamattaColors.ErrorContainer,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(err, color = KamattaColors.ErrorDark, fontSize = 13.sp, modifier = Modifier.padding(12.dp))
                    }
                }
            }

            // 下部アクションバー
            Surface(color = KamattaColors.Surface) {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    HorizontalDivider(color = KamattaColors.Border)
                    Spacer(modifier = Modifier.height(8.dp))
                    if (state.isEditMode) {
                        TextButton(
                            onClick = { showDeleteDialog = true },
                            enabled = !state.isSubmitting && !state.isDeleting,
                        ) {
                            Text(
                                text = "この予定を削除",
                                color = KamattaColors.Error,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
                    }
                    Button(
                        onClick = {
                            scope.launch {
                                if (presenter.submit()) {
                                    onSavedOrDeleted()
                                }
                            }
                        },
                        enabled = !state.isSubmitting && !state.isDeleting,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = KamattaColors.Primary,
                            contentColor = KamattaColors.TextPrimary,
                        ),
                        shape = RoundedCornerShape(12.dp),
                        modifier = Modifier.fillMaxWidth().height(48.dp),
                    ) {
                        if (state.isSubmitting) {
                            CircularProgressIndicator(modifier = Modifier.size(20.dp))
                        } else {
                            Text(
                                text = if (state.isEditMode) "保存する" else "追加する",
                                fontSize = 15.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
                    }
                }
            }
        }
    }

    if (showDeleteDialog) {
        AlertDialog(
            onDismissRequest = { if (!state.isDeleting) showDeleteDialog = false },
            title = { Text("予定を削除") },
            text = { Text("この予定を削除しますか？") },
            confirmButton = {
                TextButton(
                    enabled = !state.isDeleting,
                    onClick = {
                        scope.launch {
                            if (presenter.deleteEditingSchedule()) {
                                showDeleteDialog = false
                                onSavedOrDeleted()
                            }
                        }
                    },
                ) {
                    Text("削除", color = KamattaColors.Error, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(
                    enabled = !state.isDeleting,
                    onClick = { showDeleteDialog = false },
                ) {
                    Text("キャンセル")
                }
            },
        )
    }
}

@Composable
private fun FieldLabel(label: String, required: Boolean) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(
            text = label,
            fontSize = 13.sp,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
        )
        if (required) {
            Text(
                text = " *",
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.Error,
            )
        }
    }
}
