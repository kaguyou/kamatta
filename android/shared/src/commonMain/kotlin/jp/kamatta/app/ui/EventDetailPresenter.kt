package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.EventApi
import jp.kamatta.app.data.EventDetailDto
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.codePointLength
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** お知らせ・質問・返信の本文の上限(backend の domain/event.rs の MAX_*_BODY_CHARS と同じ。画面でも先に確かめる)。 */
const val EVENT_TEXT_MAX_LENGTH = 300

data class EventDetailUiState(
    val event: EventDetailDto? = null,
    val isLoading: Boolean = true,
    val isSubmitting: Boolean = false,
    val notFound: Boolean = false,
    val eventDeleted: Boolean = false,
    val announcementInput: String = "",
    val questionInput: String = "",
    val replyInputs: Map<Long, String> = emptyMap(),
    val cancelReasonInput: String = "",
    val showAllAnnouncements: Boolean = false,
    val expandedQuestionIds: Set<Long> = emptySet(),
    val validationError: String? = null,
    val errorMessage: String? = null,
    val infoMessage: String? = null,
    val sessionExpired: Boolean = false,
) {
    /** sd08-16: 中止していたら、参加希望・取り消し・投稿系のボタンを出さない。 */
    val canInteract: Boolean get() = event != null && !event.isCanceled

    /** sd08-17〜19: 参加ボタンの出し分け。 */
    val joinButton: JoinButtonState
        get() {
            val ev = event ?: return JoinButtonState.HIDDEN
            return when {
                ev.isCanceled -> JoinButtonState.HIDDEN
                ev.isParticipating -> JoinButtonState.CANCEL
                ev.isEntryClosed -> JoinButtonState.CLOSED
                else -> JoinButtonState.JOIN
            }
        }
}

enum class JoinButtonState { HIDDEN, JOIN, CANCEL, CLOSED }

/** sd08 イベント詳細画面・sd40 イベントの削除(主催者の … から)の Presenter。 */
class EventDetailPresenter(
    private val eventId: Long,
    private val api: EventApi,
    private val tokenStorage: TokenStorage,
) {
    private val _state = MutableStateFlow(EventDetailUiState())
    val state: StateFlow<EventDetailUiState> = _state.asStateFlow()

    /** sd08-1〜25: イベント詳細を取得する。範囲外・削除済みは notFound = true(sd08-15)。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true) }
        runCatching { api.getEventDetail(token, eventId) }.fold(
            onSuccess = { ev -> _state.update { it.copy(isLoading = false, event = ev, notFound = false) } },
            onFailure = { e ->
                if (e is ApiException && e.statusCode == 404) {
                    _state.update { it.copy(isLoading = false, event = null, notFound = true) }
                } else {
                    handleFailure(e)
                }
            },
        )
    }

    /** sd08-26〜51: 参加希望ボタンを押す。 */
    suspend fun join() {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update { it.copy(isSubmitting = true, errorMessage = null, infoMessage = null) }
        runCatching { api.joinEvent(token, eventId) }.fold(
            onSuccess = { res ->
                // sd08-48: 取り消しボタンに切り替え、参加人数を更新する
                _state.update { s ->
                    s.copy(
                        isSubmitting = false,
                        event = s.event?.copy(
                            myParticipationStatus = "participating",
                            participantCount = res.participantCount,
                            remainingCapacity = res.remainingCapacity,
                        ),
                        infoMessage = if (res.alreadyJoined) "すでに参加しています" else "参加しました",
                    )
                }
            },
            onFailure = { e ->
                if (e is ApiException && (e.statusCode == 404 || e.statusCode == 409)) {
                    // sd08-49〜51: 参加できない理由(見つからない・中止・受付終了・定員)を出して読み直す
                    _state.update { it.copy(isSubmitting = false, errorMessage = e.message) }
                    reloadKeepingMessage()
                } else {
                    handleFailure(e)
                }
            },
        )
    }

    /** sd08-52〜65: 取り消すを押す(確認は画面が出す)。 */
    suspend fun cancelParticipation() {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update { it.copy(isSubmitting = true, errorMessage = null, infoMessage = null) }
        runCatching { api.cancelParticipation(token, eventId) }.fold(
            onSuccess = { res ->
                // sd08-65: 参加希望ボタンに戻し、参加人数を更新する
                _state.update { s ->
                    s.copy(
                        isSubmitting = false,
                        event = s.event?.copy(
                            myParticipationStatus = if (res.canceled) "canceled" else s.event.myParticipationStatus,
                            participantCount = res.participantCount,
                            remainingCapacity = res.remainingCapacity,
                        ),
                    )
                }
            },
            onFailure = { e -> handleConflictOrFailure(e) },
        )
    }

    fun updateAnnouncementInput(value: String) {
        _state.update { it.copy(announcementInput = value, validationError = null) }
    }

    fun updateQuestionInput(value: String) {
        _state.update { it.copy(questionInput = value, validationError = null) }
    }

    fun updateReplyInput(questionId: Long, value: String) {
        _state.update { it.copy(replyInputs = it.replyInputs + (questionId to value), validationError = null) }
    }

    fun updateCancelReasonInput(value: String) {
        _state.update { it.copy(cancelReasonInput = value, validationError = null) }
    }

    /** sd08-66〜85: 主催者がお知らせを投稿する。成功時 true。 */
    suspend fun postAnnouncement(): Boolean {
        val body = checkedBody(_state.value.announcementInput) ?: return false
        val token = tokenStorage.load() ?: return expireSessionFalse()
        _state.update { it.copy(isSubmitting = true, errorMessage = null) }
        return runCatching { api.createAnnouncement(token, eventId, body) }.fold(
            onSuccess = { created ->
                // sd08-83: お知らせ欄の先頭に追加して表示する
                _state.update { s ->
                    s.copy(
                        isSubmitting = false,
                        announcementInput = "",
                        event = s.event?.copy(announcements = listOf(created) + s.event.announcements),
                    )
                }
                true
            },
            onFailure = { e ->
                handleConflictOrFailure(e)
                false
            },
        )
    }

    /** sd08-88〜105: 主催者以外が質問する。成功時 true。 */
    suspend fun postQuestion(): Boolean {
        val body = checkedBody(_state.value.questionInput) ?: return false
        val token = tokenStorage.load() ?: return expireSessionFalse()
        _state.update { it.copy(isSubmitting = true, errorMessage = null) }
        return runCatching { api.createQuestion(token, eventId, body) }.fold(
            onSuccess = { created ->
                // sd08-102: 質問・やりとりの先頭に追加して表示する
                _state.update { s ->
                    s.copy(
                        isSubmitting = false,
                        questionInput = "",
                        event = s.event?.copy(
                            questions = listOf(created) + s.event.questions,
                            unansweredQuestionCount = s.event.unansweredQuestionCount + 1,
                        ),
                    )
                }
                true
            },
            onFailure = { e ->
                handleConflictOrFailure(e)
                false
            },
        )
    }

    /** sd08-106〜125: 主催者か質問者が返信する。成功時 true。 */
    suspend fun postReply(questionId: Long): Boolean {
        val body = checkedBody(_state.value.replyInputs[questionId].orEmpty()) ?: return false
        val token = tokenStorage.load() ?: return expireSessionFalse()
        _state.update { it.copy(isSubmitting = true, errorMessage = null) }
        return runCatching { api.createQuestionReply(token, eventId, questionId, body) }.fold(
            onSuccess = { created ->
                // sd08-123: 質問の下の最後に返信を追加して表示する
                _state.update { s ->
                    val ev = s.event
                    val wasUnanswered = ev?.questions?.firstOrNull { it.questionId == questionId }
                        ?.replies?.none { it.isOrganizer } == true
                    s.copy(
                        isSubmitting = false,
                        replyInputs = s.replyInputs - questionId,
                        event = ev?.copy(
                            questions = ev.questions.map { q ->
                                if (q.questionId == questionId) q.copy(replies = q.replies + created) else q
                            },
                            unansweredQuestionCount = if (created.isOrganizer && wasUnanswered) {
                                (ev.unansweredQuestionCount - 1).coerceAtLeast(0)
                            } else {
                                ev.unansweredQuestionCount
                            },
                        ),
                    )
                }
                true
            },
            onFailure = { e ->
                handleConflictOrFailure(e)
                false
            },
        )
    }

    /** sd08-128〜138: 質問・回答を削除する(確認は画面が出す)。 */
    suspend fun deleteQuestion(questionId: Long) {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { api.deleteQuestion(token, eventId, questionId) }.fold(
            onSuccess = {
                // sd08-138: 画面から質問・回答を消す(質問なら配下の回答ごと)
                _state.update { s ->
                    val ev = s.event ?: return@update s
                    s.copy(
                        event = ev.copy(
                            questions = ev.questions
                                .filterNot { it.questionId == questionId }
                                .map { q -> q.copy(replies = q.replies.filterNot { it.questionId == questionId }) },
                        ),
                    )
                }
            },
            onFailure = { e -> handleConflictOrFailure(e) },
        )
    }

    /** sd08-86〜87: お知らせのすべて見るを押す。 */
    fun showAllAnnouncements() {
        _state.update { it.copy(showAllAnnouncements = true) }
    }

    /** sd08-126〜127: 返信をさらに表示を押す。 */
    fun expandReplies(questionId: Long) {
        _state.update { it.copy(expandedQuestionIds = it.expandedQuestionIds + questionId) }
    }

    /** sd08-145〜164: 中止理由を入力して中止するを押す。成功時 true。 */
    suspend fun cancelEvent(): Boolean {
        val reason = _state.value.cancelReasonInput.trim()
        if (reason.isEmpty()) {
            // sd08-164: 中止理由の入力が必要であることを表示する
            _state.update { it.copy(validationError = "中止理由を入力してください") }
            return false
        }
        val token = tokenStorage.load() ?: return expireSessionFalse()
        _state.update { it.copy(isSubmitting = true, errorMessage = null) }
        return runCatching { api.cancelEvent(token, eventId, reason) }.fold(
            onSuccess = { ev ->
                // sd08-162: 上に中止したことと理由を出し、ボタンを消す
                _state.update { it.copy(isSubmitting = false, event = ev, cancelReasonInput = "") }
                true
            },
            onFailure = { e ->
                // sd08-163: 中止できないことを表示する
                handleConflictOrFailure(e)
                false
            },
        )
    }

    /** sd40-1〜40: 主催者が … から削除する(確認は画面が出す)。成功で eventDeleted = true。 */
    suspend fun deleteEvent() {
        val token = tokenStorage.load() ?: return expireSession()
        _state.update { it.copy(isSubmitting = true, errorMessage = null) }
        runCatching { api.deleteEvent(token, eventId) }.fold(
            onSuccess = { _state.update { it.copy(isSubmitting = false, eventDeleted = true) } },
            onFailure = { e -> handleConflictOrFailure(e) },
        )
    }

    fun dismissMessages() {
        _state.update { it.copy(errorMessage = null, infoMessage = null, validationError = null) }
    }

    /** 本文が空なら送信しない(sd08-85・105・125)。上限超えも先に止める。 */
    private fun checkedBody(raw: String): String? {
        val body = raw.trim()
        val error = when {
            body.isEmpty() -> "本文を入力してください"
            body.codePointLength() > EVENT_TEXT_MAX_LENGTH -> "本文は ${EVENT_TEXT_MAX_LENGTH} 文字以内で入力してください"
            else -> null
        }
        if (error != null) {
            _state.update { it.copy(validationError = error) }
            return null
        }
        return body
    }

    /** sd08-141〜142: 主催者以外がこのイベントを通報する(sd06)。 */
    fun reportEvent(onOpenReportEvent: (Long) -> Unit) {
        val ev = _state.value.event ?: return
        if (!ev.isOrganizer) {
            onOpenReportEvent(ev.eventId)
        }
    }

    /** sd08-139〜140: 自分以外の質問・回答を通報する(sd06)。 */
    fun reportQuestion(questionId: Long, onOpenReportQuestion: (Long) -> Unit) {
        val ev = _state.value.event ?: return
        val root = ev.questions.firstOrNull { it.questionId == questionId }
        if (root != null) {
            if (!root.isMine) {
                onOpenReportQuestion(questionId)
            }
            return
        }
        val reply = ev.questions.asSequence().flatMap { it.replies.asSequence() }
            .firstOrNull { it.questionId == questionId }
        if (reply != null && !reply.isMine) {
            onOpenReportQuestion(questionId)
        }
    }

    private suspend fun reloadKeepingMessage() {
        val message = _state.value.errorMessage
        load()
        if (message != null) _state.update { it.copy(errorMessage = message) }
    }

    /** 403・409(主催者でない・中止済みなど)はサーバーの理由を出して読み直す。404 は見つからない扱い。 */
    private suspend fun handleConflictOrFailure(e: Throwable) {
        when {
            e is ApiException && e.statusCode == 404 -> {
                _state.update { it.copy(isSubmitting = false, event = null, notFound = true) }
            }
            e is ApiException && (e.statusCode == 403 || e.statusCode == 409 || e.statusCode == 400) -> {
                _state.update { it.copy(isSubmitting = false, errorMessage = e.message) }
                reloadKeepingMessage()
            }
            else -> handleFailure(e)
        }
    }

    private fun expireSessionFalse(): Boolean {
        expireSession()
        return false
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update { it.copy(isLoading = false, isSubmitting = false, sessionExpired = true) }
    }

    private fun handleFailure(e: Throwable) {
        if (e is ApiException && e.statusCode == 401) {
            expireSession()
        } else {
            _state.update {
                it.copy(
                    isLoading = false,
                    isSubmitting = false,
                    errorMessage = "通信エラーが発生しました: ${e.message ?: "不明なエラー"}",
                )
            }
        }
    }
}
