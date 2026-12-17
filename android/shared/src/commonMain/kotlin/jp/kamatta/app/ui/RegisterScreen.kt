package jp.kamatta.app.ui

// sd02 アカウント新規登録画面 (参考レイアウト: docs/references/android-layout/.../activity_register.xml)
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
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
    val pending = state.pendingRestoreChoice
    if (pending != null) {
        AlertDialog(
            onDismissRequest = { if (!state.isLoading) presenter.dismissRestoreChoice() },
            title = { Text("削除済みのアカウントが見つかりました", fontWeight = FontWeight.Bold) },
            text = {
                Text(
                    "このアカウントは削除から30日以内です。以前の投稿やフォローを復活するか、新しいアカウントとして登録するか選んでください。"
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        scope.launch {
                            if (presenter.onChooseRestoreOrNew(restore = true)) onRegisterSuccess()
                        }
                    },
                    enabled = !state.isLoading,
                ) {
                    Text("アカウントを復活する")
                }
            },
            dismissButton = {
                Column {
                    OutlinedButton(
                        onClick = {
                            scope.launch {
                                if (presenter.onChooseRestoreOrNew(restore = false)) onRegisterSuccess()
                            }
                        },
                        enabled = !state.isLoading,
                    ) {
                        Text("新しく登録する")
                    }
                    TextButton(
                        onClick = { presenter.dismissRestoreChoice() },
                        enabled = !state.isLoading,
                    ) {
                        Text("キャンセル")
                    }
                }
            },
        )
    }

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
            text = "アカウント新規登録",
            fontSize = 24.sp,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
        )
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = "学校のGoogleアカウントで登録",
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

        // sd02-3: Googleで登録ボタンを押す()
        OutlinedButton(
            onClick = {
                scope.launch {
                    if (presenter.onGoogleRegisterClick()) onRegisterSuccess()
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
                    text = "Googleで登録",
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
        }

        Spacer(modifier = Modifier.height(20.dp))

        Text(
            text = "@g.neec.ac.jp のアカウントが使えます\nプロフィールは自動で作成され、あとから編集できます",
            fontSize = 12.sp,
            lineHeight = 19.sp,
            color = KamattaColors.TextSecondary,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )

        Spacer(modifier = Modifier.height(20.dp))

        // sd02-98〜99: ログイン画面に戻るを押す()
        Button(
            onClick = onBackToLogin,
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
                text = "ログイン画面に戻る",
                fontSize = 15.sp,
                fontWeight = FontWeight.Bold,
            )
        }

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
                        text = "開発用ログイン/登録 (Debug)",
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
                                if (presenter.onDevRegisterClick(devSub, devEmail)) onRegisterSuccess()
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
                        Text("開発用トークンで登録")
                    }
                }
            }
        }
    }
}
