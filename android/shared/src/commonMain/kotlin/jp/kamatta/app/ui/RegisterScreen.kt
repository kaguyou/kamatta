package jp.kamatta.app.ui

// sd02 アカウント新規登録画面 (参考レイアウト: docs/references/android-layout/.../activity_register.xml)
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_shape_03761
import kotlinx.coroutines.launch

@Composable
fun RegisterScreen(
    presenter: RegisterPresenter,
    isDebug: Boolean,
    onRegisterSuccess: () -> Unit,
    onBackToLogin: () -> Unit,
) {
    val state by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()
    var devSub by remember { mutableStateOf("u1") }
    var devEmail by remember { mutableStateOf("a024c0001@g.neec.ac.jp") }

    // sd02-31〜33: 削除後 30 日以内の場合、復活するか新しく登録するかの選択を表示する
    // (デザインは全画面の activity_restore.xml。phase 1 は共通のダイアログの形で出す)
    val pending = state.pendingRestoreChoice
    if (pending != null) {
        KamattaDialog(
            title = "以前のアカウントが見つかりました",
            message = "このアカウントは削除から30日以内です。以前の投稿やフォローを復活するか、新しいアカウントとして登録するか選んでください。",
            icon = Res.drawable.ic_shape_03761,
            iconBackground = KamattaColors.Primary,
            iconTint = KamattaColors.TextPrimary,
            confirmText = "アカウントを復活する",
            confirmColor = KamattaColors.Primary,
            confirmTextColor = KamattaColors.TextPrimary,
            confirmEnabled = !state.isLoading,
            onConfirm = {
                scope.launch {
                    if (presenter.onChooseRestoreOrNew(restore = true)) onRegisterSuccess()
                }
            },
            dismissText = "キャンセル",
            onDismiss = { if (!state.isLoading) presenter.dismissRestoreChoice() },
        ) {
            KamattaButton(
                text = "新しく登録する",
                onClick = {
                    scope.launch {
                        if (presenter.onChooseRestoreOrNew(restore = false)) onRegisterSuccess()
                    }
                },
                style = KamattaButtonStyle.Outlined,
                enabled = !state.isLoading,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(KamattaColors.Background)
            .verticalScroll(rememberScrollState())
            .padding(32.dp),
        verticalArrangement = Arrangement.Center,
    ) {
        // ロゴの四角(bg_r20_primary 72dp)
        Box(
            modifier = Modifier
                .size(72.dp)
                .clip(RoundedCornerShape(20.dp))
                .background(KamattaColors.Primary),
        )

        Spacer(modifier = Modifier.height(20.dp))

        Text(
            text = "アカウント新規登録",
            fontSize = KamattaTextSize.T24,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
        )
        Text(
            text = "学校のGoogleアカウントで登録",
            fontSize = KamattaTextSize.T12,
            color = KamattaColors.TextSecondary,
        )

        if (state.message != null) {
            ErrorBanner(message = state.message.orEmpty(), modifier = Modifier.padding(top = 16.dp))
        }

        Spacer(modifier = Modifier.height(20.dp))

        // sd02-3: Googleで登録ボタンを押す()
        GoogleSignInButton(
            text = "Googleで登録",
            isLoading = state.isLoading,
            onClick = {
                scope.launch {
                    if (presenter.onGoogleRegisterClick()) onRegisterSuccess()
                }
            },
        )

        Spacer(modifier = Modifier.height(20.dp))

        Text(
            text = "@g.neec.ac.jp のアカウントが使えます\nプロフィールは自動で作成され、あとから編集できます",
            fontSize = KamattaTextSize.T12,
            lineHeight = 19.sp,
            color = KamattaColors.TextSecondary,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )

        Spacer(modifier = Modifier.height(20.dp))

        // sd02-98〜99: ログイン画面に戻るを押す()
        KamattaButton(
            text = "ログイン画面に戻る",
            onClick = onBackToLogin,
            style = KamattaButtonStyle.Secondary,
            enabled = !state.isLoading,
            modifier = Modifier.fillMaxWidth(),
        )

        if (isDebug) {
            Spacer(modifier = Modifier.height(28.dp))
            HorizontalDivider(color = KamattaColors.Border)
            Spacer(modifier = Modifier.height(16.dp))
            KamattaCard(cornerRadius = 12.dp) {
                Column(modifier = Modifier.padding(14.dp)) {
                    SectionLabel("開発用ログイン/登録 (Debug)")
                    Spacer(modifier = Modifier.height(8.dp))
                    FieldLabel("sub")
                    KamattaTextField(
                        value = devSub,
                        onValueChange = { devSub = it },
                        placeholder = "sub",
                        contentDescription = "sub",
                        modifier = Modifier.padding(top = 6.dp),
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    FieldLabel("メールアドレス")
                    KamattaTextField(
                        value = devEmail,
                        onValueChange = { devEmail = it },
                        placeholder = "メールアドレス",
                        contentDescription = "メールアドレス",
                        modifier = Modifier.padding(top = 6.dp),
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    KamattaButton(
                        text = "開発用トークンで登録",
                        onClick = {
                            scope.launch {
                                if (presenter.onDevRegisterClick(devSub, devEmail)) onRegisterSuccess()
                            }
                        },
                        style = KamattaButtonStyle.Outlined,
                        enabled = !state.isLoading,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }
    }
}
