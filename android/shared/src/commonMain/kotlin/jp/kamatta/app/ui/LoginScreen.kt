package jp.kamatta.app.ui

// sd01 ログイン画面 (参考レイアウト: docs/references/android-layout/.../activity_login.xml)
import androidx.compose.foundation.Image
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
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
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_shape_74203
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.painterResource

@Composable
fun LoginScreen(
    presenter: LoginPresenter,
    isDebug: Boolean,
    onLoginSuccess: () -> Unit,
    onNavigateToRegister: () -> Unit,
) {
    val state by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()
    var devSub by remember { mutableStateOf("u1") }
    var devEmail by remember { mutableStateOf("a024c0001@g.neec.ac.jp") }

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
            text = "学内SNS",
            fontSize = KamattaTextSize.T24,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
        )
        Text(
            text = "学校のGoogleアカウントでログイン",
            fontSize = KamattaTextSize.T12,
            color = KamattaColors.TextSecondary,
        )

        if (state.message != null) {
            ErrorBanner(message = state.message.orEmpty(), modifier = Modifier.padding(top = 16.dp))
        }

        Spacer(modifier = Modifier.height(20.dp))

        // sd01-18: Googleでログインボタンを押す()
        GoogleSignInButton(
            text = "Googleでログイン",
            isLoading = state.isLoading,
            onClick = {
                scope.launch {
                    if (presenter.onGoogleLoginClick()) onLoginSuccess()
                }
            },
        )

        Spacer(modifier = Modifier.height(20.dp))

        Text(
            text = "@g.neec.ac.jp のアカウントが使えます",
            fontSize = KamattaTextSize.T12,
            color = KamattaColors.TextSecondary,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )

        Spacer(modifier = Modifier.height(20.dp))

        // sd01-38〜39: アカウント新規登録を押す() → アカウント新規登録画面へ遷移
        KamattaButton(
            text = "アカウント新規登録",
            onClick = onNavigateToRegister,
            style = KamattaButtonStyle.Secondary,
            enabled = !state.isLoading,
            modifier = Modifier.fillMaxWidth(),
        )

        // ADR-0060: デバッグビルドのみ開発用ログインフォームを表示する(リリースビルドでは非表示)
        if (isDebug) {
            Spacer(modifier = Modifier.height(28.dp))
            HorizontalDivider(color = KamattaColors.Border)
            Spacer(modifier = Modifier.height(16.dp))
            KamattaCard(cornerRadius = 12.dp) {
                Column(modifier = Modifier.padding(14.dp)) {
                    SectionLabel("開発用ログイン (Debug)")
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
                        text = "開発用トークンでログイン",
                        onClick = {
                            scope.launch {
                                if (presenter.onDevLoginClick(devSub, devEmail)) onLoginSuccess()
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

/**
 * Google のボタン(activity_login.xml btn1・activity_register.xml btn1: 白・border_strong の線・角丸 12・高さ 52・G のロゴ 20dp)。
 * ロゴは色付きのまま描く(色を付け替えない)。sd01 ログイン・sd02 新規登録で使う。
 */
@Composable
internal fun GoogleSignInButton(text: String, isLoading: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(12.dp)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .clip(shape)
            .background(KamattaColors.White)
            .border(1.dp, KamattaColors.BorderStrong, shape)
            .clickable(enabled = !isLoading, onClick = onClick)
            .padding(horizontal = 17.dp, vertical = 1.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (isLoading) {
            CircularProgressIndicator(modifier = Modifier.size(20.dp), strokeWidth = 2.dp, color = KamattaColors.Primary)
        } else {
            Image(
                painter = painterResource(Res.drawable.ic_shape_74203),
                contentDescription = null,
                modifier = Modifier.size(20.dp),
            )
            Spacer(Modifier.width(10.dp))
            Text(text = text, fontSize = KamattaTextSize.T15, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
        }
    }
}
