package jp.kamatta.app.ui

// sd01 ログイン画面 (参考レイアウト: docs/references/android-layout/.../activity_login.xml)
import androidx.compose.foundation.BorderStroke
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
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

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
        Box(
            modifier = Modifier
                .size(72.dp)
                .clip(RoundedCornerShape(20.dp))
                .background(KamattaColors.Primary),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = "K",
                fontSize = 32.sp,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
            )
        }

        Spacer(modifier = Modifier.height(20.dp))

        Text(
            text = "学内SNS",
            fontSize = 24.sp,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
        )
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = "学校のGoogleアカウントでログイン",
            fontSize = 12.sp,
            color = KamattaColors.TextSecondary,
        )

        if (state.message != null) {
            Spacer(modifier = Modifier.height(16.dp))
            Card(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(12.dp),
                colors = CardDefaults.cardColors(containerColor = KamattaColors.ErrorContainer),
            ) {
                Text(
                    text = state.message.orEmpty(),
                    color = KamattaColors.ErrorDark,
                    fontSize = 13.sp,
                    modifier = Modifier.padding(12.dp),
                )
            }
        }

        Spacer(modifier = Modifier.height(20.dp))

        // sd01-18: Googleでログインボタンを押す()
        OutlinedButton(
            onClick = {
                scope.launch {
                    if (presenter.onGoogleLoginClick()) onLoginSuccess()
                }
            },
            enabled = !state.isLoading,
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp),
            shape = RoundedCornerShape(12.dp),
            border = BorderStroke(1.dp, KamattaColors.BorderStrong),
            colors = ButtonDefaults.outlinedButtonColors(
                containerColor = KamattaColors.Surface,
                contentColor = KamattaColors.TextPrimary,
            ),
        ) {
            if (state.isLoading) {
                CircularProgressIndicator(modifier = Modifier.size(20.dp), strokeWidth = 2.dp)
            } else {
                Text(
                    text = "Googleでログイン",
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
        }

        Spacer(modifier = Modifier.height(20.dp))

        Text(
            text = "@g.neec.ac.jp のアカウントが使えます",
            fontSize = 12.sp,
            color = KamattaColors.TextSecondary,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )

        Spacer(modifier = Modifier.height(20.dp))

        // sd01-38〜39: アカウント新規登録を押す() → アカウント新規登録画面へ遷移
        Button(
            onClick = onNavigateToRegister,
            enabled = !state.isLoading,
            modifier = Modifier
                .fillMaxWidth()
                .height(48.dp),
            shape = RoundedCornerShape(12.dp),
            colors = ButtonDefaults.buttonColors(
                containerColor = KamattaColors.PrimaryContainer,
                contentColor = KamattaColors.OnPrimaryContainer,
            ),
        ) {
            Text(
                text = "アカウント新規登録",
                fontSize = 15.sp,
                fontWeight = FontWeight.Bold,
            )
        }

        // ADR-0060: デバッグビルドのみ開発用ログインフォームを表示する(リリースビルドでは非表示)
        if (isDebug) {
            Spacer(modifier = Modifier.height(28.dp))
            HorizontalDivider(color = KamattaColors.Border)
            Spacer(modifier = Modifier.height(16.dp))
            Card(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(12.dp),
                colors = CardDefaults.cardColors(containerColor = KamattaColors.Surface),
                border = BorderStroke(1.dp, KamattaColors.Border),
            ) {
                Column(modifier = Modifier.padding(14.dp)) {
                    Text(
                        text = "開発用ログイン (Debug)",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextSecondary,
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    OutlinedTextField(
                        value = devSub,
                        onValueChange = { devSub = it },
                        label = { Text("sub") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    OutlinedTextField(
                        value = devEmail,
                        onValueChange = { devEmail = it },
                        label = { Text("メールアドレス") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    Button(
                        onClick = {
                            scope.launch {
                                if (presenter.onDevLoginClick(devSub, devEmail)) onLoginSuccess()
                            }
                        },
                        enabled = !state.isLoading,
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(10.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = KamattaColors.TextPrimary,
                            contentColor = Color.White,
                        ),
                    ) {
                        Text("開発用トークンでログイン")
                    }
                }
            }
        }
    }
}
