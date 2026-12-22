package jp.kamatta.app.ui

// sd06 通報画面(通報する対象・理由 7 択・詳細・通報する。受け付けたら元の画面へ戻りトーストを出す)。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.ReportReasonOption
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_shape_4bc41
import jp.kamatta.app.generated.resources.ic_shape_a94ce
import jp.kamatta.app.util.codePointLength
import jp.kamatta.app.util.formatRelativeTime
import kotlinx.coroutines.launch

@Composable
fun ReportScreen(
    presenter: ReportPresenter,
    onClose: () -> Unit,
    onSubmitted: () -> Unit,
    onSessionExpired: () -> Unit,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()

    LaunchedEffect(presenter) {
        presenter.load()
    }
    LaunchedEffect(ui.sessionExpired) {
        if (ui.sessionExpired) onSessionExpired()
    }
    LaunchedEffect(ui.submitted) {
        // sd06-27〜28: 元の画面へ戻り、受け付けたことをトーストで出す(トーストは App が出す)
        if (ui.submitted) onSubmitted()
    }

    Scaffold(
        containerColor = KamattaColors.Background,
        topBar = {
            // fragment_report_form.xml: primary_container の四角に ✕(ic_shape_4bc41)+「通報」、ベルなし
            KamattaTopBarContainer {
                TopBarIconButton(
                    icon = Res.drawable.ic_shape_4bc41,
                    contentDescription = "閉じる",
                    onClick = onClose,
                    tint = KamattaColors.OnPrimaryContainer,
                )
                Text(
                    text = "通報",
                    fontSize = KamattaTextSize.T18,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                    modifier = Modifier.padding(start = 12.dp),
                )
            }
        },
        bottomBar = {
            if (ui.preview != null) {
                // 下の固定欄(bg_white_edge_t_2: 盾のアイコン+注記+「通報する」)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(KamattaColors.White)
                        .topBorder(KamattaColors.Border)
                        .padding(start = 16.dp, top = 13.dp, end = 16.dp, bottom = 28.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        KamattaIcon(Res.drawable.ic_shape_a94ce, null, 14.dp, KamattaColors.TextSecondary)
                        Text(
                            text = "通報したことは相手に通知されません",
                            fontSize = KamattaTextSize.T12,
                            color = KamattaColors.TextSecondary,
                            modifier = Modifier.padding(start = 6.dp),
                        )
                    }
                    KamattaButton(
                        text = "通報する",
                        onClick = { scope.launch { presenter.submit() } },
                        style = KamattaButtonStyle.Danger,
                        enabled = ui.canSubmit,
                        modifier = Modifier.fillMaxWidth().padding(top = 10.dp),
                    )
                }
            }
        },
    ) { innerPadding ->
        val preview = ui.preview
        when {
            ui.isLoading && preview == null -> {
                LoadingBox(Modifier.padding(innerPadding))
            }
            preview == null -> {
                Box(modifier = Modifier.fillMaxSize().padding(innerPadding).padding(16.dp)) {
                    ErrorBanner(
                        message = if (ui.notFound) {
                            "通報する対象が見つかりません"
                        } else {
                            ui.errorMessage ?: "読み込めませんでした"
                        },
                    )
                }
            }
            else -> {
                LazyColumn(
                    modifier = Modifier.fillMaxSize().padding(innerPadding),
                    // fragment_report_form.xml: 欄の間は 16、見出しと中身の間は 6、理由のカードの間は 8
                    contentPadding = PaddingValues(16.dp),
                ) {
                    // sd06-15: 通報する対象
                    item {
                        ReportSectionTitle(ui.targetKind.headingLabel)
                    }
                    item {
                        val shape = RoundedCornerShape(12.dp)
                        Row(
                            modifier = Modifier
                                .padding(top = 6.dp)
                                .fillMaxWidth()
                                .clip(shape)
                                .background(KamattaColors.White)
                                .border(1.dp, KamattaColors.Border, shape)
                                .padding(13.dp),
                        ) {
                            UserAvatar(iconUrl = null, displayName = preview.displayName, size = 40.dp)
                            Column(modifier = Modifier.weight(1f).padding(start = 10.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(
                                        text = preview.displayName,
                                        fontSize = KamattaTextSize.T14,
                                        fontWeight = FontWeight.Bold,
                                        color = KamattaColors.TextPrimary,
                                    )
                                    Spacer(modifier = Modifier.weight(1f))
                                    preview.occurredAt?.let {
                                        Text(
                                            text = formatRelativeTime(it),
                                            fontSize = KamattaTextSize.T12,
                                            color = KamattaColors.TextSecondary,
                                        )
                                    }
                                }
                                if (preview.summary.isNotBlank()) {
                                    Text(
                                        text = preview.summary,
                                        fontSize = KamattaTextSize.T14,
                                        color = KamattaColors.TextPrimary,
                                        maxLines = 2,
                                        modifier = Modifier.padding(top = 2.dp),
                                    )
                                }
                            }
                        }
                    }
                    ui.errorMessage?.let { msg -> item { Box(Modifier.padding(top = 16.dp)) { MessageBanner(msg, isError = true) } } }

                    // sd06-16〜17: 通報する理由
                    item {
                        ReportSectionTitle("通報する理由", Modifier.padding(top = 16.dp))
                    }
                    itemsIndexed(ReportReasonOption.entries.toList(), key = { _, r -> r.code }) { index, reason ->
                        ReportReasonRow(
                            modifier = Modifier.padding(top = if (index == 0) 6.dp else 8.dp),
                            title = reason.title,
                            description = reason.description,
                            selected = ui.selectedReason == reason,
                            onClick = { presenter.selectReason(reason) },
                        )
                    }

                    item {
                        val detailRequired = ui.selectedReason?.requiresDetail == true
                        Column(modifier = Modifier.padding(top = 16.dp)) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                // sd06-17: その他なら詳細を必須にする
                                ReportSectionTitle(if (detailRequired) "詳細（必須）" else "詳細（任意）")
                                Spacer(Modifier.weight(1f))
                                Text(
                                    text = "${ui.detail.codePointLength()}/500",
                                    fontSize = KamattaTextSize.T12,
                                    color = KamattaColors.TextSecondary,
                                )
                            }
                            KamattaTextField(
                                value = ui.detail,
                                onValueChange = { presenter.updateDetail(it) },
                                placeholder = "状況を具体的に書いてください",
                                isError = ui.validationError != null,
                                singleLine = false,
                                minHeight = 122.dp,
                                contentDescription = "詳細",
                                modifier = Modifier.padding(top = 6.dp),
                            )
                            ui.validationError?.let {
                                FieldError(it, Modifier.padding(top = 6.dp))
                            }
                        }
                    }
                }
            }
        }
    }
}

/** 区切りの見出し(13sp 太字 text_primary)。 */
@Composable
private fun ReportSectionTitle(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text,
        fontSize = KamattaTextSize.T13,
        fontWeight = FontWeight.Bold,
        color = KamattaColors.TextPrimary,
        modifier = modifier,
    )
}

/**
 * 理由の 1 行(fragment_report_form.xml btn2〜8: 白・border_strong・角丸 12・高さ 56 以上・左に 18dp の丸)。
 * 選んだ行は primary_container の地と primary の線、丸の中に primary の点(activity_restore.xml の選択中と同じ形)。
 */
@Composable
private fun ReportReasonRow(
    title: String,
    description: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(12.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp)
            .clip(shape)
            .background(if (selected) KamattaColors.PrimaryContainer else KamattaColors.White)
            .border(1.dp, if (selected) KamattaColors.Primary else KamattaColors.BorderStrong, shape)
            .selectable(selected = selected, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 15.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(18.dp)
                .border(
                    if (selected) 2.dp else 1.5.dp,
                    if (selected) KamattaColors.Primary else KamattaColors.TextSecondary,
                    CircleShape,
                ),
            contentAlignment = Alignment.Center,
        ) {
            if (selected) {
                Box(Modifier.size(8.dp).clip(CircleShape).background(KamattaColors.Primary))
            }
        }
        Spacer(Modifier.width(12.dp))
        Column {
            Text(
                text = title,
                fontSize = KamattaTextSize.T15,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
            )
            Text(
                text = description,
                fontSize = KamattaTextSize.T12,
                lineHeight = 18.sp,
                color = KamattaColors.TextSecondary,
                modifier = Modifier.padding(top = 2.dp),
            )
        }
    }
}
