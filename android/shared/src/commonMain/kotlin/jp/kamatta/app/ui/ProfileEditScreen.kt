package jp.kamatta.app.ui

// sd20 プロフィール編集画面(名前・学年・自己紹介・画像のアップロード(外の URL は入れられない)。カレッジ・学科は編集不可: product-specs/アカウントと設定.md)。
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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_chevron_down_22
import jp.kamatta.app.generated.resources.ic_shape_5707c
import jp.kamatta.app.generated.resources.ic_shape_d3073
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
            // fragment_profile_edit.xml: 高さ 104・角丸 16・c_fff0bf の地・avatar の線。未設定なら真ん中に ic_shape_d3073、
            // 右下に白い「ヘッダーを変更」(on_primary_container・13sp)
            Column {
                val headerShape = RoundedCornerShape(16.dp)
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(104.dp)
                        .clip(headerShape)
                        .background(KamattaColors.CFFF0BF)
                        .border(1.dp, KamattaColors.Avatar, headerShape),
                    contentAlignment = Alignment.Center,
                ) {
                    if (profileEditHasHeader(ui.headerPreviewUrl, ui.uploadedHeader != null)) {
                        ProfileHeaderBanner(
                            headerUrl = ui.headerPreviewUrl,
                            localBytes = ui.uploadedHeader?.bytes,
                            height = 104.dp,
                        )
                    } else {
                        KamattaIcon(Res.drawable.ic_shape_d3073, null, 32.dp, KamattaColors.OnPrimaryContainer)
                    }
                    ProfileEditImageButton(
                        text = "ヘッダーを変更",
                        onClick = { scope.launch { presenter.pickAndUploadHeader() } },
                        enabled = !imageBusy,
                        background = KamattaColors.White,
                        modifier = Modifier.align(Alignment.BottomEnd).padding(end = 9.dp, bottom = 9.dp),
                    )
                }
                // 画像を外す(レイアウトに無いが sd20 の「空で送ると外す」のため、枠の下に小さく残す)
                if (ui.headerStoragePath.isNotEmpty()) {
                    KamattaTextButton(
                        text = "ヘッダー画像を外す",
                        onClick = { presenter.clearHeader() },
                        enabled = !imageBusy,
                        color = KamattaColors.TextSecondary,
                        fontSize = KamattaTextSize.T12,
                        modifier = Modifier.align(Alignment.End),
                    )
                }
            }

            // アイコン画像(写真を選んでアップロードするだけ。外の URL は入れられない: sd20・ADR-0069)
            // fragment_profile_edit.xml: 72dp の丸の右 14dp に「アイコンを変更」(primary_container・13sp・高さ 44)
            Row(verticalAlignment = Alignment.CenterVertically) {
                UserAvatar(
                    iconUrl = ui.iconPreviewUrl,
                    displayName = ui.displayName,
                    size = 72.dp,
                    localBytes = ui.uploadedIcon?.bytes,
                    contentDescription = "${ui.displayName.ifEmpty { "ユーザー" }}のアイコン",
                )
                Spacer(Modifier.width(14.dp))
                ProfileEditImageButton(
                    text = "アイコンを変更",
                    onClick = { scope.launch { presenter.pickAndUploadIcon() } },
                    enabled = !imageBusy,
                    background = KamattaColors.PrimaryContainer,
                )
                if (ui.iconStoragePath.isNotEmpty()) {
                    Spacer(Modifier.width(8.dp))
                    KamattaTextButton(
                        text = "外す",
                        onClick = { presenter.clearIcon() },
                        enabled = !imageBusy,
                        color = KamattaColors.TextSecondary,
                    )
                }
            }

            // 名前(100 文字以内。fragment_profile_edit.xml に「必須」の札は無い)
            Column {
                FieldLabel("名前")
                KamattaTextField(
                    value = ui.displayName,
                    onValueChange = { presenter.updateDisplayName(it) },
                    placeholder = "表示名を入力してください",
                    contentDescription = "名前",
                    modifier = Modifier.padding(top = 6.dp),
                )
            }

            if (!ui.isStaff) {
                // カレッジ・学科(読み取り専用: product-specs/アカウントと設定.md)と学年を 2:1 で横に並べる(fragment_profile_edit.xml)。
                // レイアウトの学年は読み取り専用だが、仕様は本人が選ぶ(留年・編入)ので、プルダウン(クラスの欄の形)にした。
                // クラスの欄は仕様で持たない(アカウントと設定.md)
                Column {
                    Row(modifier = Modifier.fillMaxWidth()) {
                        Column(modifier = Modifier.weight(2f)) {
                            FieldLabel("カレッジ・学科")
                            val aff = listOfNotNull(ui.college, ui.departmentName)
                                .joinToString("・")
                                .ifEmpty { "未設定" }
                            ReadOnlyField(aff, Modifier.padding(top = 6.dp))
                        }
                        Spacer(Modifier.width(12.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            FieldLabel("学年")
                            GradeDropdown(
                                selected = ui.grade,
                                options = ui.availableGrades,
                                onSelect = { presenter.selectGrade(it) },
                                modifier = Modifier.padding(top = 6.dp),
                            )
                        }
                    }
                    Row(
                        modifier = Modifier.padding(top = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        KamattaIcon(Res.drawable.ic_shape_5707c, null, 14.dp, KamattaColors.TextSecondary)
                        Spacer(Modifier.width(6.dp))
                        Text(
                            text = "カレッジ・学科は学籍番号から自動で設定されます",
                            fontSize = KamattaTextSize.T12,
                            color = KamattaColors.TextSecondary,
                        )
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

/** 学年の表示(未設定・N年)。 */
internal fun gradeLabel(grade: Int?): String = grade?.let { "${it}年" } ?: "未設定"

/** ヘッダー画像があるか(保存済みの閲覧 URL か、この画面でアップロードした画像)。無ければ枠に絵(ic_shape_d3073)を出す。 */
internal fun profileEditHasHeader(headerPreviewUrl: String?, hasUploaded: Boolean): Boolean =
    hasUploaded || !headerPreviewUrl.isNullOrBlank()

/** 「ヘッダーを変更」「アイコンを変更」(fragment_profile_edit.xml btn3・btn4: 角丸 12・高さ 44・左右 16・13sp 太字・on_primary_container)。 */
@Composable
private fun ProfileEditImageButton(
    text: String,
    onClick: () -> Unit,
    enabled: Boolean,
    background: Color,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .heightIn(min = 44.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (enabled) background else KamattaColors.Border)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            fontSize = KamattaTextSize.T13,
            fontWeight = FontWeight.Bold,
            color = if (enabled) KamattaColors.OnPrimaryContainer else KamattaColors.TextSecondary,
            maxLines = 1,
        )
    }
}

/**
 * 学年のプルダウン(fragment_profile_edit.xml sp1 の形: bg_r12_white_line_border_strong・高さ 48・15sp・右に ic_chevron_down_22)。
 * 選べるのは「未設定」と API が返す学年(sd20)。
 */
@Composable
private fun GradeDropdown(
    selected: Int?,
    options: List<Int>,
    onSelect: (Int?) -> Unit,
    modifier: Modifier = Modifier,
) {
    var expanded by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(12.dp)
    Box(modifier = modifier) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .clip(shape)
                .background(KamattaColors.White)
                .border(1.dp, KamattaColors.BorderStrong, shape)
                .clickable(role = Role.DropdownList) { expanded = true }
                .semantics { contentDescription = "学年: ${gradeLabel(selected)}" }
                .padding(start = 15.dp, end = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = gradeLabel(selected),
                fontSize = KamattaTextSize.T15,
                color = KamattaColors.TextPrimary,
                maxLines = 1,
                modifier = Modifier.weight(1f),
            )
            KamattaIcon(Res.drawable.ic_chevron_down_22, null, 22.dp, KamattaColors.TextSecondary)
        }
        KamattaDropdownMenu(expanded = expanded, onDismiss = { expanded = false }) {
            (listOf<Int?>(null) + options).forEach { g ->
                KamattaMenuItem(
                    label = gradeLabel(g),
                    onClick = {
                        expanded = false
                        onSelect(g)
                    },
                )
            }
        }
    }
}
