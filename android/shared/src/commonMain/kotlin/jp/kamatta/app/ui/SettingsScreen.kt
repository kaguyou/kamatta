package jp.kamatta.app.ui

// sd23 設定画面 (参考レイアウト: fragment_settings.xml / fragment_settings_logout.xml / fragment_settings_delete.xml)
// product-specs/アカウントと設定.md: 「公開範囲」と「タイムラインの絞り込み」は置かない。
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.NotificationKind
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_bell_18
import jp.kamatta.app.generated.resources.ic_chevron_right_18
import jp.kamatta.app.generated.resources.ic_delete_18
import jp.kamatta.app.generated.resources.ic_delete_26
import jp.kamatta.app.generated.resources.ic_shape_b99ab
import jp.kamatta.app.generated.resources.ic_shape_b99ab_26
import jp.kamatta.app.generated.resources.ic_shape_dde89
import jp.kamatta.app.generated.resources.ic_shape_df5f5
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.DrawableResource

@Composable
fun SettingsScreen(
    presenter: SettingsPresenter,
    onBack: () -> Unit,
    onLoggedOutOrDeleted: () -> Unit,
    // fragment_settings.xml btn2: アカウント欄(右矢印)を押すとプロフィール編集(sd20)へ。null なら押せない
    onOpenProfileEdit: (() -> Unit)? = null,
) {
    val state by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()

    var showLogoutDialog by remember { mutableStateOf(false) }
    var showDeleteDialog by remember { mutableStateOf(false) }
    var deleteConfirmed by remember { mutableStateOf(false) }
    var infoDialogTitle by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(presenter) {
        presenter.load()
    }

    LaunchedEffect(state.sessionExpired) {
        if (state.sessionExpired) {
            onLoggedOutOrDeleted()
        }
    }

    // sd23-33〜34: お問い合わせ・利用規約
    if (infoDialogTitle != null) {
        KamattaDialog(
            title = infoDialogTitle.orEmpty(),
            message = "${infoDialogTitle.orEmpty()}ページは公開準備中です。",
            confirmText = "閉じる",
            confirmColor = KamattaColors.Primary,
            confirmTextColor = KamattaColors.TextPrimary,
            onConfirm = { infoDialogTitle = null },
            dismissText = "戻る",
            onDismiss = { infoDialogTitle = null },
        )
    }

    val settings = state.settings

    // sd23-35〜46: ログアウト確認シート(fragment_settings_logout.xml)
    if (showLogoutDialog) {
        KamattaConfirmSheet(
            title = "ログアウトしますか？",
            icon = Res.drawable.ic_shape_b99ab_26,
            confirmText = "ログアウトする",
            confirmEnabled = !state.isSubmitting,
            onConfirm = {
                scope.launch {
                    if (presenter.confirmLogout()) {
                        showLogoutDialog = false
                        onLoggedOutOrDeleted()
                    }
                }
            },
            onDismiss = { if (!state.isSubmitting) showLogoutDialog = false },
        ) {
            if (settings != null) {
                Spacer(Modifier.height(14.dp))
                SheetAccountRow(settings.displayName, settings.email)
            }
            Spacer(Modifier.height(14.dp))
            Text(
                text = "ログイン画面に戻ります。もう一度使うときは、\nGoogleアカウントでのログインが必要です。\n書きかけの投稿は下書きに残ります。",
                fontSize = KamattaTextSize.T13,
                lineHeight = 22.sp,
                color = KamattaColors.TextSecondary,
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }

    // sd23-47〜113: アカウント削除確認シート(fragment_settings_delete.xml)
    if (showDeleteDialog) {
        KamattaConfirmSheet(
            title = "アカウントを削除しますか？",
            icon = Res.drawable.ic_delete_26,
            confirmText = "アカウントを削除する",
            confirmEnabled = deleteConfirmed && !state.isSubmitting,
            onConfirm = {
                scope.launch {
                    if (presenter.confirmDeleteAccount()) {
                        showDeleteDialog = false
                        deleteConfirmed = false
                        onLoggedOutOrDeleted()
                    }
                }
            },
            onDismiss = {
                if (!state.isSubmitting) {
                    showDeleteDialog = false
                    deleteConfirmed = false
                }
            },
        ) {
            if (settings != null) {
                Spacer(Modifier.height(14.dp))
                SheetAccountRow(settings.displayName, settings.email)
            }
            Spacer(Modifier.height(14.dp))
            // 淡い赤の枠(bg_r14_c_fdf3f1_line_c_f6cfc9)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(KamattaColors.CFDF3F1)
                    .border1(KamattaColors.CF6CFC9, 14)
                    .padding(start = 33.dp, end = 15.dp, top = 13.dp, bottom = 13.dp),
            ) {
                listOf(
                    "・投稿・コメント・DM・イベント・予定がすべて削除されます",
                    "・フォロー・フォロワーの関係もなくなります",
                    "・30日以内にもう一度ログインすれば復元できます。30日を過ぎると、すべてのデータが完全に削除されます",
                ).forEach { line ->
                    Text(text = line, fontSize = KamattaTextSize.T13, lineHeight = 22.sp, color = KamattaColors.C7A1C12)
                }
            }
            Spacer(Modifier.height(14.dp))
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { deleteConfirmed = !deleteConfirmed },
            ) {
                Checkbox(
                    checked = deleteConfirmed,
                    onCheckedChange = { deleteConfirmed = it },
                    colors = CheckboxDefaults.colors(
                        checkedColor = KamattaColors.Primary,
                        checkmarkColor = KamattaColors.TextPrimary,
                        uncheckedColor = KamattaColors.BorderStrong,
                    ),
                )
                Text(
                    text = "内容を確認し、アカウントを削除します",
                    fontSize = KamattaTextSize.T14,
                    color = KamattaColors.TextPrimary,
                )
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(KamattaColors.Background),
    ) {
        // ヘッダー(fragment_settings.xml: 地なしの戻る + 「設定」)
        BackTopBar(title = "設定", onBack = onBack, backStyle = TopBarButtonStyle.Plain)

        if (state.isLoading) {
            LoadingBox()
            return
        }

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 16.dp),
        ) {
            if (state.errorMessage != null) {
                ErrorBanner(message = state.errorMessage.orEmpty())
                Spacer(modifier = Modifier.height(12.dp))
            }

            // プロフィール要約カード(fragment_settings.xml btn2)
            if (settings != null) {
                KamattaCard(onClick = onOpenProfileEdit) {
                    Row(
                        modifier = Modifier.padding(start = 15.dp, top = 13.dp, end = 11.dp, bottom = 13.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        UserAvatar(iconUrl = null, displayName = settings.displayName, size = 52.dp)
                        Spacer(modifier = Modifier.width(12.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = settings.displayName,
                                fontSize = KamattaTextSize.T16,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.TextPrimary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            state.affiliationLabel()?.let { label ->
                                Text(
                                    text = label,
                                    fontSize = KamattaTextSize.T12,
                                    color = KamattaColors.TextSecondary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Text(
                                text = settings.email,
                                fontSize = KamattaTextSize.T11,
                                color = KamattaColors.TextSecondary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        if (onOpenProfileEdit != null) {
                            Spacer(Modifier.width(12.dp))
                            KamattaIcon(Res.drawable.ic_chevron_right_18, "プロフィールを編集", 18.dp, KamattaColors.TextSecondary)
                        }
                    }
                }

                // 通知セクション(sd23-15〜32、product-specs/通知.md)
                SectionLabel("通知", Modifier.padding(start = 4.dp, top = 16.dp, end = 4.dp))
                Spacer(modifier = Modifier.height(6.dp))
                KamattaCard {
                    // 全体スイッチ(sd23-19〜24)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .bottomBorder(KamattaColors.Border)
                            .heightIn(min = 62.dp)
                            .padding(start = 12.dp, end = 10.dp, bottom = 1.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        SettingsIconSquare(Res.drawable.ic_bell_18, danger = false)
                        Column(modifier = Modifier.weight(1f).padding(start = 12.dp)) {
                            Text(
                                text = "アプリからの通知",
                                fontSize = KamattaTextSize.T14,
                                color = KamattaColors.TextPrimary,
                            )
                            Text(
                                text = "オフにすると、すべての通知が届かなくなります",
                                fontSize = KamattaTextSize.T11,
                                color = KamattaColors.TextSecondary,
                                modifier = Modifier.padding(top = 1.dp),
                            )
                        }
                        Spacer(Modifier.width(12.dp))
                        Switch(
                            checked = settings.notifyOn,
                            onCheckedChange = { checked ->
                                scope.launch { presenter.toggleGlobalNotifications(checked) }
                            },
                        )
                    }

                    // 9 種類のスイッチ(全体オフ時はグレーアウトし押せない: sd23-17、fragment_settings_off.xml)
                    Column(
                        modifier = Modifier.background(
                            if (settings.notifyOn) KamattaColors.White else KamattaColors.CFAFBFC,
                        ),
                    ) {
                        NotificationKind.entries.forEachIndexed { index, kind ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .then(if (index > 0) Modifier.topBorder(KamattaColors.Divider) else Modifier)
                                    .heightIn(min = 46.dp)
                                    .padding(start = 56.dp, end = 10.dp, top = if (index > 0) 1.dp else 0.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = kind.label,
                                    fontSize = KamattaTextSize.T14,
                                    color = if (settings.notifyOn) KamattaColors.TextPrimary else KamattaColors.TextHint,
                                    modifier = Modifier.weight(1f),
                                )
                                Spacer(Modifier.width(12.dp))
                                Switch(
                                    // 全体がオフの間はオフの見た目(fragment_settings_off.xml)。種類ごとの設定は残る
                                    checked = kindSwitchChecked(settings.notifyOn, state.isKindEnabled(kind)),
                                    enabled = settings.notifyOn,
                                    onCheckedChange = { checked ->
                                        scope.launch {
                                            presenter.toggleNotificationKind(kind, checked)
                                        }
                                    },
                                )
                            }
                        }
                    }
                }

                // sd23-16: 常に届く通知の注記
                Text(
                    text = "イベントの中止・日時や場所の変更・管理者による削除のお知らせは、設定にかかわらず必ず届きます",
                    fontSize = KamattaTextSize.T11,
                    lineHeight = 17.5.sp,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.padding(start = 6.dp, top = 8.dp, end = 6.dp),
                )
            }

            // その他セクション
            SectionLabel("その他", Modifier.padding(start = 4.dp, top = 16.dp, end = 4.dp))
            Spacer(modifier = Modifier.height(6.dp))
            KamattaCard {
                SettingsActionRow(
                    label = "お問い合わせ",
                    icon = Res.drawable.ic_shape_dde89,
                    danger = false,
                    showChevron = true,
                    showDivider = true,
                    onClick = { infoDialogTitle = "お問い合わせ" },
                )
                SettingsActionRow(
                    label = "利用規約",
                    icon = Res.drawable.ic_shape_df5f5,
                    danger = false,
                    showChevron = true,
                    showDivider = true,
                    onClick = { infoDialogTitle = "利用規約" },
                )
                SettingsActionRow(
                    label = "ログアウト",
                    icon = Res.drawable.ic_shape_b99ab,
                    danger = true,
                    showChevron = false,
                    showDivider = true,
                    onClick = { showLogoutDialog = true },
                )
                SettingsActionRow(
                    label = "アカウントを削除",
                    icon = Res.drawable.ic_delete_18,
                    danger = true,
                    showChevron = false,
                    showDivider = false,
                    onClick = {
                        deleteConfirmed = false
                        showDeleteDialog = true
                    },
                )
            }

            Text(
                text = "バージョン 1.0.0",
                fontSize = KamattaTextSize.T11,
                color = KamattaColors.TextSecondary,
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            )
        }
    }
}

/** 設定の行の頭の四角(32dp・角丸 10・primary_container か error_container に 18dp のアイコン)。 */
@Composable
private fun SettingsIconSquare(icon: DrawableResource, danger: Boolean) {
    Box(
        modifier = Modifier
            .size(32.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(if (danger) KamattaColors.ErrorContainer else KamattaColors.PrimaryContainer),
        contentAlignment = Alignment.Center,
    ) {
        KamattaIcon(
            icon,
            null,
            18.dp,
            if (danger) KamattaColors.ErrorDark else KamattaColors.OnPrimaryContainer,
        )
    }
}

/** 「その他」の 1 行(fragment_settings.xml btn3〜6: 高さ 50・アイコンの四角・14sp・右に › )。 */
@Composable
private fun SettingsActionRow(
    label: String,
    icon: DrawableResource,
    danger: Boolean,
    showChevron: Boolean,
    showDivider: Boolean,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .then(if (showDivider) Modifier.bottomBorder(KamattaColors.Divider) else Modifier)
            .heightIn(min = 50.dp)
            .padding(start = 12.dp, end = 10.dp, bottom = if (showDivider) 1.dp else 0.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SettingsIconSquare(icon, danger)
        Text(
            text = label,
            fontSize = KamattaTextSize.T14,
            fontWeight = if (danger) FontWeight.Bold else FontWeight.Normal,
            color = if (danger) KamattaColors.ErrorDark else KamattaColors.TextPrimary,
            modifier = Modifier.weight(1f).padding(start = 12.dp),
        )
        if (showChevron) {
            Spacer(Modifier.width(12.dp))
            KamattaIcon(Res.drawable.ic_chevron_right_18, null, 18.dp, KamattaColors.TextHint)
        }
    }
}

/** 確認シートの中のアカウント(bg_r14_background: アバター 40dp・名前 14sp 太字・メール 12sp)。 */
@Composable
private fun SheetAccountRow(displayName: String, email: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(KamattaColors.Background)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        UserAvatar(iconUrl = null, displayName = displayName, size = 40.dp)
        Column(modifier = Modifier.padding(start = 10.dp)) {
            Text(displayName, fontSize = KamattaTextSize.T14, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            Text(email, fontSize = KamattaTextSize.T12, color = KamattaColors.TextSecondary)
        }
    }
}

/** 1dp の線を角丸 [radius] で引く。 */
private fun Modifier.border1(color: Color, radius: Int): Modifier =
    this.then(Modifier.border(1.dp, color, RoundedCornerShape(radius.dp)))

/** 種類ごとのスイッチの見た目。全体(アプリからの通知)がオフの間は、保存している設定によらずオフに見せる(fragment_settings_off.xml)。 */
internal fun kindSwitchChecked(notifyOn: Boolean, kindEnabled: Boolean): Boolean = notifyOn && kindEnabled
