package jp.kamatta.app.ui

// sd04 投稿作成画面(本文・写真/動画・アンケート・公開範囲・場所・下書き保存/復元)。
// fragment_post_new_d.xml(本文 → 選んだ写真 → チップ → 下の写真・動画の欄)と fragment_post_new_e.xml(入力中はキーボードの上の帯)。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LocalTextStyle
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
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_add_18
import jp.kamatta.app.generated.resources.ic_camera
import jp.kamatta.app.generated.resources.ic_camera_24
import jp.kamatta.app.generated.resources.ic_chevron_down
import jp.kamatta.app.generated.resources.ic_close
import jp.kamatta.app.generated.resources.ic_close_12
import jp.kamatta.app.generated.resources.ic_close_16
import jp.kamatta.app.generated.resources.ic_globe
import jp.kamatta.app.generated.resources.ic_map
import jp.kamatta.app.generated.resources.ic_shape_3557b
import jp.kamatta.app.generated.resources.ic_shape_a06e0
import jp.kamatta.app.generated.resources.ic_shape_cd5d5
import jp.kamatta.app.util.codePointLength
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.DrawableResource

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
        KamattaDialog(
            title = "下書きに保存しますか？",
            message = "入力中の本文・公開範囲・アンケートを下書きとして保存できます。",
            confirmText = "保存する",
            confirmColor = KamattaColors.Primary,
            confirmTextColor = KamattaColors.TextPrimary,
            onConfirm = {
                showSaveDraftConfirm = false
                scope.launch {
                    if (presenter.saveDraft()) onClose()
                }
            },
            dismissText = "キャンセル",
            onDismiss = { showSaveDraftConfirm = false },
        ) {
            KamattaTextButton(
                text = "保存しない",
                color = KamattaColors.ErrorDark,
                onClick = {
                    showSaveDraftConfirm = false
                    onClose()
                },
            )
        }
    }

    // sd04-7〜17: 下書き一覧(下から出るシート)
    if (showDraftsDialog) {
        KamattaBottomSheet(onDismiss = { showDraftsDialog = false }) {
            Text(
                text = "下書き (${ui.drafts.size}件)",
                fontSize = KamattaTextSize.T18,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
                modifier = Modifier.padding(top = 16.dp, bottom = 12.dp),
            )
            if (ui.drafts.isEmpty()) {
                EmptyStateBox(text = "保存された下書きはありません。")
            } else {
                Column(
                    modifier = Modifier.verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    ui.drafts.forEach { draft ->
                        KamattaCard(
                            cornerRadius = 12.dp,
                            background = KamattaColors.Background,
                            onClick = {
                                presenter.selectDraft(draft)
                                if (!draft.place.isNullOrBlank()) showPlaceInput = true
                                showDraftsDialog = false
                            },
                        ) {
                            Column(modifier = Modifier.padding(horizontal = 13.dp, vertical = 11.dp)) {
                                Text(
                                    text = draft.body.ifBlank { "(本文なし)" },
                                    fontSize = KamattaTextSize.T14,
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
                                    fontSize = KamattaTextSize.T12,
                                    color = KamattaColors.TextSecondary,
                                    modifier = Modifier.padding(top = 2.dp),
                                )
                            }
                        }
                    }
                }
            }
            KamattaButton(
                text = "閉じる",
                onClick = { showDraftsDialog = false },
                style = KamattaButtonStyle.Outlined,
                size = KamattaButtonSize.Sheet,
                modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
            )
        }
    }

    // sd04-5: 公開範囲選択(学内全体 / 選んだ学科だけ・カレッジ一括選択可。下から出るシート)
    if (showVisibilityDialog) {
        KamattaBottomSheet(onDismiss = { showVisibilityDialog = false }) {
            Text(
                text = "公開範囲",
                fontSize = KamattaTextSize.T18,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
                modifier = Modifier.padding(top = 16.dp, bottom = 8.dp),
            )
            Column(
                modifier = Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                ComposerCheckRow(
                    label = "学内全体",
                    checked = ui.visibility == "whole_campus",
                    bold = true,
                    onToggle = { presenter.setVisibilityWholeCampus() },
                )
                HorizontalDivider(color = KamattaColors.Border)
                Text(
                    text = "選んだ学科だけ(カレッジを押すとその学科をまとめて選択)",
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.padding(vertical = 6.dp),
                )
                if (ui.departments.isEmpty()) {
                    Text(
                        text = "学科マスタが登録されていません",
                        fontSize = KamattaTextSize.T12,
                        color = KamattaColors.TextSecondary,
                    )
                } else {
                    val grouped = ui.departments.groupBy { it.college }
                    grouped.forEach { (college, depts) ->
                        val allSelected = depts.all { it.departmentId in ui.selectedDepartmentIds }
                        ComposerCheckRow(
                            label = college,
                            checked = ui.visibility == "selected_departments" && allSelected,
                            bold = true,
                            onToggle = { presenter.toggleCollege(college) },
                        )
                        depts.forEach { dept ->
                            ComposerCheckRow(
                                label = dept.departmentName,
                                checked = ui.visibility == "selected_departments" &&
                                    dept.departmentId in ui.selectedDepartmentIds,
                                bold = false,
                                startPadding = 24.dp,
                                onToggle = { presenter.toggleDepartment(dept.departmentId) },
                            )
                        }
                    }
                }
            }
            KamattaButton(
                text = "完了",
                onClick = { showVisibilityDialog = false },
                size = KamattaButtonSize.Sheet,
                modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
            )
        }
    }

    Scaffold(
        containerColor = KamattaColors.White,
        topBar = {
            // fragment_post_new_d.xml: 編集画面の小さいバー(地なしの ✕・「新規投稿」16sp・下書き(件数)・投稿)
            KamattaTopBarContainer(contentPadding = PaddingValues(12.dp, 10.dp, 12.dp, 11.dp)) {
                TopBarIconButton(
                    icon = Res.drawable.ic_close,
                    contentDescription = "閉じる",
                    style = TopBarButtonStyle.Plain,
                    onClick = {
                        if (ui.hasUnsavedContent()) {
                            showSaveDraftConfirm = true
                        } else {
                            onClose()
                        }
                    },
                )
                Text(
                    text = "新規投稿",
                    fontSize = KamattaTextSize.T16,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                    modifier = Modifier.weight(1f).padding(start = 12.dp),
                )
                Row(
                    modifier = Modifier
                        .padding(start = 8.dp)
                        .heightIn(min = 40.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .clickable {
                            scope.launch { presenter.refreshDrafts() }
                            showDraftsDialog = true
                        }
                        .padding(horizontal = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "下書き",
                        fontSize = KamattaTextSize.T13,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextSecondary,
                    )
                    Box(
                        modifier = Modifier
                            .padding(start = 4.dp)
                            .heightIn(min = 18.dp)
                            .clip(CircleShape)
                            .background(KamattaColors.CE9ECF3)
                            .padding(horizontal = 5.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = "${ui.drafts.size}",
                            fontSize = KamattaTextSize.T11,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                        )
                    }
                }
                KamattaButton(
                    text = if (ui.isSubmitting) "送信中" else "投稿",
                    onClick = {
                        scope.launch {
                            if (presenter.submitPost()) onPublished()
                        }
                    },
                    size = KamattaButtonSize.Medium,
                    enabled = !ui.isSubmitting,
                    modifier = Modifier.padding(start = 8.dp),
                )
            }
        },
    ) { innerPadding ->
        Column(modifier = Modifier.fillMaxSize().padding(innerPadding)) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .verticalScroll(rememberScrollState()),
            ) {
                if (ui.validationError != null) {
                    ErrorBanner(
                        message = ui.validationError.orEmpty(),
                        modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp),
                    )
                }
                if (ui.errorMessage != null) {
                    ErrorBanner(
                        message = ui.errorMessage.orEmpty(),
                        modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp),
                    )
                }

                // 本文入力(300 文字まで。枠なし 16sp)
                BasicTextField(
                    value = ui.body,
                    onValueChange = { presenter.updateBody(it) },
                    textStyle = LocalTextStyle.current.copy(fontSize = KamattaTextSize.T16, color = KamattaColors.TextPrimary),
                    cursorBrush = SolidColor(KamattaColors.OnPrimaryContainer),
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 150.dp)
                        .semantics { contentDescription = "本文" }
                        .padding(start = 16.dp, top = 14.dp, end = 16.dp),
                    decorationBox = { inner ->
                        Box {
                            if (ui.body.isEmpty()) {
                                Text(
                                    text = "いま何してる？学内の出来事を共有しよう",
                                    fontSize = KamattaTextSize.T16,
                                    color = KamattaColors.TextHint,
                                )
                            }
                            inner()
                        }
                    },
                )
                Text(
                    text = "${ui.body.codePointLength()} / 300",
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextSecondary,
                    textAlign = TextAlign.End,
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                )

                // 選んだ写真・動画(76×96 の角丸 12。右上の丸い ✕ で外す)
                if (ui.attachedMedia.isNotEmpty()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                            .padding(start = 16.dp, top = 10.dp, end = 16.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        ui.attachedMedia.forEachIndexed { idx, media ->
                            Box(
                                modifier = Modifier
                                    .size(width = 76.dp, height = 96.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(if (media.isVideo) KamattaColors.VideoBackground else KamattaColors.SurfaceVariant),
                            ) {
                                if (!media.isVideo) {
                                    KamattaAsyncImage(
                                        localBytes = media.bytes,
                                        contentDescription = "選択した写真 ${idx + 1}",
                                        modifier = Modifier.fillMaxSize(),
                                        fallbackText = null,
                                    )
                                } else {
                                    // 動画の印(左下の再生マーク)
                                    Row(
                                        modifier = Modifier
                                            .align(Alignment.BottomStart)
                                            .padding(6.dp)
                                            .clip(RoundedCornerShape(6.dp))
                                            .background(KamattaColors.TextPrimaryA99)
                                            .padding(horizontal = 5.dp, vertical = 1.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        KamattaIcon(Res.drawable.ic_shape_cd5d5, null, 10.dp, KamattaColors.White)
                                        Text(
                                            text = "動画",
                                            fontSize = KamattaTextSize.T11,
                                            fontWeight = FontWeight.Bold,
                                            color = KamattaColors.White,
                                            modifier = Modifier.padding(start = 3.dp),
                                        )
                                    }
                                }
                                Box(
                                    modifier = Modifier
                                        .align(Alignment.TopEnd)
                                        .padding(top = 4.dp, end = 4.dp)
                                        .size(24.dp)
                                        .clip(CircleShape)
                                        .background(KamattaColors.TextPrimaryAB2)
                                        .clickable { presenter.removeMediaAt(idx) }
                                        .semantics {
                                            contentDescription = if (media.isVideo) "動画を外す" else "写真${idx + 1}を外す"
                                        },
                                    contentAlignment = Alignment.Center,
                                ) {
                                    KamattaIcon(Res.drawable.ic_close_12, null, 12.dp, KamattaColors.White)
                                }
                            }
                        }
                    }
                }

                // オプションチップ(公開範囲・場所・アンケート: fragment_post_new_d.xml btn6〜8)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    ComposerOptionChip(
                        icon = Res.drawable.ic_globe,
                        iconSize = 12.dp,
                        label = ui.visibilityLabel(),
                        background = KamattaColors.Background,
                        showChevron = true,
                        onClick = { showVisibilityDialog = true },
                    )
                    ComposerOptionChip(
                        icon = Res.drawable.ic_map,
                        label = if (ui.place.isNotBlank()) "場所:設定済" else "場所",
                        background = if (showPlaceInput || ui.place.isNotBlank()) KamattaColors.PrimaryContainer else KamattaColors.White,
                        onClick = { showPlaceInput = !showPlaceInput },
                    )
                    ComposerOptionChip(
                        icon = Res.drawable.ic_shape_a06e0,
                        label = if (ui.pollEnabled) "アンケート ON" else "アンケート",
                        background = if (ui.pollEnabled) KamattaColors.PrimaryContainer else KamattaColors.White,
                        onClick = { presenter.togglePollEnabled() },
                    )
                }

                Column(
                    modifier = Modifier.padding(horizontal = 16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    if (showPlaceInput || ui.place.isNotBlank()) {
                        Column {
                            FieldLabel("場所(任意)")
                            KamattaTextField(
                                value = ui.place,
                                onValueChange = { presenter.updatePlace(it) },
                                placeholder = "場所(任意)",
                                contentDescription = "場所",
                                modifier = Modifier.padding(top = 6.dp),
                            )
                        }
                    }

                    if (ui.pollEnabled) {
                        KamattaCard(cornerRadius = 12.dp, background = KamattaColors.Background) {
                            Column(
                                modifier = Modifier.padding(12.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                FieldLabel("アンケート選択肢 (2〜4個、各30文字以内)")
                                ui.pollOptions.forEachIndexed { idx, opt ->
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        KamattaTextField(
                                            value = opt,
                                            onValueChange = { presenter.updatePollOption(idx, it) },
                                            placeholder = "選択肢 ${idx + 1}",
                                            contentDescription = "選択肢 ${idx + 1}",
                                            modifier = Modifier.weight(1f),
                                        )
                                        if (ui.pollOptions.size > 2) {
                                            TopBarIconButton(
                                                icon = Res.drawable.ic_close_16,
                                                contentDescription = "選択肢 ${idx + 1} を削除",
                                                onClick = { presenter.removePollOption(idx) },
                                                style = TopBarButtonStyle.Plain,
                                                tint = KamattaColors.TextSecondary,
                                                iconSize = 16.dp,
                                            )
                                        }
                                    }
                                }
                                if (ui.pollOptions.size < 4) {
                                    KamattaButton(
                                        text = "選択肢を追加",
                                        onClick = { presenter.addPollOption() },
                                        style = KamattaButtonStyle.Secondary,
                                        size = KamattaButtonSize.Small,
                                        icon = Res.drawable.ic_add_18,
                                    )
                                }
                            }
                        }
                    }

                    Spacer(modifier = Modifier.height(16.dp))
                }
            }

            // 写真・動画の追加(sd04-3〜4: 写真 4 枚まで か 動画 1 本)。
            // 入力中(キーボードが出ている間)はキーボードの上の帯(fragment_post_new_e.xml)、それ以外は下の欄(fragment_post_new_d.xml)。
            // デザインは端末の写真一覧をアプリの中に並べるが、OS の写真選択(MediaPicker)を開くボタンだけを置く(#152)
            val imeVisible = WindowInsets.ime.getBottom(LocalDensity.current) > 0
            val pickers = composerMediaPickers(ui.attachedMedia.size, ui.hasPhotos, ui.hasVideo)
            if (imeVisible) {
                ComposerMediaStrip(
                    pickers = pickers,
                    onPickPhotos = { scope.launch { presenter.pickPhotos() } },
                    onPickVideo = { scope.launch { presenter.pickVideo() } },
                )
            } else {
                ComposerMediaPanel(
                    pickers = pickers,
                    onPickPhotos = { scope.launch { presenter.pickPhotos() } },
                    onPickVideo = { scope.launch { presenter.pickVideo() } },
                )
            }
        }
    }
}

/** 写真・動画のボタンの文字と押せるか(写真は 4 枚まで、動画は 1 本で選び直せる。写真と動画は混ぜない。第 1 段までと同じ)。 */
internal data class ComposerMediaPickers(
    val photoLabel: String,
    val photoEnabled: Boolean,
    val videoLabel: String,
    val videoEnabled: Boolean,
)

internal fun composerMediaPickers(attachedCount: Int, hasPhotos: Boolean, hasVideo: Boolean): ComposerMediaPickers {
    val photoCount = if (hasPhotos) attachedCount else 0
    return ComposerMediaPickers(
        photoLabel = "写真 $photoCount/4",
        photoEnabled = !hasVideo && attachedCount < 4,
        videoLabel = "動画 ${if (hasVideo) 1 else 0}/1",
        videoEnabled = !hasPhotos,
    )
}

/**
 * 案D の下の欄(bg_white_edge_t_2 の上線・見出し 14sp 太字・96dp の 4 列の升目)。
 * 升目は「写真を選ぶ」「動画を選ぶ」の 2 つ(デザインの左上の黒い「撮影」と同じ形)。
 */
@Composable
private fun ComposerMediaPanel(pickers: ComposerMediaPickers, onPickPhotos: () -> Unit, onPickVideo: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(KamattaColors.White)
            .topBorder(KamattaColors.Border)
            .padding(top = 1.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().heightIn(min = 52.dp).padding(start = 16.dp, top = 6.dp, end = 16.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "写真・動画",
                fontSize = KamattaTextSize.T14,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.C000000,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = "写真は4枚まで・動画は1本",
                fontSize = KamattaTextSize.T12,
                color = KamattaColors.TextSecondary,
            )
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
            ComposerPickTile(
                icon = Res.drawable.ic_shape_3557b,
                label = "写真を選ぶ",
                count = pickers.photoLabel,
                enabled = pickers.photoEnabled,
                onClick = onPickPhotos,
                modifier = Modifier.weight(1f).height(96.dp),
            )
            ComposerPickTile(
                icon = Res.drawable.ic_camera_24,
                label = "動画を選ぶ",
                count = pickers.videoLabel,
                enabled = pickers.videoEnabled,
                onClick = onPickVideo,
                modifier = Modifier.weight(1f).height(96.dp),
            )
            Spacer(Modifier.weight(2f))
        }
    }
}

/** 升目 1 つ(bg_text_primary の黒い地・白いアイコン 24dp・11sp。押せないときは border の地に text_secondary)。 */
@Composable
private fun ComposerPickTile(
    icon: DrawableResource,
    label: String,
    count: String,
    enabled: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    corner: Dp = 0.dp,
    iconSize: Dp = 24.dp,
    showText: Boolean = true,
) {
    val fg = if (enabled) KamattaColors.White else KamattaColors.TextSecondary
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(corner))
            .background(if (enabled) KamattaColors.TextPrimary else KamattaColors.Border)
            .clickable(enabled = enabled, onClick = onClick)
            .semantics { contentDescription = "$label($count)" }
            .padding(horizontal = 6.dp, vertical = 1.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        KamattaIcon(icon, null, iconSize, fg)
        if (showText) {
            Text(label, fontSize = KamattaTextSize.T11, color = fg, modifier = Modifier.padding(top = 4.dp), maxLines = 1)
            Text(count, fontSize = KamattaTextSize.T11, color = fg, maxLines = 1)
        }
    }
}

/** 案E のキーボードの上の帯(bg_white_edge_t_2・内側 12/9/12/8・56dp 角丸 10 の升目)。 */
@Composable
private fun ComposerMediaStrip(pickers: ComposerMediaPickers, onPickPhotos: () -> Unit, onPickVideo: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(KamattaColors.White)
            .topBorder(KamattaColors.Border)
            .padding(start = 12.dp, top = 9.dp, end = 12.dp, bottom = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        ComposerPickTile(
            icon = Res.drawable.ic_shape_3557b,
            label = "写真を選ぶ",
            count = pickers.photoLabel,
            enabled = pickers.photoEnabled,
            onClick = onPickPhotos,
            modifier = Modifier.size(56.dp),
            corner = 10.dp,
            iconSize = 22.dp,
            showText = false,
        )
        ComposerPickTile(
            icon = Res.drawable.ic_camera,
            label = "動画を選ぶ",
            count = pickers.videoLabel,
            enabled = pickers.videoEnabled,
            onClick = onPickVideo,
            modifier = Modifier.size(56.dp),
            corner = 10.dp,
            iconSize = 22.dp,
            showText = false,
        )
        Text(
            text = "${pickers.photoLabel} ・ ${pickers.videoLabel}",
            fontSize = KamattaTextSize.T11,
            color = KamattaColors.TextSecondary,
            modifier = Modifier.padding(start = 4.dp),
        )
    }
}

/** 公開範囲・場所・アンケートのチップ(角丸 18・線 border・高さ 36・左にアイコン、12sp text_primary)。 */
@Composable
private fun ComposerOptionChip(
    icon: DrawableResource,
    label: String,
    background: Color,
    onClick: () -> Unit,
    iconSize: Dp = 14.dp,
    showChevron: Boolean = false,
) {
    val shape = RoundedCornerShape(18.dp)
    Row(
        modifier = Modifier
            .heightIn(min = 36.dp)
            .clip(shape)
            .background(background)
            .border(1.dp, KamattaColors.Border, shape)
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 1.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KamattaIcon(icon, null, iconSize, KamattaColors.TextPrimary)
        Text(
            text = label,
            fontSize = KamattaTextSize.T12,
            color = KamattaColors.TextPrimary,
            maxLines = 1,
            modifier = Modifier.padding(start = 4.dp),
        )
        if (showChevron) {
            Spacer(Modifier.width(4.dp))
            KamattaIcon(Res.drawable.ic_chevron_down, null, 12.dp, KamattaColors.TextPrimary)
        }
    }
}

/** 公開範囲シートのチェックの行。 */
@Composable
private fun ComposerCheckRow(
    label: String,
    checked: Boolean,
    bold: Boolean,
    onToggle: () -> Unit,
    startPadding: Dp = 0.dp,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onToggle)
            .padding(start = startPadding),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(
            checked = checked,
            onCheckedChange = { onToggle() },
            colors = CheckboxDefaults.colors(
                checkedColor = KamattaColors.Primary,
                checkmarkColor = KamattaColors.TextPrimary,
                uncheckedColor = KamattaColors.BorderStrong,
            ),
        )
        Text(
            text = label,
            fontSize = if (bold) KamattaTextSize.T14 else KamattaTextSize.T13,
            fontWeight = if (bold) FontWeight.Bold else FontWeight.Normal,
            color = KamattaColors.TextPrimary,
        )
    }
}
