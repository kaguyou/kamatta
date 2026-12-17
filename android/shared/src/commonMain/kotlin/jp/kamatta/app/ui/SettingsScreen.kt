package jp.kamatta.app.ui

// sd23 設定画面 (参考レイアウト: fragment_settings.xml / fragment_settings_logout.xml / fragment_settings_delete.xml)
// product-specs/アカウントと設定.md: 「公開範囲」と「タイムラインの絞り込み」は置かない。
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
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.NotificationKind
import kotlinx.coroutines.launch

@Composable
fun SettingsScreen(
    presenter: SettingsPresenter,
    onBack: () -> Unit,
    onLoggedOutOrDeleted: () -> Unit,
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
        AlertDialog(
            onDismissRequest = { infoDialogTitle = null },
            title = { Text(infoDialogTitle.orEmpty(), fontWeight = FontWeight.Bold) },
            text = { Text("${infoDialogTitle.orEmpty()}ページは公開準備中です。") },
            confirmButton = {
                TextButton(onClick = { infoDialogTitle = null }) { Text("閉じる") }
            },
        )
    }

    // sd23-35〜46: ログアウト確認ダイアログ(fragment_settings_logout.xml)
    if (showLogoutDialog) {
        AlertDialog(
            onDismissRequest = { if (!state.isSubmitting) showLogoutDialog = false },
            title = { Text("ログアウトしますか？", fontWeight = FontWeight.Bold) },
            text = {
                Text(
                    "ログイン画面に戻ります。もう一度使うときは、Googleアカウントでのログインが必要です。書きかけの投稿は下書きに残ります。"
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        scope.launch {
                            if (presenter.confirmLogout()) {
                                showLogoutDialog = false
                                onLoggedOutOrDeleted()
                            }
                        }
                    },
                    enabled = !state.isSubmitting,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = KamattaColors.Error,
                        contentColor = Color.White,
                    ),
                ) {
                    Text("ログアウトする")
                }
            },
            dismissButton = {
                TextButton(
                    onClick = { showLogoutDialog = false },
                    enabled = !state.isSubmitting,
                ) {
                    Text("キャンセル")
                }
            },
        )
    }

    // sd23-47〜113: アカウント削除確認ダイアログ(fragment_settings_delete.xml)
    if (showDeleteDialog) {
        AlertDialog(
            onDismissRequest = {
                if (!state.isSubmitting) {
                    showDeleteDialog = false
                    deleteConfirmed = false
                }
            },
            title = { Text("アカウントを削除しますか？", fontWeight = FontWeight.Bold) },
            text = {
                Column {
                    Card(
                        colors = CardDefaults.cardColors(containerColor = KamattaColors.ErrorSurface),
                        shape = RoundedCornerShape(12.dp),
                    ) {
                        Column(modifier = Modifier.padding(12.dp)) {
                            Text(
                                text = "・投稿・コメント・DM・イベント・予定がすべて削除されます",
                                fontSize = 12.sp,
                                color = KamattaColors.ErrorTextDark,
                            )
                            Spacer(modifier = Modifier.height(4.dp))
                            Text(
                                text = "・フォロー・フォロワーの関係もなくなります",
                                fontSize = 12.sp,
                                color = KamattaColors.ErrorTextDark,
                            )
                            Spacer(modifier = Modifier.height(4.dp))
                            Text(
                                text = "・30日以内にもう一度ログインすれば復元できます。30日を過ぎると、すべてのデータが完全に削除されます",
                                fontSize = 12.sp,
                                color = KamattaColors.ErrorTextDark,
                            )
                        }
                    }
                    Spacer(modifier = Modifier.height(12.dp))
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { deleteConfirmed = !deleteConfirmed },
                    ) {
                        Checkbox(
                            checked = deleteConfirmed,
                            onCheckedChange = { deleteConfirmed = it },
                        )
                        Text(
                            text = "内容を確認し、アカウントを削除します",
                            fontSize = 13.sp,
                            color = KamattaColors.TextPrimary,
                        )
                    }
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        scope.launch {
                            if (presenter.confirmDeleteAccount()) {
                                showDeleteDialog = false
                                deleteConfirmed = false
                                onLoggedOutOrDeleted()
                            }
                        }
                    },
                    enabled = deleteConfirmed && !state.isSubmitting,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = KamattaColors.Error,
                        contentColor = Color.White,
                    ),
                ) {
                    Text("アカウントを削除する")
                }
            },
            dismissButton = {
                OutlinedButton(
                    onClick = {
                        showDeleteDialog = false
                        deleteConfirmed = false
                    },
                    enabled = !state.isSubmitting,
                ) {
                    Text("キャンセル")
                }
            },
        )
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(KamattaColors.Background),
    ) {
        // ヘッダー
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(KamattaColors.Surface)
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TextButton(onClick = onBack) {
                Text("← 戻る", color = KamattaColors.TextPrimary, fontSize = 14.sp)
            }
            Spacer(modifier = Modifier.width(8.dp))
            Text(
                text = "設定",
                fontSize = 18.sp,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
            )
        }
        HorizontalDivider(color = KamattaColors.Border)

        if (state.isLoading) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
            return
        }

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 12.dp),
        ) {
            if (state.errorMessage != null) {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(12.dp),
                    colors = CardDefaults.cardColors(containerColor = KamattaColors.ErrorContainer),
                ) {
                    Text(
                        text = state.errorMessage.orEmpty(),
                        color = KamattaColors.ErrorDark,
                        fontSize = 13.sp,
                        modifier = Modifier.padding(12.dp),
                    )
                }
                Spacer(modifier = Modifier.height(12.dp))
            }

            // プロフィール要約カード
            val settings = state.settings
            if (settings != null) {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(16.dp),
                    colors = CardDefaults.cardColors(containerColor = KamattaColors.Surface),
                    border = BorderStroke(1.dp, KamattaColors.Border),
                ) {
                    Row(
                        modifier = Modifier.padding(14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(52.dp)
                                .clip(CircleShape)
                                .background(KamattaColors.Avatar),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = settings.displayName.take(1).ifEmpty { "U" },
                                fontSize = 20.sp,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.OnPrimaryContainer,
                            )
                        }
                        Spacer(modifier = Modifier.width(12.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = settings.displayName,
                                fontSize = 16.sp,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.TextPrimary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            state.affiliationLabel()?.let { label ->
                                Text(
                                    text = label,
                                    fontSize = 12.sp,
                                    color = KamattaColors.TextSecondary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Text(
                                text = settings.email,
                                fontSize = 11.sp,
                                color = KamattaColors.TextSecondary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }

                // 通知セクション(sd23-15〜32、product-specs/通知.md)
                Spacer(modifier = Modifier.height(16.dp))
                Text(
                    text = "通知",
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.padding(horizontal = 4.dp),
                )
                Spacer(modifier = Modifier.height(8.dp))
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(16.dp),
                    colors = CardDefaults.cardColors(containerColor = KamattaColors.Surface),
                    border = BorderStroke(1.dp, KamattaColors.Border),
                ) {
                    Column {
                        // 全体スイッチ(sd23-19〜24)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 14.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = "アプリからの通知",
                                    fontSize = 14.sp,
                                    fontWeight = FontWeight.Medium,
                                    color = KamattaColors.TextPrimary,
                                )
                                Text(
                                    text = "オフにすると、すべての通知が届かなくなります",
                                    fontSize = 11.sp,
                                    color = KamattaColors.TextSecondary,
                                )
                            }
                            Switch(
                                checked = settings.notifyOn,
                                onCheckedChange = { checked ->
                                    scope.launch { presenter.toggleGlobalNotifications(checked) }
                                },
                            )
                        }

                        // 9 種類のスイッチ(全体オフ時はグレーアウトし押せない: sd23-17)
                        NotificationKind.entries.forEach { kind ->
                            HorizontalDivider(color = KamattaColors.Divider)
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .alpha(if (settings.notifyOn) 1f else 0.45f)
                                    .padding(start = 24.dp, end = 14.dp, top = 6.dp, bottom = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = kind.label,
                                    fontSize = 14.sp,
                                    color = KamattaColors.TextPrimary,
                                    modifier = Modifier.weight(1f),
                                )
                                Switch(
                                    checked = state.isKindEnabled(kind),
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
                Spacer(modifier = Modifier.height(8.dp))
                Text(
                    text = "イベントの中止・日時や場所の変更・管理者による削除のお知らせは、設定にかかわらず必ず届きます",
                    fontSize = 11.sp,
                    lineHeight = 17.sp,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.padding(horizontal = 6.dp),
                )
            }

            // その他セクション
            Spacer(modifier = Modifier.height(16.dp))
            Text(
                text = "その他",
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextSecondary,
                modifier = Modifier.padding(horizontal = 4.dp),
            )
            Spacer(modifier = Modifier.height(8.dp))
            Card(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(16.dp),
                colors = CardDefaults.cardColors(containerColor = KamattaColors.Surface),
                border = BorderStroke(1.dp, KamattaColors.Border),
            ) {
                Column {
                    SettingsActionRow(
                        label = "お問い合わせ",
                        color = KamattaColors.TextPrimary,
                        bold = false,
                        onClick = { infoDialogTitle = "お問い合わせ" },
                    )
                    HorizontalDivider(color = KamattaColors.Divider)
                    SettingsActionRow(
                        label = "利用規約",
                        color = KamattaColors.TextPrimary,
                        bold = false,
                        onClick = { infoDialogTitle = "利用規約" },
                    )
                    HorizontalDivider(color = KamattaColors.Divider)
                    SettingsActionRow(
                        label = "ログアウト",
                        color = KamattaColors.ErrorDark,
                        bold = true,
                        onClick = { showLogoutDialog = true },
                    )
                    HorizontalDivider(color = KamattaColors.Divider)
                    SettingsActionRow(
                        label = "アカウントを削除",
                        color = KamattaColors.ErrorDark,
                        bold = true,
                        onClick = {
                            deleteConfirmed = false
                            showDeleteDialog = true
                        },
                    )
                }
            }

            Spacer(modifier = Modifier.height(12.dp))
            Text(
                text = "バージョン 1.0.0",
                fontSize = 11.sp,
                color = KamattaColors.TextSecondary,
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(modifier = Modifier.height(16.dp))
        }
    }
}

@Composable
private fun SettingsActionRow(
    label: String,
    color: Color,
    bold: Boolean,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            text = label,
            fontSize = 14.sp,
            fontWeight = if (bold) FontWeight.Bold else FontWeight.Normal,
            color = color,
        )
    }
}
