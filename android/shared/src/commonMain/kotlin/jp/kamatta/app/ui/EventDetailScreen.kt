package jp.kamatta.app.ui

// sd08 イベント詳細画面(参加・取り消し・お知らせ・質問とやりとり・主催者の … から編集/中止/削除)。
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.EventDetailDto
import jp.kamatta.app.data.EventQuestionDto
import jp.kamatta.app.util.formatJstMonthDayTime
import jp.kamatta.app.util.formatJstTime
import jp.kamatta.app.util.resolveMediaUrl
import kotlinx.coroutines.launch

@Composable
fun EventDetailScreen(
    presenter: EventDetailPresenter,
    onBack: () -> Unit,
    onOpenEditor: (Long) -> Unit,
    onReportEvent: (Long) -> Unit,
    onReportQuestion: (Long) -> Unit,
    onDeleted: () -> Unit,
    onSessionExpired: () -> Unit,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()
    var menuOpen by remember { mutableStateOf(false) }
    var confirmCancelParticipation by remember { mutableStateOf(false) }
    var showCancelEventDialog by remember { mutableStateOf(false) }
    var confirmDeleteEvent by remember { mutableStateOf(false) }
    var deleteQuestionId by remember { mutableStateOf<Long?>(null) }

    LaunchedEffect(presenter) { presenter.load() }
    LaunchedEffect(ui.sessionExpired) { if (ui.sessionExpired) onSessionExpired() }
    LaunchedEffect(ui.eventDeleted) { if (ui.eventDeleted) onDeleted() }

    val ev = ui.event

    // sd08-53〜54: 取り消しの確認
    if (confirmCancelParticipation) {
        AlertDialog(
            onDismissRequest = { confirmCancelParticipation = false },
            title = { Text("参加を取り消しますか？") },
            confirmButton = {
                TextButton(onClick = {
                    confirmCancelParticipation = false
                    scope.launch { presenter.cancelParticipation() }
                }) { Text("取り消す") }
            },
            dismissButton = { TextButton(onClick = { confirmCancelParticipation = false }) { Text("やめる") } },
        )
    }
    // sd08-146〜147: 中止の確認と中止理由の入力欄(fragment_event_host_cancel.xml)
    if (showCancelEventDialog) {
        AlertDialog(
            onDismissRequest = { showCancelEventDialog = false },
            title = { Text("イベントを中止しますか？") },
            text = {
                Column {
                    Text("参加している人に中止のお知らせが届きます。中止は取り消せません。", fontSize = 13.sp)
                    OutlinedTextField(
                        value = ui.cancelReasonInput,
                        onValueChange = presenter::updateCancelReasonInput,
                        label = { Text("中止理由（必須）") },
                        isError = ui.validationError != null,
                        supportingText = ui.validationError?.let { msg -> { Text(msg) } },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = {
                    scope.launch { if (presenter.cancelEvent()) showCancelEventDialog = false }
                }) { Text("中止する", color = KamattaColors.Error) }
            },
            dismissButton = { TextButton(onClick = { showCancelEventDialog = false }) { Text("やめる") } },
        )
    }
    if (confirmDeleteEvent && ev != null) {
        EventDeleteConfirmDialog(
            title = ev.title,
            onConfirm = {
                confirmDeleteEvent = false
                scope.launch { presenter.deleteEvent() }
            },
            onDismiss = { confirmDeleteEvent = false },
        )
    }
    // sd08-129〜130: 質問・回答の削除の確認
    deleteQuestionId?.let { qid ->
        AlertDialog(
            onDismissRequest = { deleteQuestionId = null },
            title = { Text("削除しますか？") },
            confirmButton = {
                TextButton(onClick = {
                    deleteQuestionId = null
                    scope.launch { presenter.deleteQuestion(qid) }
                }) { Text("削除する", color = KamattaColors.Error) }
            },
            dismissButton = { TextButton(onClick = { deleteQuestionId = null }) { Text("キャンセル") } },
        )
    }

    Column(modifier = Modifier.fillMaxSize().background(KamattaColors.Background)) {
        Surface(color = KamattaColors.Surface) {
            Column {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(onClick = onBack) {
                        Text("戻る", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                    }
                    Text(
                        text = "イベント詳細",
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        modifier = Modifier.weight(1f),
                    )
                    if (ev != null) {
                        Box {
                            TextButton(onClick = { menuOpen = true }) {
                                Text("…", fontWeight = FontWeight.Bold, color = KamattaColors.TextSecondary)
                            }
                            DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                                if (ev.isOrganizer) {
                                    // sd08-20: 編集・中止・削除(中止した場合は削除だけ)
                                    if (!ev.isCanceled) {
                                        DropdownMenuItem(text = { Text("編集") }, onClick = {
                                            menuOpen = false
                                            onOpenEditor(ev.eventId)
                                        })
                                        DropdownMenuItem(text = { Text("中止") }, onClick = {
                                            menuOpen = false
                                            showCancelEventDialog = true
                                        })
                                    }
                                    DropdownMenuItem(text = { Text("削除", color = KamattaColors.Error) }, onClick = {
                                        menuOpen = false
                                        confirmDeleteEvent = true
                                    })
                                } else {
                                    // sd08-22・141〜142: 通報画面(sd06)へ遷移する
                                    DropdownMenuItem(text = { Text("このイベントを通報") }, onClick = {
                                        menuOpen = false
                                        presenter.reportEvent(onReportEvent)
                                    })
                                }
                            }
                        }
                    }
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        }

        when {
            ui.isLoading && ev == null -> {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
            }
            ui.notFound -> {
                // sd08-15: イベントが見つからないことを表示し、前の画面へ戻る
                Column(
                    modifier = Modifier.fillMaxSize().padding(24.dp),
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text("イベントが見つかりませんでした", fontWeight = FontWeight.Bold, color = KamattaColors.TextSecondary)
                    TextButton(onClick = onBack) { Text("前の画面へ戻る") }
                }
            }
            ev == null -> {
                Column(modifier = Modifier.fillMaxSize().padding(24.dp)) {
                    Text(ui.errorMessage ?: "読み込めませんでした", color = KamattaColors.ErrorDark)
                    TextButton(onClick = { scope.launch { presenter.load() } }) { Text("再読込") }
                }
            }
            else -> EventDetailBody(
                ui = ui,
                ev = ev,
                presenter = presenter,
                onJoin = { scope.launch { presenter.join() } },
                onCancelParticipation = { confirmCancelParticipation = true },
                onPostAnnouncement = { scope.launch { presenter.postAnnouncement() } },
                onPostQuestion = { scope.launch { presenter.postQuestion() } },
                onPostReply = { qid -> scope.launch { presenter.postReply(qid) } },
                onDeleteQuestion = { qid -> deleteQuestionId = qid },
                onReportQuestion = { qid -> presenter.reportQuestion(qid, onReportQuestion) },
                onDismissMessages = { presenter.dismissMessages() },
            )
        }
    }
}

@Composable
private fun EventDetailBody(
    ui: EventDetailUiState,
    ev: EventDetailDto,
    presenter: EventDetailPresenter,
    onJoin: () -> Unit,
    onCancelParticipation: () -> Unit,
    onPostAnnouncement: () -> Unit,
    onPostQuestion: () -> Unit,
    onPostReply: (Long) -> Unit,
    onDeleteQuestion: (Long) -> Unit,
    onReportQuestion: (Long) -> Unit,
    onDismissMessages: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        val message = ui.errorMessage ?: ui.validationError ?: ui.infoMessage
        if (message != null) {
            val isError = ui.errorMessage != null || ui.validationError != null
            Surface(
                shape = RoundedCornerShape(10.dp),
                color = if (isError) KamattaColors.ErrorContainer else KamattaColors.PrimaryContainer,
                onClick = onDismissMessages,
            ) {
                Text(
                    text = message,
                    fontSize = 13.sp,
                    color = if (isError) KamattaColors.ErrorDark else KamattaColors.OnPrimaryContainer,
                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                )
            }
        }
        // sd08-16: 中止したことと中止理由
        if (ev.isCanceled) {
            Surface(shape = RoundedCornerShape(10.dp), color = KamattaColors.ErrorSurface) {
                Column(modifier = Modifier.fillMaxWidth().padding(12.dp)) {
                    Text("このイベントは中止しました", fontWeight = FontWeight.Bold, color = KamattaColors.ErrorTextDark)
                    ev.cancelReason?.let { Text("理由: $it", fontSize = 13.sp, color = KamattaColors.ErrorTextDark) }
                }
            }
        }
        if (ev.hasCoverImage) {
            val coverUrl = resolveMediaUrl(LocalApiBaseUrl.current, ev.coverImageUrl)
            KamattaAsyncImage(
                model = coverUrl,
                contentDescription = "${ev.title}のカバー画像",
                modifier = Modifier
                    .fillMaxWidth()
                    .height(200.dp)
                    .clip(RoundedCornerShape(12.dp)),
                fallbackText = "カバー画像を読み込めませんでした",
            )
        }
        Text(ev.title, fontSize = 20.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)

        val time = buildString {
            append(formatJstMonthDayTime(ev.startsAt))
            append("〜")
            append(formatJstTime(ev.endsAt))
            ev.doorsOpenAt?.let { append("（${formatJstTime(it)} 開場）") }
        }
        InfoRow("日時", time)
        InfoRow("場所", ev.venueSummary())
        InfoRow("主催", ev.organizerDisplayName)
        if (ev.hasCapacity && ev.capacity != null) {
            InfoRow("定員", "${ev.capacity}名" + (ev.remainingCapacity?.let { "（残り${it}名）" } ?: ""))
        }
        InfoRow("申込締切", ev.entryDeadline?.let(::formatJstMonthDayTime) ?: "開始日時まで")
        ev.description?.takeIf { it.isNotBlank() }?.let {
            Text(it, fontSize = 14.sp, color = KamattaColors.TextPrimary)
        }
        Text(
            participantLabel(ev.hasCapacity, ev.capacity, ev.participantCount),
            fontSize = 13.sp,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextSecondary,
        )

        // sd08-17〜19: 参加希望・取り消し・受付終了
        when (ui.joinButton) {
            JoinButtonState.JOIN -> PrimaryButton("参加希望", enabled = !ui.isSubmitting, onClick = onJoin)
            JoinButtonState.CANCEL -> Button(
                onClick = onCancelParticipation,
                enabled = !ui.isSubmitting,
                modifier = Modifier.fillMaxWidth(),
                colors = ButtonDefaults.buttonColors(
                    containerColor = KamattaColors.SurfaceVariant,
                    contentColor = KamattaColors.TextPrimary,
                ),
            ) { Text("参加を取り消す", fontWeight = FontWeight.Bold) }
            JoinButtonState.CLOSED -> PrimaryButton("受付終了", enabled = false, onClick = {})
            JoinButtonState.HIDDEN -> Unit
        }

        HorizontalDivider(color = KamattaColors.Border)
        // sd08-23・86〜87: お知らせ(最新 1 件。すべて見るで全件)
        SectionTitle("お知らせ", "${ev.announcements.size}件")
        if (ev.isOrganizer && ui.canInteract) {
            // sd08-20・66: 主催者だけお知らせを投稿できる
            InputWithSend(
                value = ui.announcementInput,
                onValueChange = presenter::updateAnnouncementInput,
                label = "お知らせを入力",
                enabled = !ui.isSubmitting,
                onSend = onPostAnnouncement,
            )
        }
        val announcements = if (ui.showAllAnnouncements) ev.announcements else ev.announcements.take(1)
        if (announcements.isEmpty()) {
            Text("お知らせはまだありません", fontSize = 13.sp, color = KamattaColors.TextSecondary)
        }
        announcements.forEach { a ->
            Surface(shape = RoundedCornerShape(10.dp), color = KamattaColors.Surface) {
                Column(modifier = Modifier.fillMaxWidth().padding(10.dp)) {
                    Text(formatJstMonthDayTime(a.postedAt), fontSize = 11.sp, color = KamattaColors.TextSecondary)
                    Text(a.body, fontSize = 14.sp, color = KamattaColors.TextPrimary)
                }
            }
        }
        if (!ui.showAllAnnouncements && ev.announcements.size > 1) {
            TextButton(onClick = presenter::showAllAnnouncements) { Text("すべて見る（${ev.announcements.size}件）") }
        }

        HorizontalDivider(color = KamattaColors.Border)
        SectionTitle(
            "質問・やりとり",
            if (ev.isOrganizer && ev.unansweredQuestionCount > 0) "未回答 ${ev.unansweredQuestionCount}件" else "",
        )
        if (!ev.isOrganizer && ui.canInteract) {
            // sd08-22・88: 主催者以外は質問できる
            InputWithSend(
                value = ui.questionInput,
                onValueChange = presenter::updateQuestionInput,
                label = "質問する",
                enabled = !ui.isSubmitting,
                onSend = onPostQuestion,
            )
        }
        if (ev.questions.isEmpty()) {
            Text("質問はまだありません", fontSize = 13.sp, color = KamattaColors.TextSecondary)
        }
        ev.questions.forEach { q ->
            QuestionBlock(
                q = q,
                ui = ui,
                presenter = presenter,
                onPostReply = onPostReply,
                onDeleteQuestion = onDeleteQuestion,
                onReportQuestion = onReportQuestion,
            )
        }
    }
}

@Composable
private fun QuestionBlock(
    q: EventQuestionDto,
    ui: EventDetailUiState,
    presenter: EventDetailPresenter,
    onPostReply: (Long) -> Unit,
    onDeleteQuestion: (Long) -> Unit,
    onReportQuestion: (Long) -> Unit,
) {
    Surface(
        shape = RoundedCornerShape(10.dp),
        color = KamattaColors.Surface,
        border = BorderStroke(1.dp, KamattaColors.Border),
    ) {
        Column(modifier = Modifier.fillMaxWidth().padding(10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            MessageLine(
                author = q.authorDisplayName,
                postedAt = q.postedAt,
                body = q.body,
                isOrganizer = false,
                canDelete = q.canDelete,
                canReport = !q.isMine,
                onDelete = { onDeleteQuestion(q.questionId) },
                onReport = { onReportQuestion(q.questionId) },
            )
            // sd08-24・126〜127: 回答が 4 件以上なら最初と最新の 1 件だけ出してたたむ
            val expanded = q.questionId in ui.expandedQuestionIds
            val replies = q.replies
            val visible = if (!expanded && replies.size >= 4) listOf(replies.first(), replies.last()) else replies
            if (replies.none { it.isOrganizer }) {
                Text("主催者の回答を待っています", fontSize = 12.sp, color = KamattaColors.TextSecondary)
            }
            visible.forEachIndexed { index, r ->
                Row {
                    Box(modifier = Modifier.width(16.dp))
                    MessageLine(
                        author = r.authorDisplayName,
                        postedAt = r.postedAt,
                        body = r.body,
                        isOrganizer = r.isOrganizer,
                        canDelete = r.canDelete,
                        canReport = !r.isMine,
                        onDelete = { onDeleteQuestion(r.questionId) },
                        onReport = { onReportQuestion(r.questionId) },
                    )
                }
                if (!expanded && replies.size >= 4 && index == 0) {
                    TextButton(onClick = { presenter.expandReplies(q.questionId) }) {
                        Text("返信をさらに表示（${replies.size - 2}件）", fontSize = 12.sp)
                    }
                }
            }
            // sd08-21・106: 主催者か質問者は返信できる(中止したら出さない)
            if (q.canReply && ui.canInteract) {
                InputWithSend(
                    value = ui.replyInputs[q.questionId].orEmpty(),
                    onValueChange = { presenter.updateReplyInput(q.questionId, it) },
                    label = "返信する",
                    enabled = !ui.isSubmitting,
                    onSend = { onPostReply(q.questionId) },
                )
            }
        }
    }
}

@Composable
private fun MessageLine(
    author: String,
    postedAt: String,
    body: String,
    isOrganizer: Boolean,
    canDelete: Boolean,
    canReport: Boolean,
    onDelete: () -> Unit,
    onReport: () -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(author, fontSize = 13.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            if (isOrganizer) {
                Box(modifier = Modifier.width(6.dp))
                EventBadge("主催者", KamattaColors.PrimaryContainer, KamattaColors.OnPrimaryContainer)
            }
            Text(
                "  ${formatJstMonthDayTime(postedAt)}",
                fontSize = 11.sp,
                color = KamattaColors.TextSecondary,
                modifier = Modifier.weight(1f),
            )
            // sd08-128・139: 質問・回答の … から削除・通報(自分の投稿には通報を出さない)
            if (canDelete || canReport) {
                Box {
                    TextButton(onClick = { menuOpen = true }) { Text("…", color = KamattaColors.TextSecondary) }
                    DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                        if (canDelete) {
                            DropdownMenuItem(text = { Text("削除", color = KamattaColors.Error) }, onClick = {
                                menuOpen = false
                                onDelete()
                            })
                        }
                        if (canReport) {
                            DropdownMenuItem(text = { Text("通報") }, onClick = {
                                menuOpen = false
                                onReport()
                            })
                        }
                    }
                }
            }
        }
        Text(body, fontSize = 14.sp, color = KamattaColors.TextPrimary)
    }
}

@Composable
private fun InfoRow(label: String, value: String) {
    Row {
        Text(label, fontSize = 13.sp, color = KamattaColors.TextSecondary, modifier = Modifier.width(72.dp))
        Text(value, fontSize = 14.sp, color = KamattaColors.TextPrimary)
    }
}

@Composable
private fun SectionTitle(title: String, trailing: String) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(title, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary, modifier = Modifier.weight(1f))
        if (trailing.isNotEmpty()) Text(trailing, fontSize = 12.sp, color = KamattaColors.TextSecondary)
    }
}

@Composable
private fun InputWithSend(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    enabled: Boolean,
    onSend: () -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        OutlinedTextField(
            value = value,
            onValueChange = onValueChange,
            label = { Text(label) },
            modifier = Modifier.weight(1f),
        )
        TextButton(onClick = onSend, enabled = enabled) { Text("送信") }
    }
}

@Composable
private fun PrimaryButton(label: String, enabled: Boolean, onClick: () -> Unit) {
    Button(
        onClick = onClick,
        enabled = enabled,
        modifier = Modifier.fillMaxWidth(),
        colors = ButtonDefaults.buttonColors(
            containerColor = KamattaColors.Primary,
            contentColor = KamattaColors.TextPrimary,
        ),
    ) { Text(label, fontWeight = FontWeight.Bold) }
}
