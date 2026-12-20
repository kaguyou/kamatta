package jp.kamatta.app.ui

// sd18 DMトーク画面の Presenter(新着取得は ADR-0092 の 5 秒ポーリング)。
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

private const val MAX_DM_BODY_CODE_POINTS = 300
private const val MAX_DM_PHOTOS = 4

data class DmChatUiState(
    val roomId: Long? = null,
    val partner: DmPartner? = null,
    val messages: List<DmMessageItem> = emptyList(),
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

    fun bodyCodePointCount(): Int = countUnicodeCodePoints(messageInput.trim())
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
     * ポーリング応答の相手情報を反映する。
     * - 相手が退会済み・送信不可になった場合はアイコンを消す(product-specs/投稿とDM.md)。
     * - 同じ有効な相手なら前の `iconUrl` を保ち、5 秒ごとのポーリングでアイコンが再取得・ちらつきしないようにする。
     */
    private fun mergePolledPartner(current: DmPartner?, incoming: DmPartner): DmPartner {
        if (incoming.isDeleted || !incoming.canSend) {
            return incoming.copy(iconUrl = null)
        }
        if (current != null && current.userId == incoming.userId && current.iconUrl != null) {
            return incoming.copy(iconUrl = current.iconUrl)
        }
        return incoming
    }

    /** sd18-1〜12: ルームを開き(未作成なら作成し)、メッセージ一覧を取得して既読にする。 */
    suspend fun loadInitial() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, errorMessage = null) }

        val resolvedRoomId = _state.value.roomId ?: run {
            val partnerId = initialPartnerUserId
            if (partnerId == null) {
                _state.update {
                    it.copy(isLoading = false, errorMessage = "ルームまたは相手が指定されていません")
                }
                return
            }
            val opened = runCatching { api.openRoom(token, partnerId) }.getOrElse { err ->
                handleFailure(err)
                return
            }
            _state.update { it.copy(roomId = opened.roomId, partner = opened.partner) }
            opened.roomId
        }

        runCatching { api.listMessages(token, resolvedRoomId) }.fold(
            onSuccess = { res ->
                initialLoaded = true
                advanceCursor(res.messages)
                _state.update {
                    it.copy(
                        isLoading = false,
                        roomId = res.roomId,
                        partner = res.partner,
                        messages = res.messages,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** ADR-0092: 最後に受け取ったメッセージ ID より新しいメッセージをポーリングで取得する。 */
    suspend fun pollNewMessages() {
        val roomId = _state.value.roomId ?: return
        if (_state.value.isLoading || _state.value.sessionExpired) return
        val token = tokenStorage.load() ?: return expireSession()
        // 初回取得済みなら空ルームでも after_id=0 で差分取得し、相手アイコンを 5 秒ごとに再署名させない
        val cursor = if (initialLoaded) (pollCursor ?: 0L) else null

        runCatching { api.listMessages(token, roomId, afterId = cursor) }.fold(
            onSuccess = { res ->
                initialLoaded = true
                advanceCursor(res.messages)
                _state.update { s ->
                    // 自分の送信の応答で表示済みのものは重ねず、メッセージ ID の昇順にそろえる
                    s.copy(
                        partner = mergePolledPartner(s.partner, res.partner),
                        messages = mergeById(s.messages, res.messages),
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
        if (trimmedBody != null && countUnicodeCodePoints(trimmedBody) > MAX_DM_BODY_CODE_POINTS) {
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

        val mediaInput = if (current.attachedMedia.isNotEmpty()) {
            val fileKind = if (current.hasVideo) "video" else "photo"
            val specs = current.attachedMedia.map {
                UploadFileSpec(contentType = it.contentType, sizeBytes = it.bytes.size.toLong())
            }
            val issued = runCatching {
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
                runCatching {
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

        return runCatching {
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
        _state.update { it.copy(isLoading = false, isSending = false, sessionExpired = true) }
    }
}

/** サロゲートペア(絵文字等)を 1 文字として数える(backend の `chars().count()` に合わせる)。 */
internal fun countUnicodeCodePoints(text: String): Int {
    var count = 0
    var i = 0
    while (i < text.length) {
        if (text[i].isHighSurrogate() && i + 1 < text.length && text[i + 1].isLowSurrogate()) {
            i += 2
        } else {
            i += 1
        }
        count += 1
    }
    return count
}
