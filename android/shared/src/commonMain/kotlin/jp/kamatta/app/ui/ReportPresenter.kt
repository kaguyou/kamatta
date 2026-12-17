package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.CreateReportRequest
import jp.kamatta.app.data.ReportReasonOption
import jp.kamatta.app.data.ReportTargetKind
import jp.kamatta.app.data.ReportTargetPreview
import jp.kamatta.app.data.SocialApi
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.codePointLength
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class ReportUiState(
    val targetKind: ReportTargetKind,
    val targetId: Long,
    val preview: ReportTargetPreview? = null,
    val selectedReason: ReportReasonOption? = null,
    val detail: String = "",
    val isLoading: Boolean = true,
    val isSubmitting: Boolean = false,
    val notFound: Boolean = false,
    val submitted: Boolean = false,
    val validationError: String? = null,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
) {
    val canSubmit: Boolean
        get() = preview != null &&
            !preview.alreadyReported &&
            selectedReason != null &&
            !isSubmitting
}

/** sd06 通報画面の Presenter。 */
class ReportPresenter(
    private val targetKind: ReportTargetKind,
    private val targetId: Long,
    private val socialApi: SocialApi,
    private val tokenStorage: TokenStorage,
) {
    private val _state = MutableStateFlow(
        ReportUiState(targetKind = targetKind, targetId = targetId),
    )
    val state: StateFlow<ReportUiState> = _state.asStateFlow()

    /** sd06-1〜15: 通報する対象の要約を取得する。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoading = true, notFound = false, errorMessage = null) }
        runCatching { socialApi.getReportTarget(token, targetKind.apiValue, targetId) }.fold(
            onSuccess = { preview ->
                _state.update {
                    it.copy(
                        isLoading = false,
                        preview = preview,
                        notFound = false,
                        errorMessage = if (preview.alreadyReported) "すでに通報済みです" else null,
                    )
                }
            },
            onFailure = { e ->
                if (e is ApiException && e.statusCode == 404) {
                    _state.update { it.copy(isLoading = false, preview = null, notFound = true) }
                } else {
                    handleFailure(e)
                }
            },
        )
    }

    /** sd06-16〜17: 通報する理由を選ぶ。 */
    fun selectReason(reason: ReportReasonOption) {
        _state.update { it.copy(selectedReason = reason, validationError = null) }
    }

    fun updateDetail(value: String) {
        _state.update { it.copy(detail = value, validationError = null) }
    }

    /** sd06-18〜29: 入力内容を確認して通報を登録する。 */
    suspend fun submit(): Boolean {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return false
        }
        val current = _state.value
        val reason = current.selectedReason
        if (reason == null) {
            _state.update { it.copy(validationError = "通報する理由を選んでください") }
            return false
        }
        val trimmedDetail = current.detail.trim { it.isWhitespace() || it == '\u3000' }
        if (reason.requiresDetail && trimmedDetail.isEmpty()) {
            // sd06-29: その他で詳細が空の場合
            _state.update { it.copy(validationError = "「その他」を選んだ場合は詳細を入力してください") }
            return false
        }
        if (trimmedDetail.codePointLength() > 500) {
            _state.update { it.copy(validationError = "詳細は 500 文字以内で入力してください") }
            return false
        }

        _state.update { it.copy(isSubmitting = true, validationError = null, errorMessage = null) }
        return runCatching {
            socialApi.createReport(
                token,
                CreateReportRequest(
                    targetType = targetKind.apiValue,
                    targetId = targetId,
                    reason = reason.code,
                    detail = trimmedDetail.takeIf { it.isNotEmpty() },
                ),
            )
        }.fold(
            onSuccess = {
                _state.update { it.copy(isSubmitting = false, submitted = true) }
                true
            },
            onFailure = { e ->
                if (e is ApiException && e.statusCode == 409) {
                    _state.update {
                        it.copy(
                            isSubmitting = false,
                            errorMessage = "すでに通報済みです",
                            preview = it.preview?.copy(alreadyReported = true),
                        )
                    }
                } else {
                    handleFailure(e)
                }
                false
            },
        )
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
                    errorMessage = e.message ?: "通信エラーが発生しました",
                )
            }
        }
    }
}
