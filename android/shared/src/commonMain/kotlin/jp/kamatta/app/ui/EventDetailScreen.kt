package jp.kamatta.app.ui

// sd08 イベント詳細画面(参加・取り消し・お知らせ・質問とやりとり・主催者の … から編集/中止/削除)。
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.EventDetailDto
import jp.kamatta.app.data.EventQuestionDto
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_announce
import jp.kamatta.app.generated.resources.ic_cancel
import jp.kamatta.app.generated.resources.ic_cancel_20
import jp.kamatta.app.generated.resources.ic_chevron_right
import jp.kamatta.app.generated.resources.ic_delete
import jp.kamatta.app.generated.resources.ic_delete_18
import jp.kamatta.app.generated.resources.ic_edit_18
import jp.kamatta.app.generated.resources.ic_flag
import jp.kamatta.app.generated.resources.ic_more
import jp.kamatta.app.generated.resources.ic_send
import jp.kamatta.app.util.formatJstMonthDayTime
import jp.kamatta.app.util.formatJstTime
import jp.kamatta.app.util.formatRelativeTime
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
        KamattaDialog(
            title = "参加を取り消しますか？",
            confirmText = "取り消す",
            onConfirm = {
                confirmCancelParticipation = false
                scope.launch { presenter.cancelParticipation() }
            },
            onDismiss = { confirmCancelParticipation = false },
        )
    }
    // sd08-146〜147: 中止の確認と中止理由の入力欄(fragment_event_host_cancel.xml)
    if (showCancelEventDialog) {
        KamattaDialog(
            title = "イベントを中止しますか？",
            message = "参加している人に中止のお知らせが届きます。中止は取り消せません。",
            icon = Res.drawable.ic_cancel,
            iconBackground = KamattaColors.CFFF1DC,
            iconTint = KamattaColors.C9A5B00,
            confirmText = "中止する",
            confirmColor = KamattaColors.C9A5B00,
            onConfirm = {
                scope.launch { if (presenter.cancelEvent()) showCancelEventDialog = false }
            },
            onDismiss = { showCancelEventDialog = false },
        ) {
            FieldLabel("キャンセル理由", required = true)
            KamattaTextField(
                value = ui.cancelReasonInput,
                onValueChange = presenter::updateCancelReasonInput,
                placeholder = "例：講師の都合により開催できなくなりました",
                singleLine = false,
                minHeight = 96.dp,
                isError = ui.validationError != null,
                contentDescription = "キャンセル理由",
                modifier = Modifier.padding(top = 12.dp),
            )
            val error = ui.validationError
            if (error != null) {
                FieldError(error)
            } else {
                FieldHelper("入力した理由は、参加者への通知とイベント詳細に表示されます")
            }
        }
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
        KamattaDialog(
            title = "削除しますか？",
            message = "削除すると元に戻せません。",
            icon = Res.drawable.ic_delete,
            confirmText = "削除する",
            onConfirm = {
                deleteQuestionId = null
                scope.launch { presenter.deleteQuestion(qid) }
            },
            onDismiss = { deleteQuestionId = null },
        )
    }

    Column(modifier = Modifier.fillMaxSize().background(KamattaColors.Background)) {
        // fragment_event_detail.xml: 地なしの戻る + 「イベント詳細」 + 通知ベル(主催者の画面はベルなし)
        BackTopBar(
            title = "イベント詳細",
            onBack = onBack,
            backStyle = TopBarButtonStyle.Plain,
            showBell = ev?.isOrganizer != true,
            actions = {
                if (ev != null) {
                    Box {
                        TopBarIconButton(
                            icon = Res.drawable.ic_more,
                            contentDescription = "イベントのメニュー",
                            onClick = { menuOpen = true },
                            style = TopBarButtonStyle.Plain,
                            tint = KamattaColors.TextSecondary,
                            iconSize = 18.dp,
                        )
                        KamattaDropdownMenu(expanded = menuOpen, onDismiss = { menuOpen = false }) {
                            if (ev.isOrganizer) {
                                // sd08-20: 編集・中止・削除(中止した場合は削除だけ)
                                if (!ev.isCanceled) {
                                    KamattaMenuItem("編集", icon = Res.drawable.ic_edit_18, onClick = {
                                        menuOpen = false
                                        onOpenEditor(ev.eventId)
                                    })
                                    KamattaMenuItem("中止", icon = Res.drawable.ic_cancel, onClick = {
                                        menuOpen = false
                                        showCancelEventDialog = true
                                    })
                                }
                                KamattaMenuItem("削除", icon = Res.drawable.ic_delete_18, danger = true, onClick = {
                                    menuOpen = false
                                    confirmDeleteEvent = true
                                })
                            } else {
                                // sd08-22・141〜142: 通報画面(sd06)へ遷移する
                                KamattaMenuItem("このイベントを通報", icon = Res.drawable.ic_flag, onClick = {
                                    menuOpen = false
                                    presenter.reportEvent(onReportEvent)
                                })
                            }
                        }
                    }
                }
            },
        )

        when {
            ui.isLoading && ev == null -> LoadingBox()
            ui.notFound -> {
                // sd08-15: イベントが見つからないことを表示し、前の画面へ戻る
                EmptyStateBox(
                    text = "イベントが見つかりませんでした",
                    modifier = Modifier.padding(16.dp),
                    action = { KamattaTextButton("前の画面へ戻る", onClick = onBack) },
                )
            }
            ev == null -> {
                ErrorBanner(
                    message = ui.errorMessage ?: "読み込めませんでした",
                    onRetry = { scope.launch { presenter.load() } },
                    retryText = "再読込",
                    modifier = Modifier.padding(16.dp),
                )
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
            val dismiss = Modifier.clickable(onClick = onDismissMessages)
            if (isError) ErrorBanner(message, modifier = dismiss) else InfoBanner(message, modifier = dismiss)
        }
        // sd08-16: 中止したことと中止理由
        if (ev.isCanceled) {
            CanceledBanner(ev.cancelReason)
        }

        // イベント情報のカード(bg_r16_white_line_border・内側 15)
        KamattaCard {
            Column(modifier = Modifier.padding(15.dp)) {
                if (ev.hasCoverImage) {
                    KamattaAsyncImage(
                        rawUrl = ev.coverImageUrl,
                        contentDescription = "${ev.title}のカバー画像",
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(200.dp)
                            .clip(RoundedCornerShape(15.dp))
                            .background(KamattaColors.SurfaceVariant),
                        fallbackText = "カバー画像を読み込めませんでした",
                    )
                    Spacer(Modifier.height(10.dp))
                }
                Text(ev.title, fontSize = KamattaTextSize.T18, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)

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
                    Text(
                        it,
                        fontSize = KamattaTextSize.T14,
                        color = KamattaColors.TextPrimary,
                        lineHeight = 24.sp,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 10.dp)
                            .topBorder(KamattaColors.Border)
                            .padding(top = 11.dp),
                    )
                }
                Row(modifier = Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                    AvatarStack(ev.participantCount.coerceAtMost(3L).toInt())
                    if (ev.participantCount > 0) Spacer(Modifier.width(8.dp))
                    Text(
                        participantLabel(ev.hasCapacity, ev.capacity, ev.participantCount),
                        fontSize = KamattaTextSize.T12,
                        color = KamattaColors.TextSecondary,
                    )
                }
            }
        }

        // sd08-17〜19: 参加希望・取り消し・受付終了
        when (ui.joinButton) {
            JoinButtonState.JOIN -> KamattaButton(
                text = "参加希望",
                onClick = onJoin,
                enabled = !ui.isSubmitting,
                modifier = Modifier.fillMaxWidth(),
            )
            JoinButtonState.CANCEL -> KamattaButton(
                text = "参加を取り消す",
                onClick = onCancelParticipation,
                enabled = !ui.isSubmitting,
                style = KamattaButtonStyle.Neutral,
                modifier = Modifier.fillMaxWidth(),
            )
            JoinButtonState.CLOSED -> KamattaButton(
                text = "受付終了",
                onClick = {},
                enabled = false,
                modifier = Modifier.fillMaxWidth(),
            )
            JoinButtonState.HIDDEN -> Unit
        }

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
            EmptyStateBox("お知らせはまだありません")
        }
        announcements.forEach { a ->
            AnnouncementRow(author = a.authorDisplayName, postedAt = a.postedAt, body = a.body)
        }
        if (!ui.showAllAnnouncements && ev.announcements.size > 1) {
            SeeAllButton("すべて見る（${ev.announcements.size}件）", onClick = presenter::showAllAnnouncements)
        }

        SectionTitle(
            title = "質問・やりとり",
            count = "${ev.questions.size}件",
            trailing = {
                if (ev.isOrganizer && ev.unansweredQuestionCount > 0) {
                    StatusBadge("未回答 ${ev.unansweredQuestionCount}件", KamattaColors.ErrorContainer, KamattaColors.Error)
                }
            },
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
            EmptyStateBox("質問はまだありません")
        }
        ev.questions.forEach { q ->
            QuestionBlock(
                q = q,
                ui = ui,
                isOrganizerView = ev.isOrganizer,
                presenter = presenter,
                onPostReply = onPostReply,
                onDeleteQuestion = onDeleteQuestion,
                onReportQuestion = onReportQuestion,
            )
        }
    }
}

/** 中止のお知らせ(fragment_event_detail_host_canceled.xml: error_container の地・c_f5c2bc の線・角丸 16・内側 15)。 */
@Composable
private fun CanceledBanner(reason: String?) {
    val shape = RoundedCornerShape(16.dp)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(KamattaColors.ErrorContainer)
            .border(1.dp, KamattaColors.CF5C2BC, shape)
            .padding(15.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            KamattaIcon(Res.drawable.ic_cancel_20, null, 20.dp, KamattaColors.ErrorDark)
            Spacer(Modifier.width(8.dp))
            Text(
                "このイベントは中止しました",
                fontSize = KamattaTextSize.T15,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.ErrorDark,
            )
        }
        if (reason != null) {
            Column(
                modifier = Modifier
                    .padding(top = 8.dp)
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(KamattaColors.White)
                    .padding(horizontal = 12.dp, vertical = 10.dp),
            ) {
                Text(
                    "キャンセル理由",
                    fontSize = KamattaTextSize.T11,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.padding(bottom = 2.dp),
                )
                Text(reason, fontSize = KamattaTextSize.T14, color = KamattaColors.TextPrimary, lineHeight = 22.5.sp)
            }
        }
    }
}

/** お知らせ 1 件(白地・border の線・角丸 14・内側 13。34dp の丸に ic_announce、投稿者 12sp 太字と相対時刻)。 */
@Composable
private fun AnnouncementRow(author: String, postedAt: String, body: String) {
    val shape = RoundedCornerShape(14.dp)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(KamattaColors.White)
            .border(1.dp, KamattaColors.Border, shape)
            .padding(13.dp),
    ) {
        Box(
            modifier = Modifier.size(34.dp).clip(CircleShape).background(KamattaColors.PrimaryContainer),
            contentAlignment = Alignment.Center,
        ) {
            KamattaIcon(Res.drawable.ic_announce, null, 18.dp, KamattaColors.OnPrimaryContainer)
        }
        Column(modifier = Modifier.weight(1f).padding(start = 10.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    author,
                    fontSize = KamattaTextSize.T12,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                    modifier = Modifier.weight(1f),
                )
                Text(formatRelativeTime(postedAt), fontSize = KamattaTextSize.T12, color = KamattaColors.TextSecondary)
            }
            Text(body, fontSize = KamattaTextSize.T14, color = KamattaColors.TextPrimary, modifier = Modifier.padding(top = 3.dp))
        }
    }
}

/** 「すべて見る（N件）」(13sp 太字 on_primary_container + ic_chevron_right 14dp・高さ 36)。 */
@Composable
private fun SeeAllButton(text: String, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .heightIn(min = 36.dp)
            .clip(RoundedCornerShape(8.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, fontSize = KamattaTextSize.T13, fontWeight = FontWeight.Bold, color = KamattaColors.OnPrimaryContainer)
        Spacer(Modifier.width(2.dp))
        KamattaIcon(Res.drawable.ic_chevron_right, null, 14.dp, KamattaColors.OnPrimaryContainer)
    }
}

@Composable
private fun QuestionBlock(
    q: EventQuestionDto,
    ui: EventDetailUiState,
    isOrganizerView: Boolean,
    presenter: EventDetailPresenter,
    onPostReply: (Long) -> Unit,
    onDeleteQuestion: (Long) -> Unit,
    onReportQuestion: (Long) -> Unit,
) {
    val replies = q.replies
    val waiting = replies.none { it.isOrganizer }
    // 主催者の画面では、未回答の質問を primary の線で目立たせる(fragment_event_detail_host.xml)
    KamattaCard(
        cornerRadius = 14.dp,
        borderColor = if (isOrganizerView && waiting) KamattaColors.Primary else KamattaColors.Border,
    ) {
        Column(modifier = Modifier.fillMaxWidth().padding(start = 13.dp, top = 13.dp, end = 13.dp, bottom = 7.dp)) {
            MessageLine(
                author = q.authorDisplayName,
                postedAt = q.postedAt,
                body = q.body,
                isOrganizer = false,
                isReply = false,
                canDelete = q.canDelete,
                canReport = !q.isMine,
                onDelete = { onDeleteQuestion(q.questionId) },
                onReport = { onReportQuestion(q.questionId) },
            )
            // sd08-24・126〜127: 回答が 4 件以上なら最初と最新の 1 件だけ出してたたむ
            val expanded = q.questionId in ui.expandedQuestionIds
            val visible = if (!expanded && replies.size >= 4) listOf(replies.first(), replies.last()) else replies
            if (waiting) {
                Text(
                    "主催者の回答を待っています",
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextHint,
                    modifier = Modifier.padding(start = 38.dp, top = 8.dp, bottom = 6.dp),
                )
            }
            if (visible.isNotEmpty()) {
                Column(
                    modifier = Modifier.padding(start = 38.dp, top = 8.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    visible.forEachIndexed { index, r ->
                        MessageLine(
                            author = r.authorDisplayName,
                            postedAt = r.postedAt,
                            body = r.body,
                            isOrganizer = r.isOrganizer,
                            isReply = true,
                            canDelete = r.canDelete,
                            canReport = !r.isMine,
                            onDelete = { onDeleteQuestion(r.questionId) },
                            onReport = { onReportQuestion(r.questionId) },
                        )
                        if (!expanded && replies.size >= 4 && index == 0) {
                            KamattaTextButton(
                                text = "返信をさらに表示（${replies.size - 2}件）",
                                onClick = { presenter.expandReplies(q.questionId) },
                                color = KamattaColors.TextSecondary,
                                fontSize = KamattaTextSize.T12,
                            )
                        }
                    }
                }
            }
            // sd08-21・106: 主催者か質問者は返信できる(中止したら出さない)
            if (q.canReply && ui.canInteract) {
                InputWithSend(
                    value = ui.replyInputs[q.questionId].orEmpty(),
                    onValueChange = { presenter.updateReplyInput(q.questionId, it) },
                    label = "返信を入力",
                    enabled = !ui.isSubmitting,
                    onSend = { onPostReply(q.questionId) },
                    modifier = Modifier.padding(start = 38.dp, top = 6.dp),
                )
            }
            Spacer(Modifier.height(6.dp))
        }
    }
}

/**
 * 質問(30dp の丸・名前 13sp・相対時刻 12sp)と回答(20dp の丸・名前 11sp・主催者は primary_container の地と「主催」)。
 */
@Composable
private fun MessageLine(
    author: String,
    postedAt: String,
    body: String,
    isOrganizer: Boolean,
    isReply: Boolean,
    canDelete: Boolean,
    canReport: Boolean,
    onDelete: () -> Unit,
    onReport: () -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }
    val avatarSize = if (isReply) 20.dp else 30.dp
    val nameSize = if (isReply) KamattaTextSize.T11 else KamattaTextSize.T13
    val timeSize = if (isReply) KamattaTextSize.T11 else KamattaTextSize.T12
    val container = if (isReply) {
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(4.dp))
            .background(if (isOrganizer) KamattaColors.PrimaryContainer else KamattaColors.White)
            .padding(start = if (isOrganizer) 10.dp else 0.dp, top = 8.dp, end = 10.dp, bottom = 8.dp)
    } else {
        Modifier.fillMaxWidth()
    }
    Column(modifier = container) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(
                modifier = Modifier
                    .size(avatarSize)
                    .clip(CircleShape)
                    .background(if (isOrganizer) KamattaColors.Primary else KamattaColors.Avatar),
            )
            Spacer(Modifier.width(if (isReply) 6.dp else 8.dp))
            Text(author, fontSize = nameSize, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            if (isOrganizer) {
                Spacer(Modifier.width(6.dp))
                Text(
                    "主催",
                    fontSize = KamattaTextSize.T10,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.OnPrimaryContainer,
                    modifier = Modifier
                        .clip(RoundedCornerShape(7.dp))
                        .background(KamattaColors.White)
                        .padding(horizontal = 7.dp),
                )
            }
            Spacer(Modifier.width(if (isReply) 6.dp else 8.dp))
            Text(
                formatRelativeTime(postedAt),
                fontSize = timeSize,
                color = KamattaColors.TextSecondary,
                modifier = Modifier.weight(1f),
            )
            // sd08-128・139: 質問・回答の … から削除・通報(自分の投稿には通報を出さない)
            if (canDelete || canReport) {
                Box {
                    Box(
                        modifier = Modifier
                            .size(width = 36.dp, height = 32.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .clickable { menuOpen = true }
                            .semantics { contentDescription = "${author}さんの投稿のメニュー" },
                        contentAlignment = Alignment.Center,
                    ) {
                        KamattaIcon(Res.drawable.ic_more, null, 18.dp, KamattaColors.TextSecondary)
                    }
                    KamattaDropdownMenu(expanded = menuOpen, onDismiss = { menuOpen = false }) {
                        if (canDelete) {
                            KamattaMenuItem("削除", icon = Res.drawable.ic_delete_18, danger = true, onClick = {
                                menuOpen = false
                                onDelete()
                            })
                        }
                        if (canReport) {
                            KamattaMenuItem("通報", icon = Res.drawable.ic_flag, onClick = {
                                menuOpen = false
                                onReport()
                            })
                        }
                    }
                }
            }
        }
        Text(
            body,
            fontSize = KamattaTextSize.T14,
            color = KamattaColors.TextPrimary,
            lineHeight = if (isReply) 22.5.sp else 20.sp,
            modifier = Modifier.padding(start = if (isReply) 0.dp else 38.dp, top = if (isReply) 3.dp else 6.dp),
        )
    }
}

/** 情報の 1 行(見出し 52dp 幅・12sp text_secondary、値 14sp)。 */
@Composable
private fun InfoRow(label: String, value: String) {
    Row(modifier = Modifier.padding(top = 10.dp)) {
        Text(label, fontSize = KamattaTextSize.T12, color = KamattaColors.TextSecondary, modifier = Modifier.width(52.dp))
        Spacer(Modifier.width(8.dp))
        Text(value, fontSize = KamattaTextSize.T14, color = KamattaColors.TextPrimary, modifier = Modifier.weight(1f))
    }
}

/** 区切りの見出し(15sp 太字 + 件数 12sp、右端に [trailing])。 */
@Composable
private fun SectionTitle(title: String, count: String, trailing: @Composable () -> Unit = {}) {
    Row(modifier = Modifier.padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(title, fontSize = KamattaTextSize.T15, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
        if (count.isNotEmpty()) {
            Spacer(Modifier.width(8.dp))
            Text(count, fontSize = KamattaTextSize.T12, color = KamattaColors.TextSecondary)
        }
        Spacer(Modifier.weight(1f))
        trailing()
    }
}

/** 入力欄と丸い送信ボタン(fragment_event_detail_host_reply.xml: 入力欄 高さ 44・送信 44dp の primary の丸に ic_send)。 */
@Composable
private fun InputWithSend(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    enabled: Boolean,
    onSend: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(modifier = modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        KamattaTextField(
            value = value,
            onValueChange = onValueChange,
            placeholder = label,
            minHeight = 44.dp,
            contentDescription = label,
            modifier = Modifier.weight(1f),
        )
        Spacer(Modifier.width(8.dp))
        Box(
            modifier = Modifier
                .size(44.dp)
                .clip(CircleShape)
                .background(if (enabled) KamattaColors.Primary else KamattaColors.Border)
                .clickable(enabled = enabled, onClick = onSend)
                .semantics { contentDescription = "送信" },
            contentAlignment = Alignment.Center,
        ) {
            KamattaIcon(
                Res.drawable.ic_send,
                null,
                20.dp,
                if (enabled) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
            )
        }
    }
}
