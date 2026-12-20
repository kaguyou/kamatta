package jp.kamatta.app.ui

// sd04 投稿作成画面(本文・写真/動画・アンケート・公開範囲・場所・下書き保存/復元)。
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.util.codePointLength
import kotlinx.coroutines.launch

@Composable
fun PostComposerScreen(
    presenter: PostComposerPresenter,
    onClose: () -> Unit,
    onPublished: () -> Unit,
    onSessionExpired: () -> Unit,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()
    var showDraftsDialog by remember { mutableStateOf(false) }
    var showVisibilityDialog by remember { mutableStateOf(false) }
    var showPlaceInput by remember { mutableStateOf(false) }
    var showSaveDraftConfirm by remember { mutableStateOf(false) }

    LaunchedEffect(presenter) {
        presenter.loadInitial()
    }
    LaunchedEffect(ui.sessionExpired) {
        if (ui.sessionExpired) onSessionExpired()
    }

    // sd04-53〜63: 閉じる際の下書き保存確認ダイアログ
    if (showSaveDraftConfirm) {
        AlertDialog(
            onDismissRequest = { showSaveDraftConfirm = false },
            title = { Text("下書きに保存しますか？", fontWeight = FontWeight.Bold) },
            text = { Text("入力中の本文・公開範囲・アンケートを下書きとして保存できます。") },
            confirmButton = {
                TextButton(
                    onClick = {
                        showSaveDraftConfirm = false
                        scope.launch {
                            if (presenter.saveDraft()) onClose()
                        }
                    },
                ) {
                    Text("保存する", fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                Row {
                    TextButton(onClick = { showSaveDraftConfirm = false }) {
                        Text("キャンセル")
                    }
                    TextButton(
                        onClick = {
                            showSaveDraftConfirm = false
                            onClose()
                        },
                    ) {
                        Text("保存しない", color = KamattaColors.Error)
                    }
                }
            },
        )
    }

    // sd04-7〜17: 下書き一覧ダイアログ
    if (showDraftsDialog) {
        AlertDialog(
            onDismissRequest = { showDraftsDialog = false },
            title = { Text("下書き (${ui.drafts.size}件)", fontWeight = FontWeight.Bold) },
            text = {
                if (ui.drafts.isEmpty()) {
                    Text("保存された下書きはありません。", color = KamattaColors.TextSecondary)
                } else {
                    Column(
                        modifier = Modifier.verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        ui.drafts.forEach { draft ->
                            Surface(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                        presenter.selectDraft(draft)
                                        if (!draft.place.isNullOrBlank()) showPlaceInput = true
                                        showDraftsDialog = false
                                    },
                                shape = RoundedCornerShape(10.dp),
                                color = KamattaColors.Background,
                                border = BorderStroke(1.dp, KamattaColors.Border),
                            ) {
                                Column(modifier = Modifier.padding(10.dp)) {
                                    Text(
                                        text = draft.body.ifBlank { "(本文なし)" },
                                        fontSize = 13.sp,
                                        color = KamattaColors.TextPrimary,
                                        maxLines = 2,
                                    )
                                    val meta = buildList {
                                        add(
                                            if (draft.visibility == "selected_departments") {
                                                "学科限定(${draft.visibilityDepartmentIds.size}件)"
                                            } else {
                                                "学内全体"
                                            },
                                        )
                                        if (draft.pollOptions.isNotEmpty()) {
                                            add("アンケート(${draft.pollOptions.size}択)")
                                        }
                                    }.joinToString(" ・ ")
                                    Text(
                                        text = meta,
                                        fontSize = 11.sp,
                                        color = KamattaColors.TextSecondary,
                                    )
                                }
                            }
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showDraftsDialog = false }) {
                    Text("閉じる")
                }
            },
        )
    }

    // sd04-5: 公開範囲選択ダイアログ(学内全体 / 選んだ学科だけ・カレッジ一括選択可)
    if (showVisibilityDialog) {
        AlertDialog(
            onDismissRequest = { showVisibilityDialog = false },
            title = { Text("公開範囲", fontWeight = FontWeight.Bold) },
            text = {
                Column(
                    modifier = Modifier.verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { presenter.setVisibilityWholeCampus() }
                            .padding(vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Checkbox(
                            checked = ui.visibility == "whole_campus",
                            onCheckedChange = { presenter.setVisibilityWholeCampus() },
                        )
                        Text("学内全体", fontWeight = FontWeight.Bold, fontSize = 14.sp)
                    }
                    HorizontalDivider(color = KamattaColors.Border)
                    Text(
                        text = "選んだ学科だけ(カレッジを押すとその学科をまとめて選択)",
                        fontSize = 12.sp,
                        color = KamattaColors.TextSecondary,
                    )
                    if (ui.departments.isEmpty()) {
                        Text(
                            text = "学科マスタが登録されていません",
                            fontSize = 12.sp,
                            color = KamattaColors.TextSecondary,
                        )
                    } else {
                        val grouped = ui.departments.groupBy { it.college }
                        grouped.forEach { (college, depts) ->
                            val allSelected = depts.all { it.departmentId in ui.selectedDepartmentIds }
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { presenter.toggleCollege(college) }
                                    .padding(top = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Checkbox(
                                    checked = ui.visibility == "selected_departments" && allSelected,
                                    onCheckedChange = { presenter.toggleCollege(college) },
                                )
                                Text(college, fontWeight = FontWeight.Bold, fontSize = 13.sp)
                            }
                            depts.forEach { dept ->
                                val checked = ui.visibility == "selected_departments" &&
                                    dept.departmentId in ui.selectedDepartmentIds
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clickable { presenter.toggleDepartment(dept.departmentId) }
                                        .padding(start = 24.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Checkbox(
                                        checked = checked,
                                        onCheckedChange = { presenter.toggleDepartment(dept.departmentId) },
                                    )
                                    Text(dept.departmentName, fontSize = 13.sp)
                                }
                            }
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showVisibilityDialog = false }) {
                    Text("完了", fontWeight = FontWeight.Bold)
                }
            },
        )
    }

    Scaffold(
        containerColor = KamattaColors.Surface,
        topBar = {
            Column(modifier = Modifier.background(KamattaColors.Surface)) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    TextButton(
                        onClick = {
                            if (ui.hasUnsavedContent()) {
                                showSaveDraftConfirm = true
                            } else {
                                onClose()
                            }
                        },
                    ) {
                        Text("閉じる", color = KamattaColors.TextPrimary)
                    }
                    Text(
                        text = "新規投稿",
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        TextButton(
                            onClick = {
                                scope.launch { presenter.refreshDrafts() }
                                showDraftsDialog = true
                            },
                        ) {
                            Text(
                                text = "下書き(${ui.drafts.size})",
                                fontSize = 13.sp,
                                color = KamattaColors.TextSecondary,
                            )
                        }
                        Button(
                            onClick = {
                                scope.launch {
                                    if (presenter.submitPost()) onPublished()
                                }
                            },
                            enabled = !ui.isSubmitting,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = KamattaColors.Primary,
                                contentColor = KamattaColors.TextPrimary,
                            ),
                            shape = RoundedCornerShape(10.dp),
                        ) {
                            Text(if (ui.isSubmitting) "送信中" else "投稿", fontWeight = FontWeight.Bold)
                        }
                    }
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (ui.validationError != null) {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                    color = KamattaColors.ErrorContainer,
                ) {
                    Text(
                        text = ui.validationError.orEmpty(),
                        fontSize = 13.sp,
                        color = KamattaColors.ErrorDark,
                        modifier = Modifier.padding(12.dp),
                    )
                }
            }
            if (ui.errorMessage != null) {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                    color = KamattaColors.ErrorContainer,
                ) {
                    Text(
                        text = ui.errorMessage.orEmpty(),
                        fontSize = 13.sp,
                        color = KamattaColors.ErrorDark,
                        modifier = Modifier.padding(12.dp),
                    )
                }
            }

            // 本文入力(300 文字まで)
            OutlinedTextField(
                value = ui.body,
                onValueChange = { presenter.updateBody(it) },
                modifier = Modifier.fillMaxWidth().height(150.dp),
                placeholder = { Text("いま何してる？学内の出来事を共有しよう") },
                supportingText = { Text("${ui.body.codePointLength()} / 300") },
            )

            // オプションチップ(公開範囲・場所・アンケート: fragment_post_new_d.xml)
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedButton(
                    onClick = { showVisibilityDialog = true },
                    shape = RoundedCornerShape(18.dp),
                ) {
                    Text(ui.visibilityLabel(), fontSize = 12.sp)
                }
                OutlinedButton(
                    onClick = { showPlaceInput = !showPlaceInput },
                    shape = RoundedCornerShape(18.dp),
                ) {
                    Text(if (ui.place.isNotBlank()) "場所:設定済" else "場所", fontSize = 12.sp)
                }
                OutlinedButton(
                    onClick = { presenter.togglePollEnabled() },
                    shape = RoundedCornerShape(18.dp),
                ) {
                    Text(if (ui.pollEnabled) "アンケート ON" else "アンケート", fontSize = 12.sp)
                }
            }

            // 写真・動画添付(sd04-3〜4: 写真 4 枚まで か 動画 1 本)
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedButton(
                    onClick = { scope.launch { presenter.pickPhotos() } },
                    enabled = !ui.hasVideo && ui.attachedMedia.size < 4,
                    modifier = Modifier.weight(1f),
                ) {
                    Text("写真を選ぶ (${if (ui.hasPhotos) ui.attachedMedia.size else 0}/4)", fontSize = 12.sp)
                }
                OutlinedButton(
                    onClick = { scope.launch { presenter.pickVideo() } },
                    enabled = !ui.hasPhotos,
                    modifier = Modifier.weight(1f),
                ) {
                    Text(if (ui.hasVideo) "動画 1/1" else "動画を選ぶ (1本)", fontSize = 12.sp)
                }
            }

            if (ui.attachedMedia.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    ui.attachedMedia.forEachIndexed { idx, media ->
                        Surface(
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(10.dp),
                            color = KamattaColors.Background,
                            border = BorderStroke(1.dp, KamattaColors.Border),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                if (!media.isVideo) {
                                    KamattaAsyncImage(
                                        localBytes = media.bytes,
                                        contentDescription = "選択した写真 ${idx + 1}",
                                        modifier = Modifier
                                            .size(44.dp)
                                            .clip(RoundedCornerShape(8.dp)),
                                        fallbackText = null,
                                    )
                                }
                                Text(
                                    text = "${idx + 1}. ${media.fileName} (${media.bytes.size} bytes)",
                                    fontSize = 12.sp,
                                    color = KamattaColors.TextPrimary,
                                    modifier = Modifier.weight(1f),
                                )
                                TextButton(onClick = { presenter.removeMediaAt(idx) }) {
                                    Text("外す", fontSize = 12.sp, color = KamattaColors.Error)
                                }
                            }
                        }
                    }
                }
            }

            if (showPlaceInput || ui.place.isNotBlank()) {
                OutlinedTextField(
                    value = ui.place,
                    onValueChange = { presenter.updatePlace(it) },
                    modifier = Modifier.fillMaxWidth(),
                    label = { Text("場所(任意)") },
                    singleLine = true,
                )
            }

            if (ui.pollEnabled) {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(12.dp),
                    color = KamattaColors.Background,
                    border = BorderStroke(1.dp, KamattaColors.Border),
                ) {
                    Column(
                        modifier = Modifier.padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = "アンケート選択肢 (2〜4個、各30文字以内)",
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                        )
                        ui.pollOptions.forEachIndexed { idx, opt ->
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                OutlinedTextField(
                                    value = opt,
                                    onValueChange = { presenter.updatePollOption(idx, it) },
                                    modifier = Modifier.weight(1f),
                                    label = { Text("選択肢 ${idx + 1}") },
                                    singleLine = true,
                                )
                                if (ui.pollOptions.size > 2) {
                                    TextButton(onClick = { presenter.removePollOption(idx) }) {
                                        Text("削除", color = KamattaColors.Error, fontSize = 12.sp)
                                    }
                                }
                            }
                        }
                        if (ui.pollOptions.size < 4) {
                            TextButton(onClick = { presenter.addPollOption() }) {
                                Text("＋ 選択肢を追加", color = KamattaColors.OnPrimaryContainer)
                            }
                        }
                    }
                }
            }

            Spacer(modifier = Modifier.height(16.dp))
        }
    }
}
