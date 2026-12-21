package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.SocialApi
import jp.kamatta.app.data.UpdateProfileRequest
import jp.kamatta.app.data.UploadFileSpec
import jp.kamatta.app.platform.MediaPickResult
import jp.kamatta.app.platform.MediaPicker
import jp.kamatta.app.platform.PickedMedia
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.codePointLength
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class ProfileEditUiState(
    val isLoading: Boolean = true,
    val isStaff: Boolean = false,
    val college: String? = null,
    val departmentName: String? = null,
    val availableGrades: List<Int> = emptyList(),
    val displayName: String = "",
    val grade: Int? = null,
    val bio: String = "",
    /** アップロードした保存先パス(`profiles/{user_id}/…`)。空なら画像なし。外の URL は受け付けない(sd20・ADR-0069)。 */
    val iconStoragePath: String = "",
    val headerStoragePath: String = "",
    /** 登録済みアイコン・ヘッダーの表示用署名付き URL(sd20-9)。 */
    val iconPreviewUrl: String? = null,
    val headerPreviewUrl: String? = null,
    /** この画面で新しく選んでアップロードした画像(sd20-11 の即時プレビュー用)。 */
    val uploadedIcon: PickedMedia? = null,
    val uploadedHeader: PickedMedia? = null,
    val isUploadingImage: Boolean = false,
    val isSaving: Boolean = false,
    val saved: Boolean = false,
    val validationError: String? = null,
    val infoMessage: String? = null,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
)

/** sd20 プロフィール編集画面の Presenter。 */
class ProfileEditPresenter(
    private val socialApi: SocialApi,
    private val tokenStorage: TokenStorage,
    private val mediaPicker: MediaPicker,
) {
    private val _state = MutableStateFlow(ProfileEditUiState())
    val state: StateFlow<ProfileEditUiState> = _state.asStateFlow()

    /** 初期情報を取得できたか([loadIfNeeded] が読み直さないための印)。 */
    private var loaded = false

    /**
     * まだ取得していなければ [load] する。通知ベルで通知画面へ行って戻ったときは同じ Presenter を使うので、
     * 読み直して未保存の編集を上書きしないようにする(レビュー対応)。
     */
    suspend fun loadIfNeeded() {
        if (loaded) return
        load()
    }

    /** sd20-1〜9: 編集対象のプロフィール初期情報を取得する。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, errorMessage = null) }
        runCatching { socialApi.getEditableProfile(token) }.fold(
            onSuccess = { res ->
                loaded = true
                _state.update {
                    it.copy(
                        isLoading = false,
                        isStaff = res.isStaff,
                        college = res.college,
                        departmentName = res.departmentName,
                        availableGrades = res.availableGrades,
                        displayName = res.displayName,
                        grade = res.grade,
                        bio = res.bio.orEmpty(),
                        iconStoragePath = res.iconStoragePath.orEmpty(),
                        headerStoragePath = res.headerStoragePath.orEmpty(),
                        iconPreviewUrl = res.iconUrl,
                        headerPreviewUrl = res.headerUrl,
                        uploadedIcon = null,
                        uploadedHeader = null,
                        errorMessage = null,
                    )
                }
            },
            onFailure = { handleFailure(it) },
        )
    }

    fun updateDisplayName(value: String) {
        _state.update { it.copy(displayName = value, validationError = null) }
    }

    fun selectGrade(grade: Int?) {
        _state.update { it.copy(grade = grade, validationError = null) }
    }

    fun updateBio(value: String) {
        _state.update { it.copy(bio = value, validationError = null) }
    }

    /** アイコン画像を外す(保存すると画像なしになる)。 */
    fun clearIcon() {
        _state.update {
            it.copy(
                iconStoragePath = "",
                iconPreviewUrl = null,
                uploadedIcon = null,
                validationError = null,
            )
        }
    }

    /** ヘッダー画像を外す(保存すると画像なしになる)。 */
    fun clearHeader() {
        _state.update {
            it.copy(
                headerStoragePath = "",
                headerPreviewUrl = null,
                uploadedHeader = null,
                validationError = null,
            )
        }
    }

    /** sd20-10・16〜19: 端末からアイコン画像を選び、署名付き URL へアップロードする。 */
    suspend fun pickAndUploadIcon() {
        pickAndUpload(isHeader = false)
    }

    /** sd20-10・16〜19: 端末からヘッダー画像を選び、署名付き URL へアップロードする。 */
    suspend fun pickAndUploadHeader() {
        pickAndUpload(isHeader = true)
    }

    private suspend fun pickAndUpload(isHeader: Boolean) {
        val token = tokenStorage.load() ?: return expireSession()
        when (val picked = mediaPicker.pickPhotos(maxCount = 1)) {
            MediaPickResult.Cancelled -> return
            is MediaPickResult.Error -> {
                _state.update { it.copy(errorMessage = picked.message) }
                return
            }
            is MediaPickResult.Success -> {
                val file = picked.items.firstOrNull() ?: return
                _state.update { it.copy(isUploadingImage = true, errorMessage = null, infoMessage = null) }
                runCatching {
                    val issued = socialApi.issueProfileImageUploadUrl(
                        token,
                        UploadFileSpec(
                            contentType = file.contentType,
                            sizeBytes = file.bytes.size.toLong(),
                        ),
                    )
                    socialApi.uploadBinary(issued.uploadUrl, issued.contentType, file.bytes)
                    issued.storagePath
                }.fold(
                    onSuccess = { storagePath ->
                        _state.update { s ->
                            if (isHeader) {
                                s.copy(
                                    isUploadingImage = false,
                                    headerStoragePath = storagePath,
                                    headerPreviewUrl = null,
                                    uploadedHeader = file,
                                    infoMessage = "ヘッダー画像をアップロードしました。保存を押すと反映されます",
                                )
                            } else {
                                s.copy(
                                    isUploadingImage = false,
                                    iconStoragePath = storagePath,
                                    iconPreviewUrl = null,
                                    uploadedIcon = file,
                                    infoMessage = "アイコン画像をアップロードしました。保存を押すと反映されます",
                                )
                            }
                        }
                    },
                    onFailure = { handleFailure(it) },
                )
            }
        }
    }

    /** sd20-14〜28: 入力内容を検証してプロフィールを更新する。 */
    suspend fun save(): Boolean {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return false
        }
        val current = _state.value
        val name = current.displayName.trim()
        if (name.isEmpty()) {
            // sd20-28: 名前の入力が必要であることを表示する
            _state.update { it.copy(validationError = "名前を入力してください") }
            return false
        }
        if (name.codePointLength() > 100) {
            _state.update { it.copy(validationError = "名前は 100 文字以内で入力してください") }
            return false
        }
        val bio = current.bio.trim().takeIf { it.isNotEmpty() }
        if (bio != null && bio.codePointLength() > 200) {
            _state.update { it.copy(validationError = "自己紹介は 200 文字以内で入力してください") }
            return false
        }
        val grade = if (current.isStaff) null else current.grade
        val icon = current.iconStoragePath.takeIf { it.isNotEmpty() }
        val header = current.headerStoragePath.takeIf { it.isNotEmpty() }

        _state.update { it.copy(isSaving = true, validationError = null, errorMessage = null) }
        return runCatching {
            socialApi.updateProfile(
                token,
                UpdateProfileRequest(
                    displayName = name,
                    grade = grade,
                    bio = bio,
                    iconUrl = icon,
                    headerUrl = header,
                ),
            )
        }.fold(
            onSuccess = {
                _state.update { it.copy(isSaving = false, saved = true) }
                true
            },
            onFailure = { e ->
                handleFailure(e)
                false
            },
        )
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update {
            it.copy(isLoading = false, isUploadingImage = false, isSaving = false, sessionExpired = true)
        }
    }

    private fun handleFailure(e: Throwable) {
        if (e is ApiException && e.statusCode == 401) {
            expireSession()
        } else {
            _state.update {
                it.copy(
                    isLoading = false,
                    isUploadingImage = false,
                    isSaving = false,
                    errorMessage = e.message ?: "通信エラーが発生しました",
                )
            }
        }
    }
}
