package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.DepartmentItem
import jp.kamatta.app.data.EventApi
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class FilterUiState(
    val departments: List<DepartmentItem> = emptyList(),
    val grades: List<Int> = listOf(1, 2, 3, 4),
    val selectedCollege: String? = null,
    val selectedDepartmentId: Long? = null,
    val selectedGrade: Int? = null,
    val matchingCount: Long? = null,
    val itemLabel: String = "投稿",
    val isLoadingOptions: Boolean = true,
    val isLoadingCount: Boolean = false,
    val errorMessage: String? = null,
    val sessionExpired: Boolean = false,
) {
    val colleges: List<String>
        get() = departments.map { it.college }.distinct()

    val visibleDepartments: List<DepartmentItem>
        get() = if (selectedCollege == null) {
            departments
        } else {
            departments.filter { it.college == selectedCollege }
        }

    fun toPostFilter(): PostFilter {
        val deptName = selectedDepartmentId?.let { id ->
            departments.firstOrNull { it.departmentId == id }?.departmentName
        }
        return PostFilter(
            college = selectedCollege,
            departmentId = selectedDepartmentId,
            departmentName = deptName,
            grade = selectedGrade,
        )
    }
}

/**
 * sd10 絞り込み画面(カレッジ・学科・学年)の Presenter。
 * `tab` が指定されているときは投稿件数(sd10-9〜11)、`tab == null` かつ `eventApi` が渡されたときは
 * イベント一覧(sd07-29〜30)のイベント件数(sd10-12〜14)を数える。
 */
class FilterPresenter(
    private val api: PostApi,
    private val tokenStorage: TokenStorage,
    private val tab: TimelineTab?,
    initialFilter: PostFilter,
    private val eventApi: EventApi? = null,
    private val participatingOnly: Boolean = false,
) {
    private val _state = MutableStateFlow(
        FilterUiState(
            selectedCollege = initialFilter.college,
            selectedDepartmentId = initialFilter.departmentId,
            selectedGrade = initialFilter.grade,
            itemLabel = if (tab == null && eventApi != null) "イベント" else "投稿",
        ),
    )
    val state: StateFlow<FilterUiState> = _state.asStateFlow()

    /** sd10-1〜6: 絞り込み選択肢と現在条件の件数を取得する。 */
    suspend fun load() {
        val token = tokenStorage.load()
        if (token.isNullOrBlank()) {
            expireSession()
            return
        }
        _state.update { it.copy(isLoadingOptions = true, errorMessage = null) }
        runCatching { api.getDepartments(token) }.fold(
            onSuccess = { res ->
                _state.update {
                    it.copy(
                        isLoadingOptions = false,
                        departments = res.departments,
                        grades = res.grades,
                    )
                }
                refreshCount()
            },
            onFailure = { handleFailure(it) },
        )
    }

    /** sd10-7〜18: カレッジを選択し該当件数を更新する。 */
    suspend fun selectCollege(college: String?) {
        _state.update { s ->
            val keepDept = s.selectedDepartmentId?.takeIf { id ->
                college == null || s.departments.any { it.departmentId == id && it.college == college }
            }
            s.copy(selectedCollege = college, selectedDepartmentId = keepDept)
        }
        refreshCount()
    }

    /** sd10-7〜18: 学科を選択し該当件数を更新する。 */
    suspend fun selectDepartment(departmentId: Long?) {
        _state.update { s ->
            val college = departmentId?.let { id ->
                s.departments.firstOrNull { it.departmentId == id }?.college
            } ?: s.selectedCollege
            s.copy(selectedCollege = college, selectedDepartmentId = departmentId)
        }
        refreshCount()
    }

    /** sd10-7〜18: 学年を選択し該当件数を更新する。 */
    suspend fun selectGrade(grade: Int?) {
        _state.update { it.copy(selectedGrade = grade) }
        refreshCount()
    }

    /** sd10-19〜20: 条件をすべて解除して件数を更新する。 */
    suspend fun reset() {
        _state.update {
            it.copy(selectedCollege = null, selectedDepartmentId = null, selectedGrade = null)
        }
        refreshCount()
    }

    private suspend fun refreshCount() {
        val countTab = tab
        val evApi = eventApi
        if (countTab == null && evApi == null) return
        val token = tokenStorage.load() ?: return expireSession()
        _state.update { it.copy(isLoadingCount = true, errorMessage = null) }
        val filter = _state.value.toPostFilter()
        runCatching {
            if (countTab != null) {
                api.getPostCount(token, countTab.apiValue, filter).count
            } else {
                requireNotNull(evApi).getEventCount(token, participatingOnly, filter).count
            }
        }.fold(
            onSuccess = { count ->
                _state.update { it.copy(isLoadingCount = false, matchingCount = count) }
            },
            onFailure = { handleFailure(it) },
        )
    }

    private fun expireSession() {
        tokenStorage.clear()
        _state.update {
            it.copy(isLoadingOptions = false, isLoadingCount = false, sessionExpired = true)
        }
    }

    private fun handleFailure(e: Throwable) {
        if (e is ApiException && e.statusCode == 401) {
            expireSession()
        } else {
            _state.update {
                it.copy(
                    isLoadingOptions = false,
                    isLoadingCount = false,
                    errorMessage = "通信エラーが発生しました: ${e.message ?: "不明なエラー"}",
                )
            }
        }
    }
}
