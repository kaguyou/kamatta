package jp.kamatta.app.ui

// sd20 プロフィール編集画面(名前・学年・自己紹介・画像のアップロード(外の URL は入れられない)。カレッジ・学科は編集不可: product-specs/アカウントと設定.md)。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_shape_5707c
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
        presenter.loadIfNeeded()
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
            // fragment_profile_edit.xml: 戻る(角丸の黄色い地)・「プロフィール編集」・通知ベル
            BackTopBar(title = "プロフィール編集", onBack = onBack, showBell = true)
        },
    ) { innerPadding ->
        if (ui.isLoading) {
            LoadingBox(Modifier.padding(innerPadding))
            return@Scaffold
        }

        val imageBusy = ui.isUploadingImage || ui.isSaving
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            ui.errorMessage?.let { ErrorBanner(it) }
            ui.infoMessage?.let { InfoBanner(it) }
            ui.validationError?.let { ErrorBanner(it) }

            // ヘッダー画像(写真を選んでアップロードするだけ。外の URL は入れられない: sd20・ADR-0069)
            // fragment_profile_edit.xml: 高さ 104・角丸 16 の枠の右下に白い「ヘッダーを変更」
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Box(modifier = Modifier.fillMaxWidth()) {
                    ProfileHeaderBanner(
                        headerUrl = ui.headerPreviewUrl,
                        localBytes = ui.uploadedHeader?.bytes,
                        height = 104.dp,
                        modifier = Modifier
                            .clip(RoundedCornerShape(16.dp))
                            .border(1.dp, KamattaColors.Avatar, RoundedCornerShape(16.dp)),
                    )
                    KamattaButton(
                        text = "ヘッダーを変更",
                        onClick = { scope.launch { presenter.pickAndUploadHeader() } },
                        enabled = !imageBusy,
                        style = KamattaButtonStyle.Outlined,
                        size = KamattaButtonSize.Medium,
                        modifier = Modifier.align(Alignment.BottomEnd).padding(9.dp),
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    if (ui.headerStoragePath.isEmpty()) {
                        FieldHelper("ヘッダー画像: 未設定")
                    } else {
                        Spacer(Modifier.width(1.dp))
                        KamattaTextButton(
                            text = "外す",
                            onClick = { presenter.clearHeader() },
                            enabled = !imageBusy,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
            }

            // アイコン画像(写真を選んでアップロードするだけ。外の URL は入れられない: sd20・ADR-0069)
            // fragment_profile_edit.xml: 72dp の丸の右に「アイコンを変更」(primary_container)
            Row(verticalAlignment = Alignment.CenterVertically) {
                UserAvatar(
                    iconUrl = ui.iconPreviewUrl,
                    displayName = ui.displayName,
                    size = 72.dp,
                    localBytes = ui.uploadedIcon?.bytes,
                    contentDescription = "${ui.displayName.ifEmpty { "ユーザー" }}のアイコン",
                )
                Spacer(Modifier.width(14.dp))
                KamattaButton(
                    text = "アイコンを変更",
                    onClick = { scope.launch { presenter.pickAndUploadIcon() } },
                    enabled = !imageBusy,
                    style = KamattaButtonStyle.Secondary,
                    size = KamattaButtonSize.Medium,
                )
                Spacer(Modifier.width(8.dp))
                if (ui.iconStoragePath.isNotEmpty()) {
                    KamattaTextButton(
                        text = "外す",
                        onClick = { presenter.clearIcon() },
                        enabled = !imageBusy,
                        color = KamattaColors.TextSecondary,
                    )
                } else {
                    FieldHelper("未設定")
                }
            }

            // 名前(必須、100 文字以内)
            Column {
                FieldLabel("名前", required = true)
                KamattaTextField(
                    value = ui.displayName,
                    onValueChange = { presenter.updateDisplayName(it) },
                    placeholder = "表示名を入力してください",
                    contentDescription = "名前",
                    modifier = Modifier.padding(top = 6.dp),
                )
            }

            // カレッジ・学科(読み取り専用: product-specs/アカウントと設定.md)
            if (!ui.isStaff) {
                Column {
                    FieldLabel("カレッジ・学科")
                    val aff = listOfNotNull(ui.college, ui.departmentName)
                        .joinToString("・")
                        .ifEmpty { "未設定" }
                    ReadOnlyField(aff, Modifier.padding(top = 6.dp))
                    Row(
                        modifier = Modifier.padding(top = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        KamattaIcon(Res.drawable.ic_shape_5707c, null, 14.dp, KamattaColors.TextSecondary)
                        Spacer(Modifier.width(6.dp))
                        Text(
                            text = "学籍番号から自動で設定されます(変更できません)",
                            fontSize = KamattaTextSize.T12,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }

                // 学年(学生のみ 1〜4 年または未設定から選択)
                Column {
                    FieldLabel("学年")
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        val options: List<Pair<Int?, String>> = listOf(null to "未設定") +
                            ui.availableGrades.map { it to "${it}年" }
                        options.forEach { (gradeVal, label) ->
                            OptionChip(
                                label = label,
                                selected = ui.grade == gradeVal,
                                onClick = { presenter.selectGrade(gradeVal) },
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }
            } else {
                InfoBanner("区分: 教職員(所属学科・学年は設定対象外です)")
            }

            // 自己紹介(200 文字以内)
            Column {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    FieldLabel("自己紹介")
                    FieldHelper("${ui.bio.trim().codePointLength()}/200")
                }
                KamattaTextField(
                    value = ui.bio,
                    onValueChange = { presenter.updateBio(it) },
                    placeholder = "自己紹介(200文字以内)",
                    singleLine = false,
                    maxLines = 5,
                    minHeight = 98.dp,
                    contentDescription = "自己紹介",
                    modifier = Modifier.padding(top = 6.dp),
                )
            }

            // sd20-14〜27: 保存ボタン(btn5: primary・角丸 12・高さ 48)
            KamattaButton(
                text = if (ui.isSaving) "保存中..." else "保存",
                onClick = { scope.launch { presenter.save() } },
                enabled = !ui.isSaving && !ui.isUploadingImage,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

/** 変えられない項目の箱(bg_r12_surface_variant_line_border: 高さ 48・15sp・text_secondary)。 */
@Composable
private fun ReadOnlyField(text: String, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(12.dp)
    Box(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(shape)
            .background(KamattaColors.SurfaceVariant)
            .border(1.dp, KamattaColors.Border, shape)
            .padding(horizontal = 15.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        Text(text = text, fontSize = KamattaTextSize.T15, color = KamattaColors.TextSecondary)
    }
}
