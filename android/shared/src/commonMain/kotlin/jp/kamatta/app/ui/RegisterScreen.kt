package jp.kamatta.app.ui

// sd02 アカウント新規登録画面 (参考レイアウト: docs/references/android-layout/.../activity_register.xml)
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_shape_03761
import jp.kamatta.app.util.parseIsoToJstDateTime
import jp.kamatta.app.util.todayJstDate
import jp.kamatta.app.platform.SystemBackHandler
import kotlinx.coroutines.launch
import kotlin.time.Clock
import kotlin.time.ExperimentalTime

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

    // sd02-31〜33: 削除後 30 日以内の場合、復元するか 1 から作り直すかを全画面で選ぶ(activity_restore.xml)
    val pending = state.pendingRestoreChoice
    if (pending != null) {
        RestoreChoiceScreen(
            pending = pending,
            isLoading = state.isLoading,
            message = state.message,
            onSubmit = { restore ->
                scope.launch {
                    if (presenter.onChooseRestoreOrNew(restore = restore)) onRegisterSuccess()
                }
            },
            onCancel = { cancelRestoreChoice(state.isLoading, presenter::dismissRestoreChoice) },
        )
        // ダイアログだった間と同じく、端末の戻るでも新規登録へ戻る(全画面なので受けないとアプリが閉じる)
        SystemBackHandler { cancelRestoreChoice(state.isLoading, presenter::dismissRestoreChoice) }
        return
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

/**
 * アカウントの復元(activity_restore.xml。sd02-31〜94)。
 * 削除日・復元の期限の札・「アカウントを復元する」「1から作り直す」の 2 択のカード・下の確定ボタン。
 * 以前のアカウントの名前・所属・数(投稿・いいね・フォロー・フォロワー)のカードは、登録確認の API が返さないので出さない(#152)。
 * レイアウトに戻る導線が無いので、新規登録へ戻る「キャンセル」を下に小さく置く(#151)。
 */
@Composable
private fun RestoreChoiceScreen(
    pending: PendingRestoreChoice,
    isLoading: Boolean,
    message: String?,
    onSubmit: (restore: Boolean) -> Unit,
    onCancel: () -> Unit,
) {
    var restore by remember(pending) { mutableStateOf(true) }
    // 上の部分だけ縦に流し、確定ボタン・注記・キャンセルは画面の下に置く(PostComposerScreen と同じ形)
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(KamattaColors.Background)
            .padding(start = 24.dp, end = 24.dp, bottom = 28.dp),
    ) {
        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(top = 40.dp),
        ) {
            // bg_r18_primary 64dp + ic_shape_03761 34dp
            Box(
                modifier = Modifier.size(64.dp).clip(RoundedCornerShape(18.dp)).background(KamattaColors.Primary),
                contentAlignment = Alignment.Center,
            ) {
                KamattaIcon(Res.drawable.ic_shape_03761, null, 34.dp, KamattaColors.TextPrimary)
            }
            Text(
                text = "以前のアカウントが見つかりました",
                fontSize = KamattaTextSize.T20,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
                modifier = Modifier.padding(top = 16.dp),
            )
            Text(
                text = restoreIntroText(pending.deletedAt),
                fontSize = KamattaTextSize.T13,
                lineHeight = 21.sp,
                color = KamattaColors.TextSecondary,
                modifier = Modifier.padding(top = 6.dp),
            )
            restoreDeadlineLabel(pending.restoreDeadline)?.let { label ->
                // bg_r13_primary_container の札
                Text(
                    text = label,
                    fontSize = KamattaTextSize.T12,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.OnPrimaryContainer,
                    modifier = Modifier
                        .padding(top = 16.dp)
                        .clip(RoundedCornerShape(13.5.dp))
                        .background(KamattaColors.PrimaryContainer)
                        .padding(horizontal = 12.dp, vertical = 5.dp),
                )
            }
            if (message != null) {
                ErrorBanner(message = message, modifier = Modifier.padding(top = 16.dp))
            }
            Column(modifier = Modifier.padding(top = 16.dp).selectableGroup()) {
                RestoreOptionCard(
                    title = "アカウントを復元する",
                    description = AnnotatedString("投稿・いいね・フォロー・フォロワー・イベント・予定・DMなど、すべて削除前の状態に戻します"),
                    selected = restore,
                    enabled = !isLoading,
                    onClick = { restore = true },
                )
                Spacer(Modifier.height(10.dp))
                RestoreOptionCard(
                    title = "1から作り直す",
                    description = buildAnnotatedString {
                        append("まっさらな状態で始めます。")
                        withStyle(SpanStyle(color = KamattaColors.Error)) {
                            append("以前のデータはすべて完全に削除され、元に戻せなくなります")
                        }
                    },
                    selected = !restore,
                    enabled = !isLoading,
                    onClick = { restore = false },
                )
            }
        }
        KamattaButton(
            text = restoreSubmitLabel(restore),
            onClick = { onSubmit(restore) },
            size = KamattaButtonSize.Sheet,
            enabled = !isLoading,
            modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
        )
        Text(
            text = "30日を過ぎると、以前のデータは自動で完全に削除されます",
            fontSize = KamattaTextSize.T12,
            color = KamattaColors.TextSecondary,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth().padding(top = 10.dp),
        )
        KamattaTextButton(
            text = "キャンセル",
            onClick = onCancel,
            color = KamattaColors.TextSecondary,
            enabled = !isLoading,
            modifier = Modifier.align(Alignment.CenterHorizontally).padding(top = 4.dp),
        )
    }
}

/** 2 択のカード(選択中は bg_r16_c_fffbeb_line_primary + 丸の中に点、未選択は bg_r16_white_line_border_2)。 */
@Composable
private fun RestoreOptionCard(
    title: String,
    description: AnnotatedString,
    selected: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(16.dp)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(if (selected) KamattaColors.CFFFBEB else KamattaColors.White)
            .border(2.dp, if (selected) KamattaColors.Primary else KamattaColors.Border, shape)
            .selectable(selected = selected, enabled = enabled, role = Role.RadioButton, onClick = onClick)
            .padding(16.dp),
    ) {
        Box(
            modifier = Modifier
                .padding(top = 1.dp)
                .size(22.dp)
                .border(2.dp, if (selected) KamattaColors.Primary else KamattaColors.BorderStrong, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            if (selected) Box(Modifier.size(10.dp).clip(CircleShape).background(KamattaColors.Primary))
        }
        Column(modifier = Modifier.padding(start = 12.dp)) {
            Text(title, fontSize = KamattaTextSize.T15, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            Text(
                text = description,
                fontSize = KamattaTextSize.T12,
                lineHeight = 19.sp,
                color = KamattaColors.TextSecondary,
                modifier = Modifier.padding(top = 3.dp),
            )
        }
    }
}

/** 日本時間の「M月d日」(activity_restore.xml「11月20日」)。読めなければ null。 */
internal fun formatJstMonthDayJa(iso: String?): String? {
    val date = iso?.let { parseIsoToJstDateTime(it) }?.date ?: return null
    return "${date.month}月${date.day}日"
}

/** 復元の画面の説明文。削除日が読めないときは日付を省く。 */
internal fun restoreIntroText(deletedAtIso: String?): String {
    val deleted = formatJstMonthDayJa(deletedAtIso)
    val head = if (deleted != null) "このGoogleアカウントは${deleted}に削除されています。" else "このGoogleアカウントは削除されています。"
    return head + "どちらで始めるか選んでください。"
}

/**
 * 復元の期限の札「12月20日まで復元できます（あと22日）」。残りの日数は日本時間の暦日の差(期限の日が今日なら 0 日)。
 * 期限が読めなければ null(札を出さない)。テストでは [nowEpochSeconds] を渡す。
 */
@OptIn(ExperimentalTime::class)
internal fun restoreDeadlineLabel(
    deadlineIso: String?,
    nowEpochSeconds: Long = Clock.System.now().epochSeconds,
): String? {
    val deadline = deadlineIso?.let { parseIsoToJstDateTime(it) }?.date ?: return null
    val daysLeft = (deadline.toEpochDay() - todayJstDate(nowEpochSeconds).toEpochDay()).coerceAtLeast(0)
    return "${deadline.month}月${deadline.day}日まで復元できます（あと${daysLeft}日）"
}

/**
 * 復元の画面の「キャンセル」と端末の戻る: 新規登録へ戻る。送っている間は何もしない(戻る操作は受けてアプリを閉じない)。
 */
internal fun cancelRestoreChoice(isLoading: Boolean, dismiss: () -> Unit) {
    if (!isLoading) dismiss()
}

/** 下の確定ボタンの文字(選んだほうに合わせる)。 */
internal fun restoreSubmitLabel(restore: Boolean): String = if (restore) "復元して始める" else "1から始める"
