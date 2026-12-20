package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.CreatePostRequest
import jp.kamatta.app.data.DepartmentItem
import jp.kamatta.app.data.DraftItem
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.PostMediaRequest
import jp.kamatta.app.data.SaveDraftRequest
import jp.kamatta.app.data.UploadFileSpec
import jp.kamatta.app.data.UploadUrlsRequest
import jp.kamatta.app.platform.MediaPickResult
import jp.kamatta.app.platform.MediaPicker
import jp.kamatta.app.platform.PickedMedia
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.codePointLength
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class PostComposerUiState(
    val editingDraftId: Long? = null,
    val body: String = "",
    val place: String = "",
    val visibility: String = "whole_campus",
    val selectedDepartmentIds: Set<Long> = emptySet(),
    val departments: List<DepartmentItem> = emptyList(),
    val pollEnabled: Boolean = false,
    val pollOptions: List<String> = listOf("", ""),
    val attachedMedia: List<PickedMedia> = emptyList(),
    val drafts: List<DraftItem> = emptyList(),
    val isLoadingMeta: Boolean = false,
    val isSubmitting: Boolean = false,
    val validationError: String? = null,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
) {
    val hasVideo: Boolean
        get() = attachedMedia.any { it.isVideo }

    val hasPhotos: Boolean
        get() = attachedMedia.any { !it.isVideo }

    fun hasUnsavedContent(): Boolean =
        body.isNotBlank() ||
            place.isNotBlank() ||
            (pollEnabled && pollOptions.any { it.isNotBlank() }) ||
            attachedMedia.isNotEmpty()

    fun visibilityLabel(): String = when (visibility) {
        "selected_departments" -> {
            val n = selectedDepartmentIds.size
            if (n == 0) "学科を選択" else "選んだ学科 (${n}件)"
        }
        else -> "学内全体"
    }
}

/** sd04 投稿作成画面の Presenter。 */
class PostComposerPresenter(
    private val api: PostApi,
    private val tokenStorage: TokenStorage,
    private val mediaPicker: MediaPicker,
) {
    private val _state = MutableStateFlow(PostComposerUiState())
    val state: StateFlow<PostComposerUiState> = _state.asStateFlow()

    /** sd04: 公開先学科一覧と下書き一覧を取得する。 */
    suspend fun loadInitial() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoadingMeta = true, errorMessage = null) }
        val depts = runCatching { api.getDepartments(token) }
        val drafts = runCatching { api.getDrafts(token) }
        depts.onFailure { if (isUnauthorized(it)) return expireSession() }
        drafts.onFailure { if (isUnauthorized(it)) return expireSession() }
        _state.update { s ->
            s.copy(
                isLoadingMeta = false,
                departments = depts.getOrNull()?.departments ?: s.departments,
                drafts = drafts.getOrNull()?.drafts ?: s.drafts,
                errorMessage = depts.exceptionOrNull()?.message ?: drafts.exceptionOrNull()?.message,
            )
        }
    }

    /** sd04-8〜15: 下書き一覧を再取得する。 */
    suspend fun refreshDrafts() {
        val token = tokenStorage.load() ?: return expireSession()
        runCatching { api.getDrafts(token) }.fold(
            onSuccess = { res -> _state.update { it.copy(drafts = res.drafts) } },
            onFailure = { handleFailure(it) },
        )
    }

    fun updateBody(value: String) {
        _state.update { it.copy(body = value, validationError = null) }
    }

    fun updatePlace(value: String) {
        _state.update { it.copy(place = value, validationError = null) }
    }

    fun setVisibilityWholeCampus() {
        _state.update {
            it.copy(
                visibility = "whole_campus",
                selectedDepartmentIds = emptySet(),
                validationError = null,
            )
        }
    }

    fun setVisibilitySelectedDepartments() {
        _state.update { it.copy(visibility = "selected_departments", validationError = null) }
    }

    fun toggleDepartment(departmentId: Long) {
        _state.update { s ->
            val next = if (departmentId in s.selectedDepartmentIds) {
                s.selectedDepartmentIds - departmentId
            } else {
                s.selectedDepartmentIds + departmentId
            }
            s.copy(
                visibility = "selected_departments",
                selectedDepartmentIds = next,
                validationError = null,
            )
        }
    }

    /** product-specs/アカウントと設定.md: カレッジを選んだらそのカレッジの学科をすべて選ぶ(全選択済みなら解除)。 */
    fun toggleCollege(college: String) {
        _state.update { s ->
            val ids = s.departments.filter { it.college == college }.map { it.departmentId }.toSet()
            if (ids.isEmpty()) return@update s
            val allSelected = ids.all { it in s.selectedDepartmentIds }
            val next = if (allSelected) {
                s.selectedDepartmentIds - ids
            } else {
                s.selectedDepartmentIds + ids
            }
            s.copy(
                visibility = "selected_departments",
                selectedDepartmentIds = next,
                validationError = null,
            )
        }
    }

    fun togglePollEnabled() {
        _state.update { s ->
            val nextEnabled = !s.pollEnabled
            val opts = if (nextEnabled && s.pollOptions.size < 2) listOf("", "") else s.pollOptions
            s.copy(pollEnabled = nextEnabled, pollOptions = opts, validationError = null)
        }
    }

    fun updatePollOption(index: Int, value: String) {
        _state.update { s ->
            if (index !in s.pollOptions.indices) return@update s
            val next = s.pollOptions.toMutableList().also { it[index] = value }
            s.copy(pollOptions = next, validationError = null)
        }
    }

    fun addPollOption() {
        _state.update { s ->
            if (s.pollOptions.size >= 4) return@update s
            s.copy(pollOptions = s.pollOptions + "", validationError = null)
        }
    }

    fun removePollOption(index: Int) {
        _state.update { s ->
            if (s.pollOptions.size <= 2 || index !in s.pollOptions.indices) return@update s
            val next = s.pollOptions.toMutableList().also { it.removeAt(index) }
            s.copy(pollOptions = next, validationError = null)
        }
    }

    /** sd04-3〜4: 写真を選択する(最大 4 枚、動画と混在不可)。 */
    suspend fun pickPhotos() {
        val current = _state.value
        if (current.hasVideo) {
            _state.update { it.copy(validationError = "写真と動画は一緒に添付できません") }
            return
        }
        val remaining = (4 - current.attachedMedia.size).coerceAtLeast(0)
        if (remaining == 0) {
            _state.update { it.copy(validationError = "写真は 4 枚まで添付できます") }
            return
        }
        when (val res = mediaPicker.pickPhotos(remaining)) {
            is MediaPickResult.Success -> {
                _state.update { s ->
                    val merged = (s.attachedMedia + res.items.filterNot { it.isVideo }).take(4)
                    s.copy(attachedMedia = merged, validationError = null, errorMessage = null)
                }
            }
            MediaPickResult.Cancelled -> Unit
            is MediaPickResult.Error -> {
                _state.update { it.copy(errorMessage = res.message) }
            }
        }
    }

    /** sd04-3〜4: 動画を選択する(1 本まで、写真と混在不可)。 */
    suspend fun pickVideo() {
        val current = _state.value
        if (current.hasPhotos) {
            _state.update { it.copy(validationError = "写真と動画は一緒に添付できません") }
            return
        }
        when (val res = mediaPicker.pickVideo()) {
            is MediaPickResult.Success -> {
                val first = res.items.firstOrNull() ?: return
                _state.update {
                    it.copy(
                        attachedMedia = listOf(first),
                        validationError = null,
                        errorMessage = null,
                    )
                }
            }
            MediaPickResult.Cancelled -> Unit
            is MediaPickResult.Error -> {
                _state.update { it.copy(errorMessage = res.message) }
            }
        }
    }

    fun removeMediaAt(index: Int) {
        _state.update { s ->
            if (index !in s.attachedMedia.indices) return@update s
            val next = s.attachedMedia.toMutableList().also { it.removeAt(index) }
            s.copy(attachedMedia = next, validationError = null)
        }
    }

    /** sd04-16〜17: 下書きを選んで入力欄(本文・場所・公開範囲・学科・アンケート)に復元する。 */
    fun selectDraft(draft: DraftItem) {
        _state.update {
            it.copy(
                editingDraftId = draft.postId,
                body = draft.body,
                place = draft.place.orEmpty(),
                visibility = draft.visibility,
                selectedDepartmentIds = draft.visibilityDepartmentIds.toSet(),
                pollEnabled = draft.pollOptions.isNotEmpty(),
                pollOptions = if (draft.pollOptions.size >= 2) {
                    draft.pollOptions
                } else if (draft.pollOptions.size == 1) {
                    listOf(draft.pollOptions[0], "")
                } else {
                    listOf("", "")
                },
                validationError = null,
                errorMessage = null,
            )
        }
    }

    /** sd04-56〜62: 下書きを保存する。成功時 true。 */
    suspend fun saveDraft(): Boolean {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return false
        }
        val s = _state.value
        val pollOpts = if (s.pollEnabled) s.pollOptions.map { it.trim() }.filter { it.isNotEmpty() } else emptyList()
        if (s.body.isBlank() && s.place.isBlank() && pollOpts.isEmpty()) {
            _state.update { it.copy(validationError = "下書きに保存する内容を入力してください") }
            return false
        }
        _state.update { it.copy(isSubmitting = true, errorMessage = null, validationError = null) }
        val req = SaveDraftRequest(
            draftId = s.editingDraftId,
            body = s.body.trim(),
            visibility = s.visibility,
            departmentIds = if (s.visibility == "selected_departments") {
                s.selectedDepartmentIds.sorted()
            } else {
                emptyList()
            },
            place = s.place.trim().takeIf { it.isNotEmpty() },
            pollOptions = pollOpts,
        )
        return runCatching { api.saveDraft(token, req) }.fold(
            onSuccess = { saved ->
                _state.update { cur ->
                    val updated = listOf(saved) + cur.drafts.filterNot { it.postId == saved.postId }
                    cur.copy(isSubmitting = false, editingDraftId = saved.postId, drafts = updated)
                }
                true
            },
            onFailure = { e ->
                handleFailure(e)
                false
            },
        )
    }

    /** sd04-18〜52: 入力を検証し、必要なら写真・動画を直接アップロードしてから投稿を公開する。 */
    suspend fun submitPost(): Boolean {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return false
        }
        val s = _state.value
        val trimmedBody = s.body.trim()
        if (trimmedBody.isEmpty()) {
            _state.update { it.copy(validationError = "本文を入力してください") }
            return false
        }
        if (trimmedBody.codePointLength() > 300) {
            _state.update { it.copy(validationError = "本文は 300 文字以内で入力してください") }
            return false
        }
        if (s.visibility == "selected_departments" && s.selectedDepartmentIds.isEmpty()) {
            _state.update { it.copy(validationError = "公開する学科を 1 つ以上選んでください") }
            return false
        }
        val pollOpts = if (s.pollEnabled) {
            val nonEmpty = s.pollOptions.map { it.trim() }.filter { it.isNotEmpty() }
            if (nonEmpty.size !in 2..4) {
                _state.update { it.copy(validationError = "アンケートの選択肢は 2〜4 個入力してください") }
                return false
            }
            if (nonEmpty.any { it.codePointLength() > 30 }) {
                _state.update { it.copy(validationError = "アンケートの選択肢は 30 文字以内にしてください") }
                return false
            }
            nonEmpty
        } else {
            emptyList()
        }

        _state.update { it.copy(isSubmitting = true, errorMessage = null, validationError = null) }
        return runCatching {
            val mediaReq = if (s.attachedMedia.isNotEmpty()) {
                val fileKind = if (s.hasVideo) "video" else "photo"
                // sd04-20〜22: 一時アップロード URL 一覧を発行
                val uploadRes = api.issueUploadUrls(
                    token,
                    UploadUrlsRequest(
                        fileKind = fileKind,
                        files = s.attachedMedia.map {
                            UploadFileSpec(contentType = it.contentType, sizeBytes = it.bytes.size.toLong())
                        },
                    ),
                )
                // sd04-23: 一時アップロード URL へ直接送信
                uploadRes.uploads.zip(s.attachedMedia).forEach { (issued, picked) ->
                    api.uploadBinary(issued.uploadUrl, picked.contentType, picked.bytes)
                }
                PostMediaRequest(
                    fileKind = fileKind,
                    storagePaths = uploadRes.uploads.map { it.storagePath },
                )
            } else {
                null
            }

            // sd04-24: 投稿を公開する
            api.createPost(
                token,
                CreatePostRequest(
                    draftId = s.editingDraftId,
                    body = trimmedBody,
                    visibility = s.visibility,
                    departmentIds = if (s.visibility == "selected_departments") {
                        s.selectedDepartmentIds.sorted()
                    } else {
                        emptyList()
                    },
                    place = s.place.trim().takeIf { it.isNotEmpty() },
                    media = mediaReq,
                    pollOptions = pollOpts,
                ),
            )
        }.fold(
            onSuccess = {
                // sd04-50: 下書きから投稿した場合は下書き一覧から消す
                _state.update { cur ->
                    cur.copy(
                        isSubmitting = false,
                        drafts = cur.editingDraftId?.let { id ->
                            cur.drafts.filterNot { it.postId == id }
                        } ?: cur.drafts,
                    )
                }
                true
            },
            onFailure = { e ->
                handleFailure(e)
                false
            },
        )
    }

    private fun isUnauthorized(e: Throwable): Boolean = e is ApiException && e.statusCode == 401

    private fun expireSession() {
        tokenStorage.clear()
        _state.update { it.copy(isLoadingMeta = false, isSubmitting = false, sessionExpired = true) }
    }

    private fun handleFailure(e: Throwable) {
        if (isUnauthorized(e)) {
            expireSession()
        } else {
            _state.update {
                it.copy(
                    isLoadingMeta = false,
                    isSubmitting = false,
                    errorMessage = "送信に失敗しました: ${e.message ?: "通信エラー"}",
                )
            }
        }
    }
}
