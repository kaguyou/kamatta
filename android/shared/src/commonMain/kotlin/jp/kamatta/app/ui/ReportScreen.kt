package jp.kamatta.app.ui

// sd06 通報画面(通報する対象・理由 7 択・詳細・通報する。受け付けたら元の画面へ戻りトーストを出す)。
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.ReportReasonOption
import jp.kamatta.app.util.codePointLength
import jp.kamatta.app.util.formatJstMonthDayTime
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
            Column(modifier = Modifier.background(KamattaColors.Surface)) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(onClick = onClose) {
                        Text("閉じる", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                    }
                    Text(
                        text = "通報",
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        },
    ) { innerPadding ->
        val preview = ui.preview
        when {
            ui.isLoading && preview == null -> {
                Box(
                    modifier = Modifier.fillMaxSize().padding(innerPadding),
                    contentAlignment = Alignment.Center,
                ) {
                    CircularProgressIndicator()
                }
            }
            preview == null -> {
                Box(
                    modifier = Modifier.fillMaxSize().padding(innerPadding).padding(24.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = if (ui.notFound) {
                            "通報する対象が見つかりません"
                        } else {
                            ui.errorMessage ?: "読み込めませんでした"
                        },
                        color = KamattaColors.ErrorDark,
                    )
                }
            }
            else -> {
                LazyColumn(
                    modifier = Modifier.fillMaxSize().padding(innerPadding),
                    contentPadding = PaddingValues(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    // sd06-15: 通報する対象
                    item {
                        Text(
                            text = ui.targetKind.headingLabel,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                    item {
                        Surface(
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(14.dp),
                            color = KamattaColors.Surface,
                            border = BorderStroke(1.dp, KamattaColors.Border),
                        ) {
                            Column(modifier = Modifier.padding(12.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(
                                        text = preview.displayName,
                                        fontSize = 14.sp,
                                        fontWeight = FontWeight.Bold,
                                        color = KamattaColors.TextPrimary,
                                    )
                                    Spacer(modifier = Modifier.weight(1f))
                                    preview.occurredAt?.let {
                                        Text(
                                            text = formatJstMonthDayTime(it),
                                            fontSize = 11.sp,
                                            color = KamattaColors.TextSecondary,
                                        )
                                    }
                                }
                                if (preview.summary.isNotBlank()) {
                                    Spacer(modifier = Modifier.height(4.dp))
                                    Text(text = preview.summary, fontSize = 13.sp, color = KamattaColors.TextPrimary)
                                }
                            }
                        }
                    }
                    ui.errorMessage?.let { msg -> item { MessageBanner(msg, isError = true) } }

                    // sd06-16〜17: 通報する理由
                    item {
                        Text(
                            text = "通報する理由",
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                    items(ReportReasonOption.entries.toList(), key = { it.code }) { reason ->
                        val selected = ui.selectedReason == reason
                        Surface(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { presenter.selectReason(reason) },
                            shape = RoundedCornerShape(12.dp),
                            color = if (selected) KamattaColors.PrimaryContainer else KamattaColors.Surface,
                            border = BorderStroke(1.dp, if (selected) KamattaColors.Primary else KamattaColors.Border),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                RadioButton(selected = selected, onClick = { presenter.selectReason(reason) })
                                Column {
                                    Text(
                                        text = reason.title,
                                        fontSize = 14.sp,
                                        fontWeight = FontWeight.Bold,
                                        color = KamattaColors.TextPrimary,
                                    )
                                    Text(text = reason.description, fontSize = 12.sp, color = KamattaColors.TextSecondary)
                                }
                            }
                        }
                    }

                    item {
                        val detailRequired = ui.selectedReason?.requiresDetail == true
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text(
                                // sd06-17: その他なら詳細を必須にする
                                text = if (detailRequired) "詳細（必須）" else "詳細（任意）",
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.TextSecondary,
                            )
                            OutlinedTextField(
                                value = ui.detail,
                                onValueChange = { presenter.updateDetail(it) },
                                modifier = Modifier.fillMaxWidth(),
                                minLines = 3,
                                placeholder = { Text("状況を具体的に書いてください") },
                            )
                            Text(
                                text = "${ui.detail.codePointLength()}/500",
                                fontSize = 11.sp,
                                color = KamattaColors.TextSecondary,
                            )
                            ui.validationError?.let {
                                Text(text = it, fontSize = 12.sp, color = KamattaColors.Error)
                            }
                            Text(
                                text = "通報したことは相手に通知されません",
                                fontSize = 11.sp,
                                color = KamattaColors.TextSecondary,
                            )
                        }
                    }
                    item {
                        Button(
                            onClick = { scope.launch { presenter.submit() } },
                            enabled = ui.canSubmit,
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(12.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = KamattaColors.Error,
                                contentColor = KamattaColors.Surface,
                            ),
                        ) {
                            Text("通報する", fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }
        }
    }
}
