package jp.kamatta.app

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import jp.kamatta.app.data.HttpAccountApi
import jp.kamatta.app.data.HttpPostApi
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.data.HttpFacilityApi
import jp.kamatta.app.data.HttpDmApi
import jp.kamatta.app.data.HttpSearchApi
import jp.kamatta.app.data.HttpCalendarApi
import jp.kamatta.app.platform.PlatformContext
import jp.kamatta.app.platform.createGoogleSignInProvider
import jp.kamatta.app.platform.createMediaPicker
import jp.kamatta.app.platform.createTokenStorage
import jp.kamatta.app.ui.FilterPresenter
import jp.kamatta.app.ui.FilterScreen
import jp.kamatta.app.ui.CampusMapPresenter
import jp.kamatta.app.ui.CampusMapScreen
import jp.kamatta.app.ui.FacilityPostPresenter
import jp.kamatta.app.ui.FacilityPostScreen
import jp.kamatta.app.ui.HomePlaceholderScreen
import jp.kamatta.app.ui.HomeTab
import jp.kamatta.app.ui.KamattaTheme
import jp.kamatta.app.ui.LoginPresenter
import jp.kamatta.app.ui.LoginScreen
import jp.kamatta.app.ui.PostComposerPresenter
import jp.kamatta.app.ui.PostComposerScreen
import jp.kamatta.app.ui.PostDetailPresenter
import jp.kamatta.app.ui.PostDetailScreen
import jp.kamatta.app.ui.RegisterPresenter
import jp.kamatta.app.ui.RegisterScreen
import jp.kamatta.app.ui.SessionPresenter
import jp.kamatta.app.ui.SessionStartResult
import jp.kamatta.app.ui.SettingsPresenter
import jp.kamatta.app.ui.SettingsScreen
import jp.kamatta.app.ui.TimelinePresenter
import jp.kamatta.app.ui.TimelineTab
import jp.kamatta.app.ui.DmChatPresenter
import jp.kamatta.app.ui.DmChatScreen
import jp.kamatta.app.ui.DmListPresenter
import jp.kamatta.app.ui.DmListScreen
import jp.kamatta.app.ui.SearchPresenter
import jp.kamatta.app.ui.SearchScreen
import jp.kamatta.app.ui.CalendarPresenter
import jp.kamatta.app.ui.CalendarScreen
import jp.kamatta.app.ui.ScheduleEditorPresenter
import jp.kamatta.app.ui.ScheduleEditorScreen
import kotlinx.coroutines.launch

private sealed interface AppScreen {
    data object CheckingSession : AppScreen
    data class Login(val initialMessage: String? = null) : AppScreen
    data object Register : AppScreen
    data class Home(val initialTab: HomeTab = HomeTab.TIMELINE) : AppScreen
    data object PostComposer : AppScreen
    data class PostDetail(val postId: Long) : AppScreen
    data class Filter(val tab: TimelineTab, val initialFilter: PostFilter) : AppScreen
    data object Settings : AppScreen
    data class FacilityPost(
        val initialOutdoor: Boolean = false,
        val initialBuildingId: Long? = null,
        val initialFloorNumber: Int? = null,
    ) : AppScreen
    data class SearchFilter(val initialFilter: PostFilter) : AppScreen
    data class DmChat(
        val roomId: Long? = null,
        val partnerUserId: Long? = null,
        val returnTab: HomeTab = HomeTab.DM,
    ) : AppScreen
    data class ScheduleEditor(
        val scheduleId: Long? = null,
        val initialDate: String,
    ) : AppScreen
}

/**
 * Android / iOS で共有するアプリの起点。
 * 起動時に GET /auth/session を確認し、ログイン済みならホーム(タイムライン)、未ログイン/停止中なら sd01 ログイン画面へ進む。
 */
@Composable
fun App(
    apiBaseUrl: String,
    platformContext: PlatformContext,
    isDebug: Boolean = false,
) {
    val accountApi = remember(apiBaseUrl) { HttpAccountApi(apiBaseUrl) }
    val postApi = remember(apiBaseUrl) { HttpPostApi(apiBaseUrl) }
    val tokenStorage = remember(platformContext) { createTokenStorage(platformContext) }
    val googleSignIn = remember(platformContext) { createGoogleSignInProvider(platformContext) }
    val mediaPicker = remember(platformContext) { createMediaPicker(platformContext) }
    val timelinePresenter = remember(postApi, tokenStorage) { TimelinePresenter(postApi, tokenStorage) }
    var timelineRefreshSignal by remember { mutableIntStateOf(0) }
    val facilityApi = remember(apiBaseUrl) { HttpFacilityApi(apiBaseUrl) }
    // ホームのタブを行き来しても選択を保つため App 直下に置く。ログイン・新規登録・ログアウトで reset() する(timelinePresenter も同じ)。
    val campusMapPresenter = remember(facilityApi, tokenStorage) {
        CampusMapPresenter(facilityApi, tokenStorage)
    }
    val calendarApi = remember(apiBaseUrl) { HttpCalendarApi(apiBaseUrl) }
    val calendarPresenter = remember(calendarApi, tokenStorage) {
        CalendarPresenter(calendarApi, tokenStorage)
    }
    val searchApi = remember(apiBaseUrl) { HttpSearchApi(apiBaseUrl) }
    val dmApi = remember(apiBaseUrl) { HttpDmApi(apiBaseUrl) }
    // 検索・DM一覧の Presenter もホームのタブをまたいで保持し、ログイン・新規登録・ログアウト時に reset() する。
    val searchPresenter = remember(searchApi, postApi, tokenStorage) {
        SearchPresenter(searchApi, postApi, tokenStorage)
    }
    val dmListPresenter = remember(dmApi, tokenStorage) {
        DmListPresenter(dmApi, tokenStorage)
    }
    var dmRefreshSignal by remember { mutableIntStateOf(0) }
    var screen by remember { mutableStateOf<AppScreen>(AppScreen.CheckingSession) }
    val scope = rememberCoroutineScope()

    LaunchedEffect(accountApi, tokenStorage) {
        val presenter = SessionPresenter(accountApi, tokenStorage)
        screen = when (val result = presenter.checkInitialSession()) {
            is SessionStartResult.LoggedIn -> AppScreen.Home()
            is SessionStartResult.RequireLogin -> AppScreen.Login(result.initialMessage)
        }
    }

    KamattaTheme {
        Surface(modifier = Modifier.fillMaxSize().safeDrawingPadding()) {
            when (val current = screen) {
                AppScreen.CheckingSession -> {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        CircularProgressIndicator()
                    }
                }
                is AppScreen.Login -> {
                    val presenter = remember(current) {
                        LoginPresenter(accountApi, tokenStorage, googleSignIn, current.initialMessage)
                    }
                    LoginScreen(
                        presenter = presenter,
                        isDebug = isDebug,
                        onLoginSuccess = {
                            timelineRefreshSignal++
                            dmRefreshSignal++
                            campusMapPresenter.reset()
                            timelinePresenter.reset()
                            searchPresenter.reset()
                            dmListPresenter.reset()
                            calendarPresenter.reset()
                            screen = AppScreen.Home()
                        },
                        onNavigateToRegister = { screen = AppScreen.Register },
                    )
                }
                AppScreen.Register -> {
                    val presenter = remember {
                        RegisterPresenter(accountApi, tokenStorage, googleSignIn)
                    }
                    RegisterScreen(
                        presenter = presenter,
                        isDebug = isDebug,
                        onRegisterSuccess = {
                            timelineRefreshSignal++
                            dmRefreshSignal++
                            campusMapPresenter.reset()
                            timelinePresenter.reset()
                            searchPresenter.reset()
                            dmListPresenter.reset()
                            calendarPresenter.reset()
                            screen = AppScreen.Home()
                        },
                        onBackToLogin = { screen = AppScreen.Login() },
                    )
                }
                is AppScreen.Home -> {
                    HomePlaceholderScreen(
                        timelinePresenter = timelinePresenter,
                        timelineRefreshSignal = timelineRefreshSignal,
                        onOpenSettings = { screen = AppScreen.Settings },
                        onOpenFilter = { tab, filter -> screen = AppScreen.Filter(tab, filter) },
                        onOpenComposer = { screen = AppScreen.PostComposer },
                        onOpenPostDetail = { postId -> screen = AppScreen.PostDetail(postId) },
                        onSessionExpired = { screen = AppScreen.Login() },
                        initialTab = current.initialTab,
                        mapTabContent = {
                            CampusMapScreen(
                                presenter = campusMapPresenter,
                                onOpenPostScreen = { outdoor, buildingId, floorNumber ->
                                    screen = AppScreen.FacilityPost(
                                        initialOutdoor = outdoor,
                                        initialBuildingId = buildingId,
                                        initialFloorNumber = floorNumber,
                                    )
                                },
                                onSessionExpired = { screen = AppScreen.Login() },
                            )
                        },
                        calendarTabContent = {
                            CalendarScreen(
                                presenter = calendarPresenter,
                                onAddSchedule = { initialDate ->
                                    screen = AppScreen.ScheduleEditor(
                                        scheduleId = null,
                                        initialDate = initialDate,
                                    )
                                },
                                onEditSchedule = { scheduleId ->
                                    screen = AppScreen.ScheduleEditor(
                                        scheduleId = scheduleId,
                                        initialDate = calendarPresenter.state.value.selectedDate.toIsoDate(),
                                    )
                                },
                                onSessionExpired = { screen = AppScreen.Login() },
                            )
                        },
                        searchTabContent = {
                            SearchScreen(
                                presenter = searchPresenter,
                                onOpenPostDetail = { postId -> screen = AppScreen.PostDetail(postId) },
                                onStartDm = { partnerId ->
                                    screen = AppScreen.DmChat(
                                        partnerUserId = partnerId,
                                        returnTab = HomeTab.SEARCH,
                                    )
                                },
                                onOpenFilter = { filter -> screen = AppScreen.SearchFilter(filter) },
                                onOpenNextSchedule = { next ->
                                    // カレンダー画面(sd11)は S5 担当のため遷移接続は #152
                                    searchPresenter.showInfoMessage("次の予定「${next.title}」をカレンダーで開く機能は準備中です")
                                },
                                onSessionExpired = { screen = AppScreen.Login() },
                            )
                        },
                        dmTabContent = { onUnreadDmChanged ->
                            DmListScreen(
                                presenter = dmListPresenter,
                                refreshSignal = dmRefreshSignal,
                                onOpenRoom = { roomId ->
                                    screen = AppScreen.DmChat(roomId = roomId, returnTab = HomeTab.DM)
                                },
                                onUnreadDmChanged = onUnreadDmChanged,
                                onSessionExpired = { screen = AppScreen.Login() },
                            )
                        },
                    )
                }
                AppScreen.PostComposer -> {
                    val presenter = remember {
                        PostComposerPresenter(postApi, tokenStorage, mediaPicker)
                    }
                    PostComposerScreen(
                        presenter = presenter,
                        onClose = { screen = AppScreen.Home() },
                        onPublished = {
                            timelineRefreshSignal++
                            screen = AppScreen.Home()
                        },
                        onSessionExpired = { screen = AppScreen.Login() },
                    )
                }
                is AppScreen.PostDetail -> {
                    val presenter = remember(current.postId) {
                        PostDetailPresenter(current.postId, postApi, tokenStorage)
                    }
                    PostDetailScreen(
                        presenter = presenter,
                        onBack = {
                            timelineRefreshSignal++
                            screen = AppScreen.Home()
                        },
                        onPostDeleted = {
                            timelineRefreshSignal++
                            screen = AppScreen.Home()
                        },
                        onSessionExpired = { screen = AppScreen.Login() },
                    )
                }
                is AppScreen.Filter -> {
                    val presenter = remember(current) {
                        FilterPresenter(postApi, tokenStorage, current.tab, current.initialFilter)
                    }
                    FilterScreen(
                        presenter = presenter,
                        onClose = { screen = AppScreen.Home() },
                        onApply = { filter ->
                            screen = AppScreen.Home()
                            scope.launch { timelinePresenter.applyFilter(filter) }
                        },
                        onSessionExpired = { screen = AppScreen.Login() },
                    )
                }
                AppScreen.Settings -> {
                    val presenter = remember {
                        SettingsPresenter(accountApi, tokenStorage)
                    }
                    SettingsScreen(
                        presenter = presenter,
                        onBack = { screen = AppScreen.Home() },
                        onLoggedOutOrDeleted = {
                            campusMapPresenter.reset()
                            timelinePresenter.reset()
                            searchPresenter.reset()
                            dmListPresenter.reset()
                            calendarPresenter.reset()
                            screen = AppScreen.Login()
                        },
                    )
                }
                is AppScreen.FacilityPost -> {
                    val presenter = remember(current) {
                        FacilityPostPresenter(
                            api = facilityApi,
                            tokenStorage = tokenStorage,
                            initialOutdoor = current.initialOutdoor,
                            initialBuildingId = current.initialBuildingId,
                            initialFloorNumber = current.initialFloorNumber,
                        )
                    }
                    FacilityPostScreen(
                        presenter = presenter,
                        onBack = { screen = AppScreen.Home(HomeTab.MAP) },
                        onSubmitted = {
                            screen = AppScreen.Home(HomeTab.MAP)
                            scope.launch { campusMapPresenter.refreshCurrentSchedules() }
                        },
                        onSessionExpired = { screen = AppScreen.Login() },
                    )
                }
                is AppScreen.SearchFilter -> {
                    val presenter = remember(current) {
                        FilterPresenter(postApi, tokenStorage, TimelineTab.ALL, current.initialFilter)
                    }
                    FilterScreen(
                        presenter = presenter,
                        onClose = { screen = AppScreen.Home(HomeTab.SEARCH) },
                        onApply = { filter ->
                            screen = AppScreen.Home(HomeTab.SEARCH)
                            scope.launch { searchPresenter.applyFilter(filter) }
                        },
                        onSessionExpired = { screen = AppScreen.Login() },
                    )
                }
                is AppScreen.DmChat -> {
                    val presenter = remember(current.roomId, current.partnerUserId) {
                        DmChatPresenter(
                            initialRoomId = current.roomId,
                            initialPartnerUserId = current.partnerUserId,
                            api = dmApi,
                            tokenStorage = tokenStorage,
                            mediaPicker = mediaPicker,
                        )
                    }
                    DmChatScreen(
                        presenter = presenter,
                        onBack = {
                            dmRefreshSignal++
                            screen = AppScreen.Home(current.returnTab)
                        },
                        onSessionExpired = { screen = AppScreen.Login() },
                    )
                }
                is AppScreen.ScheduleEditor -> {
                    val presenter = remember(current) {
                        ScheduleEditorPresenter(
                            api = calendarApi,
                            tokenStorage = tokenStorage,
                            scheduleId = current.scheduleId,
                            initialDate = current.initialDate,
                        )
                    }
                    ScheduleEditorScreen(
                        presenter = presenter,
                        onClose = { screen = AppScreen.Home(HomeTab.CALENDAR) },
                        onSavedOrDeleted = {
                            screen = AppScreen.Home(HomeTab.CALENDAR)
                            scope.launch { calendarPresenter.refresh() }
                        },
                        onSessionExpired = { screen = AppScreen.Login() },
                    )
                }
            }
        }
    }
}
