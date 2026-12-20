package jp.kamatta.app.ui

// sd18 DMトーク画面の Presenter(新着取得は ADR-0092 の 5 秒ポーリング、過去取得は ADR-0100 の before_id ページング)。
import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.DmApi
import jp.kamatta.app.data.DmMessageItem
import jp.kamatta.app.data.DmPartner
import jp.kamatta.app.data.SendDmMediaInput
import jp.kamatta.app.data.SendDmRequest
import jp.kamatta.app.data.UploadFileSpec
import jp.kamatta.app.data.UploadUrlsRequest
import jp.kamatta.app.platform.MediaPickResult
import jp.kamatta.app.platform.MediaPicker
import jp.kamatta.app.platform.PickedMedia
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.codePointLength
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** ADR-0092: DM トーク画面を開いている間の新着メッセージ取得間隔(5 秒)。 */
const val DM_POLL_INTERVAL_MS: Long = 5_000L

/** 添付のみの DM で署名失敗により添付が空になったときの吹き出し代替文言。 */
internal const val DM_MEDIA_UNAVAILABLE_TEXT: String = "画像を読み込めませんでした"

/**
 * 吹き出し内に本文も表示可能な添付も残っていない場合(署名失敗で添付が外れた場合)に
 * 代替文言を返す。本文または添付が 1 件以上あれば null。
 */
internal fun dmEmptyBubbleFallbackText(message: DmMessageItem): String? =
    if (message.body.isNullOrBlank() && message.media.isEmpty()) DM_MEDIA_UNAVAILABLE_TEXT else null

/**
 * suspend の API 呼び出しを `Result` に包む。`runCatching` と違い、コルーチンの取り消し
 * (`CancellationException`)は失敗として扱わずに投げ直す(取り消しをエラー表示にしないため)。
 */
private inline fun <T> runApiCatching(block: () -> T): Result<T> =
    try {
        Result.success(block())
    } catch (e: CancellationException) {
        throw e
    } catch (e: Throwable) {
        Result.failure(e)
    }

private const val MAX_DM_BODY_CODE_POINTS = 300
private const val MAX_DM_PHOTOS = 4

data class DmChatUiState(
    val roomId: Long? = null,
    val partner: DmPartner? = null,
    val messages: List<DmMessageItem> = emptyList(),
    val hasMoreOlder: Boolean = false,
    val isLoadingOlder: Boolean = false,
    val messageInput: String = "",
    val attachedMedia: List<PickedMedia> = emptyList(),
    val isLoading: Boolean = true,
    val isSending: Boolean = false,
    val validationError: String? = null,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
) {
    val canSendToPartner: Boolean
        get() = partner?.canSend ?: true

    val hasPhotos: Boolean
        get() = attachedMedia.any { !it.isVideo }

    val hasVideo: Boolean
        get() = attachedMedia.any { it.isVideo }

    fun bodyCodePointCount(): Int = messageInput.trim().codePointLength()
}

/** sd18 DMトーク画面の Presenter。 */
class DmChatPresenter(
    private val initialRoomId: Long?,
    private val initialPartnerUserId: Long?,
    private val api: DmApi,
    private val tokenStorage: TokenStorage,
    private val mediaPicker: MediaPicker,
) {
    private val _state = MutableStateFlow(DmChatUiState(roomId = initialRoomId))
    val state: StateFlow<DmChatUiState> = _state.asStateFlow()

    /**
     * ポーリングの after_id(ADR-0092)。メッセージ一覧の取得(`listMessages`)の応答でだけ進める。
     * 自分の送信の応答は表示に足すだけで、ここは動かさない(動かすと、送信より前に届いた相手の新着を飛ばしてしまう)。
     */
    private var pollCursor: Long? = null

    /** 初回のメッセージ一覧取得が完了したか。完了後は空ルームでも after_id=0 で差分取得し相手アイコンを再署名させない。 */
    private var initialLoaded: Boolean = false

    private fun advanceCursor(messages: List<DmMessageItem>) {
        val maxId = messages.maxOfOrNull { it.messageId } ?: return
        pollCursor = maxOf(pollCursor ?: maxId, maxId)
    }

    private fun mergeById(current: List<DmMessageItem>, incoming: List<DmMessageItem>): List<DmMessageItem> {
        val existingIds = current.mapTo(HashSet()) { it.messageId }
        return (current + incoming.filterNot { it.messageId in existingIds }).sortedBy { it.messageId }
    }

    /**
     * ポーリング(`after_id`)・過去取得(`before_id`)応答の相手情報を反映する(ADR-0092・ADR-0100)。
     * - 相手が退会済み・送信不可になった場合はアイコンを消す(product-specs/投稿とDM.md)。
     * - 同じ有効な相手なら前の `iconUrl` を保ち、差分取得でアイコンが消えたり再取得されたりしないようにする。
     */
    private fun mergeIncrementalPartner(current: DmPartner?, incoming: DmPartner): DmPartner {
        if (incoming.isDeleted || !incoming.canSend) {
            return incoming.copy(iconUrl = null)
        }
        if (current != null && current.userId == incoming.userId && current.iconUrl != null) {
            return incoming.copy(iconUrl = current.iconUrl)
        }
        return incoming
    }

    /** sd18-1〜12: ルームを開き(未作成なら作成し)、最新メッセージ一覧を取得して既読にする。 */
    suspend fun loadInitial() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, isLoadingOlder = false, errorMessage = null) }

        val resolvedRoomId = _state.value.roomId ?: run {
            val partnerId = initialPartnerUserId
            if (partnerId == null) {
                _state.update {
                    it.copy(isLoading = false, errorMessage = "ルームまたは相手が指定されていません")
                }
                return
            }
            val opened = runApiCatching { api.openRoom(token, partnerId) }.getOrElse { err ->
                handleFailure(err)
                return
            }
            _state.update { it.copy(roomId = opened.roomId, partner = opened.partner) }
            opened.roomId
        }

        runApiCatching { api.listMessages(token, resolvedRoomId) }.fold(
            onSuccess = { res ->
                initialLoaded = true
                advanceCursor(res.messages)
                _state.update {
                    it.copy(
                        isLoading = false,
                        isLoadingOlder = false,
                        roomId = res.roomId,
                        partner = res.partner,
                        messages = res.messages,
                        hasMoreOlder = res.hasMore,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /**
     * ADR-0100: 現在保持している最古メッセージより古いページを `before_id` で取得して先頭へ追加する。
     * - 戻り値は、それまで先頭だったメッセージより前に新しく追加された件数。
     * - `pollCursor` は動かさない(ポーリングの新着取得と独立させ、重複は `mergeById` で消す)。
     * - 相手アイコンは backend が再署名しないため、同じ有効な相手の既存 `iconUrl` を保持する。
     */
    suspend fun loadOlderMessages(): Int {
        val current = _state.value
        val roomId = current.roomId ?: return 0
        if (current.isLoading || current.isLoadingOlder || !current.hasMoreOlder || current.sessionExpired) {
            return 0
        }
        val oldestId = current.messages.firstOrNull()?.messageId ?: return 0
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return 0
        }

        _state.update { it.copy(isLoadingOlder = true, errorMessage = null) }

        val result = try {
            runApiCatching { api.listMessages(token, roomId, beforeId = oldestId) }
        } catch (e: CancellationException) {
            // 画面を離れるなどで取り消されたときは、エラーにせず読み込み中だけ戻す
            _state.update { it.copy(isLoadingOlder = false) }
            throw e
        }
        return result.fold(
            onSuccess = { res ->
                var prependedCount = 0
                _state.update { s ->
                    val oldFirstId = s.messages.firstOrNull()?.messageId
                    val merged = mergeById(s.messages, res.messages)
                    prependedCount = if (oldFirstId == null) {
                        merged.size
                    } else {
                        merged.indexOfFirst { it.messageId == oldFirstId }.coerceAtLeast(0)
                    }
                    s.copy(
                        isLoadingOlder = false,
                        partner = mergeIncrementalPartner(s.partner, res.partner),
                        messages = merged,
                        hasMoreOlder = res.hasMore && res.messages.isNotEmpty(),
                        errorMessage = null,
                    )
                }
                prependedCount
            },
            onFailure = { err ->
                if (err is ApiException && err.statusCode == 401) {
                    expireSession()
                } else {
                    _state.update {
                        it.copy(
                            isLoadingOlder = false,
                            errorMessage = err.message ?: "過去のメッセージの取得に失敗しました",
                        )
                    }
                }
                0
            },
        )
    }

    /** ADR-0092: 最後に受け取ったメッセージ ID より新しいメッセージをポーリングで取得する。 */
    suspend fun pollNewMessages() {
        val roomId = _state.value.roomId ?: return
        if (_state.value.isLoading || _state.value.sessionExpired) return
        val token = tokenStorage.load() ?: return expireSession()
        // 初回取得済みなら空ルームでも after_id=0 で差分取得し、相手アイコンを 5 秒ごとに再署名させない
        val cursor = if (initialLoaded) (pollCursor ?: 0L) else null

        runApiCatching { api.listMessages(token, roomId, afterId = cursor) }.fold(
            onSuccess = { res ->
                initialLoaded = true
                advanceCursor(res.messages)
                _state.update { s ->
                    // 自分の送信や過去取得で表示済みのものは重ねず、メッセージ ID の昇順にそろえる
                    s.copy(
                        partner = mergeIncrementalPartner(s.partner, res.partner),
                        messages = mergeById(s.messages, res.messages),
                        hasMoreOlder = if (cursor == null) res.hasMore else s.hasMoreOlder,
                    )
                }
            },
            onFailure = { err ->
                if (err is ApiException && err.statusCode == 401) {
                    expireSession()
                }
            },
        )
    }

    fun updateMessageInput(value: String) {
        _state.update { it.copy(messageInput = value, validationError = null) }
    }

    /** sd18-13〜14: 写真を最大 4 枚まで選択する(動画とは同時添付不可: product-specs/投稿とDM.md)。 */
    suspend fun pickPhotos() {
        val current = _state.value
        if (current.hasVideo) {
            _state.update { it.copy(validationError = "写真と動画は一緒に添付できません") }
            return
        }
        val remaining = MAX_DM_PHOTOS - current.attachedMedia.size
        if (remaining <= 0) {
            _state.update { it.copy(validationError = "写真は最大 4 枚まで添付できます") }
            return
        }
        when (val result = mediaPicker.pickPhotos(remaining)) {
            is MediaPickResult.Success -> {
                _state.update {
                    it.copy(
                        attachedMedia = (it.attachedMedia + result.items).take(MAX_DM_PHOTOS),
                        validationError = null,
                    )
                }
            }
            MediaPickResult.Cancelled -> Unit
            is MediaPickResult.Error -> {
                _state.update { it.copy(errorMessage = result.message) }
            }
        }
    }

    /** sd18-13〜14: 動画を 1 本選択する(写真とは同時添付不可)。 */
    suspend fun pickVideo() {
        val current = _state.value
        if (current.hasPhotos) {
            _state.update { it.copy(validationError = "写真と動画は一緒に添付できません") }
            return
        }
        if (current.hasVideo) {
            _state.update { it.copy(validationError = "動画は 1 本まで添付できます") }
            return
        }
        when (val result = mediaPicker.pickVideo()) {
            is MediaPickResult.Success -> {
                val first = result.items.firstOrNull() ?: return
                _state.update { it.copy(attachedMedia = listOf(first), validationError = null) }
            }
            MediaPickResult.Cancelled -> Unit
            is MediaPickResult.Error -> {
                _state.update { it.copy(errorMessage = result.message) }
            }
        }
    }

    fun removeAttachment(index: Int) {
        _state.update { s ->
            s.copy(
                attachedMedia = s.attachedMedia.filterIndexed { i, _ -> i != index },
                validationError = null,
            )
        }
    }

    /** sd18-15〜31: メッセージを送信する(添付があれば一時アップロード URL 発行 → PUT → 送信)。 */
    suspend fun sendMessage(): Boolean {
        val current = _state.value
        val roomId = current.roomId ?: return false
        if (!current.canSendToPartner) {
            _state.update { it.copy(validationError = "この相手にはメッセージを送信できません") }
            return false
        }
        val trimmedBody = current.messageInput.trim().takeIf { it.isNotEmpty() }
        if (trimmedBody == null && current.attachedMedia.isEmpty()) {
            // sd18-31: メッセージも画像もない場合
            _state.update {
                it.copy(validationError = "メッセージ本文か写真・動画を入力してください")
            }
            return false
        }
        if (trimmedBody != null && trimmedBody.codePointLength() > MAX_DM_BODY_CODE_POINTS) {
            _state.update {
                it.copy(validationError = "メッセージは $MAX_DM_BODY_CODE_POINTS 文字以内で入力してください")
            }
            return false
        }

        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return false
        }

        _state.update { it.copy(isSending = true, validationError = null, errorMessage = null) }

        return try {
            sendWithMedia(token, roomId, trimmedBody, current)
        } catch (e: CancellationException) {
            // 画面を離れるなどで取り消されたときは、エラーにせず送信中だけ戻す(Presenter は App で保持される)
            _state.update { it.copy(isSending = false) }
            throw e
        }
    }

    /** `sendMessage` の通信部分(添付のアップロードと送信)。失敗は `handleFailure` で表示に反映する。 */
    private suspend fun sendWithMedia(
        token: String,
        roomId: Long,
        trimmedBody: String?,
        current: DmChatUiState,
    ): Boolean {
        val mediaInput = if (current.attachedMedia.isNotEmpty()) {
            val fileKind = if (current.hasVideo) "video" else "photo"
            val specs = current.attachedMedia.map {
                UploadFileSpec(contentType = it.contentType, sizeBytes = it.bytes.size.toLong())
            }
            val issued = runApiCatching {
                api.issueUploadUrls(token, UploadUrlsRequest(fileKind = fileKind, files = specs))
            }.getOrElse { err ->
                handleFailure(err)
                return false
            }
            if (issued.uploads.size != current.attachedMedia.size) {
                _state.update {
                    it.copy(isSending = false, errorMessage = "アップロード先の件数が一致しません")
                }
                return false
            }
            for ((picked, upload) in current.attachedMedia.zip(issued.uploads)) {
                runApiCatching {
                    api.uploadBinary(upload.uploadUrl, upload.contentType, picked.bytes)
                }.getOrElse { err ->
                    handleFailure(err)
                    return false
                }
            }
            SendDmMediaInput(
                fileKind = fileKind,
                storagePaths = issued.uploads.map { it.storagePath },
            )
        } else {
            null
        }

        return runApiCatching {
            api.sendMessage(token, roomId, SendDmRequest(body = trimmedBody, media = mediaInput))
        }.fold(
            onSuccess = { sent ->
                // 表示に足すだけ。pollCursor は進めない(相手の新着を取りこぼさないため)
                _state.update { s ->
                    s.copy(
                        isSending = false,
                        messageInput = "",
                        attachedMedia = emptyList(),
                        messages = mergeById(s.messages, listOf(sent)),
                        validationError = null,
                        errorMessage = null,
                    )
                }
                true
            },
            onFailure = { err ->
                handleFailure(err)
                false
            },
        )
    }

    /** product-specs/通報.md: 相手のメッセージのメニューから通報画面(sd06)へ移る。 */
    fun reportMessage(message: DmMessageItem, onReportMessage: (Long) -> Unit) {
        if (!message.isMine) {
            onReportMessage(message.messageId)
        }
    }

    private fun handleFailure(err: Throwable) {
        if (err is ApiException && err.statusCode == 401) {
            expireSession()
            return
        }
        _state.update {
            it.copy(
                isLoading = false,
                isSending = false,
                errorMessage = err.message ?: "DM の通信に失敗しました",
            )
        }
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update {
            it.copy(isLoading = false, isLoadingOlder = false, isSending = false, sessionExpired = true)
        }
    }
}
