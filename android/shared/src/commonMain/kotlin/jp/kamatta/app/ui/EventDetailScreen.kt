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
import androidx.compose.material3.minimumInteractiveComponentSize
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.EventDetailDto
import jp.kamatta.app.data.EventQuestionDto
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_add_14
import jp.kamatta.app.generated.resources.ic_announce
import jp.kamatta.app.generated.resources.ic_cancel
import jp.kamatta.app.generated.resources.ic_cancel_20
import jp.kamatta.app.generated.resources.ic_chevron_right
import jp.kamatta.app.generated.resources.ic_delete
import jp.kamatta.app.generated.resources.ic_delete_18
import jp.kamatta.app.generated.resources.ic_edit_18
import jp.kamatta.app.generated.resources.ic_flag
import jp.kamatta.app.generated.resources.ic_more
import jp.kamatta.app.generated.resources.ic_question_18
import jp.kamatta.app.generated.resources.ic_reply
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
    var confirmCancelParticipation by remember { mutableStateOf(false) }
    var showCancelEventDialog by remember { mutableStateOf(false) }
    var confirmDeleteEvent by remember { mutableStateOf(false) }
    var deleteQuestionId by remember { mutableStateOf<Long?>(null) }
    // sd08-66・88・106: お知らせの投稿・質問する・返信するを押すと、画面下に入力の帯を開く
    var composer by remember { mutableStateOf<EventComposerTarget?>(null) }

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
    if (showCancelEventDialog && ev != null) {
        KamattaDialog(
            title = "イベントを中止しますか？",
            message = cancelEventDialogMessage(ev.participantCount),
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
                Text(
                    "入力した理由は、参加者への通知とイベント詳細に表示されます",
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.padding(top = 12.dp),
                )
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
        // fragment_event_detail.xml: 地なしの戻る + 「イベント詳細」 + 通知ベル(主催者の画面はベルなし)。⋯ はカードの題の行へ
        BackTopBar(
            title = "イベント詳細",
            onBack = onBack,
            backStyle = TopBarButtonStyle.Plain,
            showBell = ev?.isOrganizer != true,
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
            else -> {
                EventDetailBody(
                    ui = ui,
                    ev = ev,
                    presenter = presenter,
                    replyingTo = (composer as? EventComposerTarget.Reply)?.questionId,
                    onJoin = { scope.launch { presenter.join() } },
                    onCancelParticipation = { confirmCancelParticipation = true },
                    onEdit = { onOpenEditor(ev.eventId) },
                    onCancelEvent = { showCancelEventDialog = true },
                    onDeleteEvent = { confirmDeleteEvent = true },
                    onReportEvent = { presenter.reportEvent(onReportEvent) },
                    onOpenComposer = { target ->
                        presenter.dismissMessages()
                        composer = target
                    },
                    onDeleteQuestion = { qid -> deleteQuestionId = qid },
                    onReportQuestion = { qid -> presenter.reportQuestion(qid, onReportQuestion) },
                    onDismissMessages = { presenter.dismissMessages() },
                    modifier = Modifier.weight(1f),
                )
                val target = composer
                if (target != null && ui.canInteract) {
                    val (title, placeholder) = eventComposerTexts(target)
                    val value = when (target) {
                        EventComposerTarget.Announcement -> ui.announcementInput
                        EventComposerTarget.Question -> ui.questionInput
                        is EventComposerTarget.Reply -> ui.replyInputs[target.questionId].orEmpty()
                    }
                    EventComposerBar(
                        title = title,
                        placeholder = placeholder,
                        value = value,
                        onValueChange = { text ->
                            when (target) {
                                EventComposerTarget.Announcement -> presenter.updateAnnouncementInput(text)
                                EventComposerTarget.Question -> presenter.updateQuestionInput(text)
                                is EventComposerTarget.Reply -> presenter.updateReplyInput(target.questionId, text)
                            }
                        },
                        error = ui.validationError ?: ui.errorMessage,
                        sendEnabled = !ui.isSubmitting,
                        onSend = {
                            scope.launch {
                                val sent = when (target) {
                                    EventComposerTarget.Announcement -> presenter.postAnnouncement()
                                    EventComposerTarget.Question -> presenter.postQuestion()
                                    is EventComposerTarget.Reply -> presenter.postReply(target.questionId)
                                }
                                if (sent) composer = null
                            }
                        },
                        onClose = {
                            presenter.dismissMessages()
                            composer = null
                        },
                    )
                }
            }
        }
    }
}

@Composable
private fun EventDetailBody(
    ui: EventDetailUiState,
    ev: EventDetailDto,
    presenter: EventDetailPresenter,
    replyingTo: Long?,
    onJoin: () -> Unit,
    onCancelParticipation: () -> Unit,
    onEdit: () -> Unit,
    onCancelEvent: () -> Unit,
    onDeleteEvent: () -> Unit,
    onReportEvent: () -> Unit,
    onOpenComposer: (EventComposerTarget) -> Unit,
    onDeleteQuestion: (Long) -> Unit,
    onReportQuestion: (Long) -> Unit,
    onDismissMessages: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp)) {
        val message = ui.errorMessage ?: ui.infoMessage
        if (message != null) {
            val dismiss = Modifier.padding(bottom = 12.dp).clickable(onClick = onDismissMessages)
            if (ui.errorMessage != null) ErrorBanner(message, modifier = dismiss) else InfoBanner(message, modifier = dismiss)
        }
        // sd08-16: 中止したことと中止理由(主催者には通知した人数と片付け方も)
        if (ev.isCanceled) {
            CanceledBanner(ev.cancelReason, eventCanceledNotes(ev))
            Spacer(Modifier.height(12.dp))
        }

        EventInfoCard(
            ev = ev,
            onEdit = onEdit,
            onCancelEvent = onCancelEvent,
            onDeleteEvent = onDeleteEvent,
            onReportEvent = onReportEvent,
        )

        // sd08-17〜19: 参加希望・参加中と取り消し・受付終了
        val join = joinSection(ui)
        if (join.primary != JoinPrimary.NONE) {
            Column(modifier = Modifier.fillMaxWidth().padding(top = 12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                when (join.primary) {
                    JoinPrimary.JOIN -> KamattaButton(
                        text = "参加希望",
                        onClick = onJoin,
                        enabled = !ui.isSubmitting,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    JoinPrimary.JOINED -> JoinedIndicator()
                    JoinPrimary.CLOSED -> KamattaButton(
                        text = "受付終了",
                        onClick = {},
                        enabled = false,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    JoinPrimary.NONE -> Unit
                }
                if (join.showNoCapacityNote) {
                    Text(
                        "人数制限はありません。いつでも取り消せます",
                        fontSize = KamattaTextSize.T12,
                        color = KamattaColors.TextSecondary,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                    )
                }
                if (join.showCancelLink) {
                    // sd08-52: 取り消しボタン(fragment_event_detail_joined.xml btn5: 文字だけ・13sp・text_secondary・高さ 36)
                    PlainTextButton(
                        text = "参加を取り消す",
                        onClick = onCancelParticipation,
                        enabled = !ui.isSubmitting,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                }
            }
        }

        // sd08-23・86〜87: お知らせ(最新 1 件。すべて見るで全件)
        SectionTitle(
            title = "お知らせ",
            count = if (ev.announcements.isEmpty()) "" else "${ev.announcements.size}件",
            trailing = {
                if (ev.isOrganizer && ui.canInteract) {
                    // sd08-20・66: 主催者だけお知らせの投稿ボタン(fragment_event_detail_host.xml btn3)
                    PostPillButton(onClick = { onOpenComposer(EventComposerTarget.Announcement) })
                }
            },
        )
        val announcements = if (ui.showAllAnnouncements) ev.announcements else ev.announcements.take(1)
        if (announcements.isEmpty()) {
            EventEmptyBox(
                text = if (ev.isOrganizer && ui.canInteract) "参加者全員にお知らせを送れます" else "お知らせはまだありません",
                padding = 15.dp,
                color = KamattaColors.TextHint,
                modifier = Modifier.padding(top = 12.dp),
            )
        }
        announcements.forEachIndexed { index, a ->
            AnnouncementRow(
                author = a.authorDisplayName,
                postedAt = a.postedAt,
                body = a.body,
                modifier = Modifier.padding(top = if (index == 0) 12.dp else 8.dp),
            )
        }
        if (!ui.showAllAnnouncements && ev.announcements.size > 1) {
            SeeAllButton("すべて見る（${ev.announcements.size}件）", onClick = presenter::showAllAnnouncements)
        }

        SectionTitle(
            title = "質問・やりとり",
            count = "${ev.questions.size}件",
            trailing = {
                if (ev.isOrganizer && ev.unansweredQuestionCount > 0) {
                    EventTitleBadge("未回答 ${ev.unansweredQuestionCount}件", KamattaColors.ErrorContainer to KamattaColors.Error)
                }
            },
        )
        if (!ev.isOrganizer && ui.canInteract) {
            // sd08-22・88: 主催者以外は質問するボタン(fragment_event_detail.xml btn6)
            AskQuestionButton(onClick = { onOpenComposer(EventComposerTarget.Question) })
        }
        if (ev.questions.isEmpty()) {
            EventEmptyBox(
                text = "まだ質問はありません",
                padding = 25.dp,
                color = KamattaColors.TextSecondary,
                modifier = Modifier.padding(top = 12.dp),
            )
        }
        ev.questions.forEach { q ->
            QuestionBlock(
                q = q,
                ui = ui,
                highlighted = (ev.isOrganizer && q.replies.none { it.isOrganizer }) || replyingTo == q.questionId,
                presenter = presenter,
                onReply = { onOpenComposer(EventComposerTarget.Reply(q.questionId, q.authorDisplayName)) },
                onDeleteQuestion = onDeleteQuestion,
                onReportQuestion = onReportQuestion,
                modifier = Modifier.padding(top = 12.dp),
            )
        }
    }
}

/**
 * イベント情報のカード(bg_r16_white_line_border・内側 15)。カバー画像は上端いっぱい(高さ 200)、
 * 題の行に「あなたが主催」/「中止」の札と主催者の ⋯、参加者の行の右に主催者以外の通報の旗。
 */
@Composable
private fun EventInfoCard(
    ev: EventDetailDto,
    onEdit: () -> Unit,
    onCancelEvent: () -> Unit,
    onDeleteEvent: () -> Unit,
    onReportEvent: () -> Unit,
) {
    KamattaCard {
        if (ev.hasCoverImage) {
            KamattaAsyncImage(
                rawUrl = ev.coverImageUrl,
                contentDescription = "${ev.title}のカバー画像",
                modifier = Modifier
                    .fillMaxWidth()
                    .height(200.dp)
                    .background(KamattaColors.SurfaceVariant),
                fallbackText = "カバー画像を読み込めませんでした",
            )
        }
        Column(modifier = Modifier.padding(start = 15.dp, top = if (ev.hasCoverImage) 12.dp else 15.dp, end = 15.dp, bottom = 15.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Row(modifier = Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
                    // 中止したら題を text_secondary の取り消し線にする(fragment_event_detail_host_canceled.xml)
                    Text(
                        ev.title,
                        fontSize = KamattaTextSize.T18,
                        fontWeight = FontWeight.Bold,
                        color = if (ev.isCanceled) KamattaColors.TextSecondary else KamattaColors.TextPrimary,
                        textDecoration = if (ev.isCanceled) TextDecoration.LineThrough else null,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    when {
                        ev.isCanceled -> {
                            Spacer(Modifier.width(8.dp))
                            EventTitleBadge("中止", EventBadgeColors.Canceled)
                        }
                        ev.isOrganizer -> {
                            Spacer(Modifier.width(8.dp))
                            EventTitleBadge("あなたが主催", EventBadgeColors.Host)
                        }
                    }
                }
                if (ev.isOrganizer) {
                    EventMenuButton(ev.isCanceled, onEdit, onCancelEvent, onDeleteEvent)
                }
            }

            val info = eventInfoRows(ev)
            info.rows.forEach { row -> InfoRow(row, info.labelWidthDp.dp) }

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
            Row(modifier = Modifier.padding(top = 10.dp).heightIn(min = 26.dp), verticalAlignment = Alignment.CenterVertically) {
                AvatarStack(ev.participantCount.coerceAtMost(3L).toInt())
                if (ev.participantCount > 0) Spacer(Modifier.width(8.dp))
                Text(
                    eventParticipantText(ev),
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.weight(1f),
                )
                if (!ev.isOrganizer) {
                    // sd08-22・141〜142: 通報画面(sd06)へ遷移する(fragment_event_detail.xml btn3: 40×36 の旗)
                    Box(
                        modifier = Modifier
                            .minimumInteractiveComponentSize()
                            .size(width = 40.dp, height = 36.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .clickable(role = Role.Button, onClick = onReportEvent)
                            .semantics { contentDescription = "このイベントを通報" },
                        contentAlignment = Alignment.Center,
                    ) {
                        KamattaIcon(Res.drawable.ic_flag, null, 18.dp, KamattaColors.TextSecondary)
                    }
                }
            }
        }
    }
}

/** sd08-20: 主催者の ⋯(編集・中止・削除。中止した場合は削除だけ。fragment_event_detail_host.xml btn2: 40×36)。 */
@Composable
private fun EventMenuButton(
    canceled: Boolean,
    onEdit: () -> Unit,
    onCancelEvent: () -> Unit,
    onDeleteEvent: () -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }
    Box {
        Box(
            modifier = Modifier
                .minimumInteractiveComponentSize()
                .size(width = 40.dp, height = 36.dp)
                .clip(RoundedCornerShape(8.dp))
                .clickable(role = Role.Button) { menuOpen = true }
                .semantics { contentDescription = "イベントのメニュー" },
            contentAlignment = Alignment.Center,
        ) {
            KamattaIcon(Res.drawable.ic_more, null, 18.dp, KamattaColors.TextSecondary)
        }
        KamattaDropdownMenu(expanded = menuOpen, onDismiss = { menuOpen = false }) {
            if (!canceled) {
                KamattaMenuItem("編集", icon = Res.drawable.ic_edit_18, onClick = {
                    menuOpen = false
                    onEdit()
                })
                KamattaMenuItem("中止", icon = Res.drawable.ic_cancel, onClick = {
                    menuOpen = false
                    onCancelEvent()
                })
            }
            KamattaMenuItem("削除", icon = Res.drawable.ic_delete_18, danger = true, onClick = {
                menuOpen = false
                onDeleteEvent()
            })
        }
    }
}

/** 中止のお知らせ(fragment_event_detail_host_canceled.xml: error_container の地・c_f5c2bc の線・角丸 16・内側 15)。 */
@Composable
private fun CanceledBanner(reason: String?, notes: List<String>) {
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
        notes.forEach { note ->
            Text(note, fontSize = KamattaTextSize.T12, color = KamattaColors.C7A1C12, modifier = Modifier.padding(top = 8.dp))
        }
    }
}

/** お知らせ 1 件(白地・border の線・角丸 14・内側 13。34dp の丸に ic_announce、投稿者 12sp 太字と相対時刻)。 */
@Composable
private fun AnnouncementRow(author: String, postedAt: String, body: String, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(14.dp)
    Row(
        modifier = modifier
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

/** 「すべて見る（N件）」(13sp 太字 on_primary_container + ic_chevron_right 14dp・高さ 36・上 6)。 */
@Composable
private fun SeeAllButton(text: String, onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .padding(top = 6.dp)
            .heightIn(min = 36.dp)
            .clip(RoundedCornerShape(8.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, fontSize = KamattaTextSize.T13, fontWeight = FontWeight.Bold, color = KamattaColors.OnPrimaryContainer)
        Spacer(Modifier.width(2.dp))
        KamattaIcon(Res.drawable.ic_chevron_right, null, 14.dp, KamattaColors.OnPrimaryContainer)
    }
}

/** お知らせの「投稿」(fragment_event_detail_host.xml btn3: primary_container の地・角丸 18・高さ 36・ic_add_14 + 13sp 太字)。 */
@Composable
private fun PostPillButton(onClick: () -> Unit) {
    Row(
        modifier = Modifier
            .minimumInteractiveComponentSize()
            .heightIn(min = 36.dp)
            .clip(RoundedCornerShape(18.dp))
            .background(KamattaColors.PrimaryContainer)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = "お知らせを投稿" }
            .padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KamattaIcon(Res.drawable.ic_add_14, null, 14.dp, KamattaColors.OnPrimaryContainer)
        Spacer(Modifier.width(4.dp))
        Text("投稿", fontSize = KamattaTextSize.T13, fontWeight = FontWeight.Bold, color = KamattaColors.OnPrimaryContainer)
    }
}

/** 「質問する」(fragment_event_detail.xml btn6: 白地・primary の線・角丸 12・高さ 44・ic_question_18 + 14sp 太字)。 */
@Composable
private fun AskQuestionButton(onClick: () -> Unit) {
    val shape = RoundedCornerShape(12.dp)
    Row(
        modifier = Modifier
            .padding(top = 12.dp)
            .fillMaxWidth()
            .heightIn(min = 44.dp)
            .clip(shape)
            .background(KamattaColors.White)
            .border(1.dp, KamattaColors.Primary, shape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 7.dp, vertical = 2.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KamattaIcon(Res.drawable.ic_question_18, null, 18.dp, KamattaColors.OnPrimaryContainer)
        Spacer(Modifier.width(6.dp))
        Text("質問する", fontSize = KamattaTextSize.T14, fontWeight = FontWeight.Bold, color = KamattaColors.OnPrimaryContainer)
    }
}

/** 文字だけのボタン(「参加を取り消す」: 13sp・text_secondary・高さ 36・左右 8)。 */
@Composable
private fun PlainTextButton(text: String, onClick: () -> Unit, enabled: Boolean, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .minimumInteractiveComponentSize()
            .heightIn(min = 36.dp)
            .clip(RoundedCornerShape(8.dp))
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, fontSize = KamattaTextSize.T13, color = if (enabled) KamattaColors.TextSecondary else KamattaColors.TextHint)
    }
}

@Composable
private fun QuestionBlock(
    q: EventQuestionDto,
    ui: EventDetailUiState,
    highlighted: Boolean,
    presenter: EventDetailPresenter,
    onReply: () -> Unit,
    onDeleteQuestion: (Long) -> Unit,
    onReportQuestion: (Long) -> Unit,
    modifier: Modifier = Modifier,
) {
    val replies = q.replies
    val waiting = replies.none { it.isOrganizer }
    val canReply = q.canReply && ui.canInteract
    val isOrganizerView = ui.event?.isOrganizer == true
    // 主催者の画面の未回答の質問と、返信を入力中の質問は primary の線(fragment_event_detail_host.xml・_host_reply.xml)
    KamattaCard(
        modifier = modifier,
        cornerRadius = 14.dp,
        borderColor = if (highlighted) KamattaColors.Primary else KamattaColors.Border,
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
            if (waiting && !isOrganizerView) {
                Text(
                    "主催者の回答を待っています",
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextHint,
                    modifier = Modifier.padding(start = 38.dp, top = 8.dp, bottom = 8.dp),
                )
            }
            if (visible.isNotEmpty()) {
                Column(modifier = Modifier.padding(start = 38.dp, top = 8.dp)) {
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
                            modifier = Modifier.padding(top = if (index == 0) 0.dp else 6.dp),
                        )
                        if (!expanded && replies.size >= 4 && index == 0) {
                            // 「返信をさらに表示（N件）」(12sp 太字 text_secondary・高さ 32)
                            Box(
                                modifier = Modifier
                                    .padding(top = 6.dp)
                                    .heightIn(min = 32.dp)
                                    .clip(RoundedCornerShape(8.dp))
                                    .clickable(role = Role.Button) { presenter.expandReplies(q.questionId) },
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    "返信をさらに表示（${replies.size - 2}件）",
                                    fontSize = KamattaTextSize.T12,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.TextSecondary,
                                )
                            }
                        }
                    }
                }
            }
            if (canReply) {
                // sd08-21・106: 主催者か質問者は返信するを押すと入力の帯が開く(中止したら出さない)
                Row(
                    modifier = Modifier
                        .padding(start = 38.dp, top = 6.dp)
                        .heightIn(min = 36.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .clickable(role = Role.Button, onClick = onReply)
                        .semantics { contentDescription = "${q.authorDisplayName}さんの質問に返信する" },
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    KamattaIcon(Res.drawable.ic_reply, null, 16.dp, KamattaColors.OnPrimaryContainer)
                    Spacer(Modifier.width(4.dp))
                    Text("返信する", fontSize = KamattaTextSize.T13, fontWeight = FontWeight.Bold, color = KamattaColors.OnPrimaryContainer)
                }
            } else if (visible.isNotEmpty()) {
                Spacer(Modifier.height(12.dp))
            }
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
    modifier: Modifier = Modifier,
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
    Column(modifier = modifier.then(container)) {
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
                            .clickable(role = Role.Button) { menuOpen = true }
                            .semantics {
                                contentDescription = if (isReply) "${author}さんの返信のメニュー" else "${author}さんの質問のメニュー"
                            },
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

/** 情報の 1 行(見出し 36 / 52dp 幅・12sp text_secondary、値 14sp、右に「締切済み」の札)。 */
@Composable
private fun InfoRow(row: EventInfoRow, labelWidth: Dp) {
    Row(modifier = Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(row.label, fontSize = KamattaTextSize.T12, color = KamattaColors.TextSecondary, modifier = Modifier.width(labelWidth))
        Spacer(Modifier.width(8.dp))
        Row(modifier = Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
            Text(row.value, fontSize = KamattaTextSize.T14, color = KamattaColors.TextPrimary, modifier = Modifier.weight(1f, fill = false))
            row.badge?.let {
                Spacer(Modifier.width(6.dp))
                // fragment_event_detail_closed.xml「締切済み」(bg_r7_surface_variant・11sp 太字・左右 8)
                Text(
                    it,
                    fontSize = KamattaTextSize.T11,
                    fontWeight = FontWeight.Bold,
                    color = EventBadgeColors.Closed.second,
                    modifier = Modifier
                        .clip(RoundedCornerShape(7.dp))
                        .background(EventBadgeColors.Closed.first)
                        .padding(horizontal = 8.dp, vertical = 1.dp),
                )
            }
        }
    }
}

/** 区切りの見出し(上 18・15sp 太字 + 件数 12sp、右端に [trailing])。 */
@Composable
private fun SectionTitle(title: String, count: String, trailing: @Composable () -> Unit = {}) {
    Row(modifier = Modifier.fillMaxWidth().padding(top = 18.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(title, fontSize = KamattaTextSize.T15, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
        if (count.isNotEmpty()) {
            Spacer(Modifier.width(8.dp))
            Text(count, fontSize = KamattaTextSize.T12, color = KamattaColors.TextSecondary)
        }
        Spacer(Modifier.weight(1f))
        trailing()
    }
}
