package jp.kamatta.app.ui

// sd20 プロフィール編集画面(名前・学年・自己紹介・画像のアップロード(外の URL は入れられない)。カレッジ・学科は編集不可: product-specs/アカウントと設定.md)。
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.util.codePointLength
import kotlinx.coroutines.launch

@Composable
fun ProfileEditScreen(
    presenter: ProfileEditPresenter,
    onBack: () -> Unit,
    onSaved: () -> Unit,
    onSessionExpired: () -> Unit,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()

    LaunchedEffect(presenter) {
        presenter.load()
    }
    LaunchedEffect(ui.saved) {
        if (ui.saved) onSaved()
    }
    LaunchedEffect(ui.sessionExpired) {
        if (ui.sessionExpired) onSessionExpired()
    }

    Scaffold(
        containerColor = KamattaColors.Background,
        topBar = {
            Column(modifier = Modifier.background(KamattaColors.Surface)) {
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
                        text = "プロフィール編集",
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        },
    ) { innerPadding ->
        if (ui.isLoading) {
            Box(
                modifier = Modifier.fillMaxSize().padding(innerPadding),
                contentAlignment = Alignment.Center,
            ) {
                CircularProgressIndicator()
            }
            return@Scaffold
        }

        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            if (ui.errorMessage != null) {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                    color = KamattaColors.ErrorContainer,
                ) {
                    Text(
                        text = ui.errorMessage.orEmpty(),
                        fontSize = 12.sp,
                        color = KamattaColors.ErrorDark,
                        modifier = Modifier.padding(10.dp),
                    )
                }
            }
            if (ui.infoMessage != null) {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                    color = KamattaColors.PrimaryContainer,
                ) {
                    Text(
                        text = ui.infoMessage.orEmpty(),
                        fontSize = 12.sp,
                        color = KamattaColors.OnPrimaryContainer,
                        modifier = Modifier.padding(10.dp),
                    )
                }
            }
            if (ui.validationError != null) {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                    color = KamattaColors.ErrorContainer,
                ) {
                    Text(
                        text = ui.validationError.orEmpty(),
                        fontSize = 12.sp,
                        color = KamattaColors.ErrorDark,
                        modifier = Modifier.padding(10.dp),
                    )
                }
            }

            // ヘッダー画像(写真を選んでアップロードするだけ。外の URL は入れられない: sd20・ADR-0069)
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text("ヘッダー画像", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        if (ui.headerStoragePath.isNotEmpty()) {
                            TextButton(
                                onClick = { presenter.clearHeader() },
                                enabled = !ui.isUploadingImage && !ui.isSaving,
                            ) {
                                Text("外す", color = KamattaColors.TextSecondary)
                            }
                        }
                        TextButton(
                            onClick = { scope.launch { presenter.pickAndUploadHeader() } },
                            enabled = !ui.isUploadingImage && !ui.isSaving,
                        ) {
                            Text("ヘッダーを変更", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                        }
                    }
                }
                ProfileHeaderBanner(
                    headerUrl = ui.headerPreviewUrl,
                    localBytes = ui.uploadedHeader?.bytes,
                    height = 112.dp,
                    modifier = Modifier.clip(RoundedCornerShape(12.dp)),
                )
                if (ui.headerStoragePath.isEmpty()) {
                    Text(
                        text = "未設定",
                        fontSize = 12.sp,
                        color = KamattaColors.TextSecondary,
                    )
                }
            }

            // アイコン画像(写真を選んでアップロードするだけ。外の URL は入れられない: sd20・ADR-0069)
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text("アイコン画像", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        if (ui.iconStoragePath.isNotEmpty()) {
                            TextButton(
                                onClick = { presenter.clearIcon() },
                                enabled = !ui.isUploadingImage && !ui.isSaving,
                            ) {
                                Text("外す", color = KamattaColors.TextSecondary)
                            }
                        }
                        TextButton(
                            onClick = { scope.launch { presenter.pickAndUploadIcon() } },
                            enabled = !ui.isUploadingImage && !ui.isSaving,
                        ) {
                            Text("アイコンを変更", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                        }
                    }
                }
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    UserAvatar(
                        iconUrl = ui.iconPreviewUrl,
                        displayName = ui.displayName,
                        size = 64.dp,
                        fontSize = 22.sp,
                        localBytes = ui.uploadedIcon?.bytes,
                        contentDescription = "${ui.displayName.ifEmpty { "ユーザー" }}のアイコン",
                    )
                    if (ui.iconStoragePath.isEmpty()) {
                        Text(
                            text = "未設定",
                            fontSize = 12.sp,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
            }

            // 名前(必須、100 文字以内)
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("名前", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
                OutlinedTextField(
                    value = ui.displayName,
                    onValueChange = { presenter.updateDisplayName(it) },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    placeholder = { Text("表示名を入力してください") },
                )
            }

            // カレッジ・学科(読み取り専用: product-specs/アカウントと設定.md)
            if (!ui.isStaff) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("カレッジ・学科", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
                    Surface(
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(12.dp),
                        color = KamattaColors.SurfaceVariant,
                        border = BorderStroke(1.dp, KamattaColors.Border),
                    ) {
                        val aff = listOfNotNull(ui.college, ui.departmentName)
                            .joinToString("・")
                            .ifEmpty { "未設定" }
                        Text(
                            text = aff,
                            fontSize = 14.sp,
                            color = KamattaColors.TextSecondary,
                            modifier = Modifier.padding(14.dp),
                        )
                    }
                    Text(
                        text = "学籍番号から自動で設定されます(変更できません)",
                        fontSize = 12.sp,
                        color = KamattaColors.TextSecondary,
                    )
                }

                // 学年(学生のみ 1〜4 年または未設定から選択)
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("学年", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        val options: List<Pair<Int?, String>> = listOf(null to "未設定") +
                            ui.availableGrades.map { it to "${it}年" }
                        options.forEach { (gradeVal, label) ->
                            val selected = ui.grade == gradeVal
                            Surface(
                                shape = RoundedCornerShape(10.dp),
                                color = if (selected) KamattaColors.PrimaryContainer else KamattaColors.Surface,
                                border = BorderStroke(
                                    1.dp,
                                    if (selected) KamattaColors.Primary else KamattaColors.BorderStrong,
                                ),
                                modifier = Modifier
                                    .weight(1f)
                                    .clickable { presenter.selectGrade(gradeVal) },
                            ) {
                                Box(
                                    modifier = Modifier.padding(vertical = 10.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = label,
                                        fontSize = 13.sp,
                                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
                                        color = KamattaColors.TextPrimary,
                                    )
                                }
                            }
                        }
                    }
                }
            } else {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(12.dp),
                    color = KamattaColors.SurfaceVariant,
                ) {
                    Text(
                        text = "区分: 教職員(所属学科・学年は設定対象外です)",
                        fontSize = 12.sp,
                        color = KamattaColors.TextSecondary,
                        modifier = Modifier.padding(12.dp),
                    )
                }
            }

            // 自己紹介(200 文字以内)
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text("自己紹介", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
                    Text(
                        text = "${ui.bio.trim().codePointLength()}/200",
                        fontSize = 12.sp,
                        color = KamattaColors.TextSecondary,
                    )
                }
                OutlinedTextField(
                    value = ui.bio,
                    onValueChange = { presenter.updateBio(it) },
                    modifier = Modifier.fillMaxWidth(),
                    minLines = 3,
                    maxLines = 5,
                    placeholder = { Text("自己紹介(200文字以内)") },
                )
            }

            Spacer(modifier = Modifier.height(4.dp))
            // sd20-14〜27: 保存ボタン
            Button(
                onClick = { scope.launch { presenter.save() } },
                enabled = !ui.isSaving && !ui.isUploadingImage,
                modifier = Modifier.fillMaxWidth().height(48.dp),
                shape = RoundedCornerShape(12.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = KamattaColors.Primary,
                    contentColor = KamattaColors.TextPrimary,
                ),
            ) {
                Text(
                    text = if (ui.isSaving) "保存中..." else "保存",
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
        }
    }
}
