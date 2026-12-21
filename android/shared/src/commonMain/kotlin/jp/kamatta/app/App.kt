package jp.kamatta.app

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import coil3.ImageLoader
import coil3.annotation.ExperimentalCoilApi
import coil3.compose.setSingletonImageLoaderFactory
import coil3.network.CacheStrategy
import coil3.network.ktor3.KtorNetworkFetcherFactory
import coil3.request.CachePolicy
import io.ktor.client.HttpClient
import jp.kamatta.app.data.HttpAccountApi
import jp.kamatta.app.data.HttpCalendarApi
import jp.kamatta.app.data.HttpDmApi
import jp.kamatta.app.data.HttpEventApi
import jp.kamatta.app.data.HttpFacilityApi
import jp.kamatta.app.data.HttpPostApi
import jp.kamatta.app.data.HttpSearchApi
import jp.kamatta.app.data.HttpSocialApi
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.data.ReportTargetKind
import jp.kamatta.app.data.httpClientEngineFactory
import jp.kamatta.app.platform.PlatformContext
import jp.kamatta.app.platform.createGoogleSignInProvider
import jp.kamatta.app.platform.createMediaPicker
import jp.kamatta.app.platform.createTokenStorage
import jp.kamatta.app.ui.CalendarPresenter
import jp.kamatta.app.ui.CalendarScreen
import jp.kamatta.app.ui.CampusMapPresenter
import jp.kamatta.app.ui.CampusMapScreen
import jp.kamatta.app.ui.DmChatPresenter
import jp.kamatta.app.ui.DmChatScreen
import jp.kamatta.app.ui.DmListPresenter
import jp.kamatta.app.ui.DmListScreen
import jp.kamatta.app.ui.EventDetailPresenter
import jp.kamatta.app.ui.EventDetailScreen
import jp.kamatta.app.ui.EventEditorPresenter
import jp.kamatta.app.ui.EventEditorScreen
import jp.kamatta.app.ui.EventListPresenter
import jp.kamatta.app.ui.EventListScreen
import jp.kamatta.app.ui.FacilityPostPresenter
import jp.kamatta.app.ui.FacilityPostScreen
import jp.kamatta.app.ui.FilterPresenter
import jp.kamatta.app.ui.FilterScreen
import jp.kamatta.app.ui.FollowListPresenter
import jp.kamatta.app.ui.FollowListScreen
import jp.kamatta.app.ui.FollowListTab
import jp.kamatta.app.ui.HomePlaceholderScreen
import jp.kamatta.app.ui.HomeTab
import jp.kamatta.app.ui.KamattaTheme
import jp.kamatta.app.ui.ProvideTopBarActions
import jp.kamatta.app.ui.KamattaToast
import jp.kamatta.app.ui.KamattaColors
import jp.kamatta.app.ui.KamattaBottomNav
import jp.kamatta.app.ui.LocalApiBaseUrl
import jp.kamatta.app.ui.LoginPresenter
import jp.kamatta.app.ui.LoginScreen
import jp.kamatta.app.ui.NotificationsPresenter
import jp.kamatta.app.ui.NotificationsScreen
import jp.kamatta.app.ui.PostComposerPresenter
import jp.kamatta.app.ui.PostComposerScreen
import jp.kamatta.app.ui.PostDetailPresenter
import jp.kamatta.app.ui.PostDetailScreen
import jp.kamatta.app.ui.ProfileEditPresenter
import jp.kamatta.app.ui.ProfileEditScreen
import jp.kamatta.app.ui.ProfilePresenter
import jp.kamatta.app.ui.ProfileScreen
import jp.kamatta.app.ui.ProfileTab
import jp.kamatta.app.ui.RegisterPresenter
import jp.kamatta.app.ui.RegisterScreen
import jp.kamatta.app.ui.ReportPresenter
import jp.kamatta.app.ui.ReportScreen
import jp.kamatta.app.ui.ScheduleEditorPresenter
import jp.kamatta.app.ui.ScheduleEditorScreen
import jp.kamatta.app.ui.SearchPresenter
import jp.kamatta.app.ui.SearchScreen
import jp.kamatta.app.ui.SessionPresenter
import jp.kamatta.app.ui.SessionStartResult
import jp.kamatta.app.ui.SettingsPresenter
import jp.kamatta.app.ui.SettingsScreen
import jp.kamatta.app.ui.TimelinePresenter
import jp.kamatta.app.ui.TimelineTab
import jp.kamatta.app.ui.UserProfilePresenter
import jp.kamatta.app.ui.UserProfileScreen
import jp.kamatta.app.ui.UserProfileTab
import kotlinx.coroutines.launch
import kotlin.reflect.KClass

internal sealed interface AppScreen {
    data object CheckingSession : AppScreen
    data class Login(val initialMessage: String? = null) : AppScreen
    data object Register : AppScreen
    data class Home(val initialTab: HomeTab = HomeTab.TIMELINE) : AppScreen
    data object PostComposer : AppScreen
    data class PostDetail(val postId: Long, val returnTo: AppScreen? = null) : AppScreen

    // 交流(sd19・20・21・22・16・06)。returnTo は「戻る」で戻る画面
    data class Profile(val initialTab: ProfileTab = ProfileTab.POSTS) : AppScreen
    data object ProfileEdit : AppScreen
    data class FollowList(val userId: Long, val tab: FollowListTab, val returnTo: AppScreen) : AppScreen
    data class UserProfile(
        val userId: Long,
        val returnTo: AppScreen,
        val initialTab: UserProfileTab = UserProfileTab.POSTS,
    ) : AppScreen
    /** sd16 通知。returnTo は通知ベルを押した画面(戻るでそこへ帰る)。 */
    data class Notifications(val returnTo: AppScreen = Home()) : AppScreen
    data class Report(val kind: ReportTargetKind, val targetId: Long, val returnTo: AppScreen) : AppScreen
    data class Filter(val tab: TimelineTab, val initialFilter: PostFilter) : AppScreen
    /** sd23 設定。プロフィールの歯車から開くので、戻る先は開いたプロフィール。 */
    data class Settings(val returnTo: AppScreen = Profile()) : AppScreen
    /** sd08 イベント詳細。returnTo は「戻る」で戻る画面。 */
    data class EventDetail(val eventId: Long, val returnTo: AppScreen) : AppScreen
    /** sd09 イベント投稿・編集。eventId が null なら新規。 */
    data class EventEditor(val eventId: Long?, val returnTo: AppScreen) : AppScreen
    /** sd10 絞り込み(イベント一覧から: sd07-29〜30)。 */
    data class EventFilter(
        val initialFilter: PostFilter,
        val participatingOnly: Boolean = false,
    ) : AppScreen
    /** sd11 カレンダー画面(イベント一覧の上部または検索の「次の予定」から開く)。 */
    data class Calendar(val returnTo: AppScreen = AppScreen.Home(HomeTab.EVENTS)) : AppScreen
    data class FacilityPost(
        val initialOutdoor: Boolean = false,
        val initialBuildingId: Long? = null,
        val initialFloorNumber: Int? = null,
    ) : AppScreen
    data class SearchFilter(val initialFilter: PostFilter) : AppScreen
    data class DmChat(
        val roomId: Long? = null,
        val partnerUserId: Long? = null,
        val returnTo: AppScreen = AppScreen.Home(HomeTab.DM),
    ) : AppScreen
    data class ScheduleEditor(
        val scheduleId: Long? = null,
        val initialDate: String,
        val returnTo: AppScreen = AppScreen.Calendar(),
    ) : AppScreen
}

/** 通知ベルで開く通知画面。戻る先はベルを押した画面。通知画面の上で押したときはそのまま。 */
internal fun notificationsFrom(current: AppScreen): AppScreen =
    if (current is AppScreen.Notifications) current else AppScreen.Notifications(returnTo = current)

/** 画面の「戻る」先。決まった戻る先を持たない画面(ホーム・ログインなど)は null。 */
internal fun AppScreen.returnTarget(): AppScreen? = when (this) {
    is AppScreen.PostDetail -> returnTo
    is AppScreen.FollowList -> returnTo
    is AppScreen.UserProfile -> returnTo
    is AppScreen.Notifications -> returnTo
    is AppScreen.Report -> returnTo
    is AppScreen.Settings -> returnTo
    is AppScreen.EventDetail -> returnTo
    is AppScreen.EventEditor -> returnTo
    is AppScreen.Calendar -> returnTo
    is AppScreen.DmChat -> returnTo
    is AppScreen.ScheduleEditor -> returnTo
    else -> null
}

/** [screen] から戻る先をたどって [target] に着くか([screen] 自身も含む)。 */
internal fun returnChainContains(screen: AppScreen, target: AppScreen): Boolean {
    var cursor: AppScreen? = screen
    while (cursor != null) {
        if (cursor == target) return true
        cursor = cursor.returnTarget()
    }
    return false
}

/** 画面を離れるときに読み直すもの(戻る・下部ナビで同じものを使う)。 */
internal enum class LeaveRefresh {
    /** タイムライン(投稿詳細から離れたとき)。 */
    TIMELINE,

    /** イベント一覧(イベント詳細から離れたとき)。 */
    EVENT_LIST,

    /** DM 一覧(DM トークから離れたとき)。 */
    DM_LIST,

    /** 学内マップの予定(マップに着いたとき)。 */
    MAP_SCHEDULES,

    /** カレンダー(カレンダーに着いたとき)。 */
    CALENDAR,

    /** 検索の発見(検索に着いたとき。結果を出している間は読み直さない)。 */
    SEARCH_DISCOVER,
}

/**
 * 下部ナビで [from] からタブ [tab] へ移るときの読み直し。戻るボタンでの後始末(投稿詳細はタイムライン、イベント詳細は
 * イベント一覧、DM トークは DM 一覧)と、着いた先の読み直し(マップの予定・検索の発見)を同じにする。
 * ホームのタブどうしの切り替えは今までどおり何もしない。
 */
internal fun bottomNavRefreshes(from: AppScreen, tab: HomeTab): Set<LeaveRefresh> {
    if (from is AppScreen.Home) return emptySet()
    return leaveRefreshes(from, AppScreen.Home(tab))
}

/** [from] を離れて [dest] に着くときの読み直し。イベント詳細の「戻る」(backFromDetail)と下部ナビで使う。 */
internal fun leaveRefreshes(from: AppScreen, dest: AppScreen): Set<LeaveRefresh> = buildSet {
    when (from) {
        is AppScreen.PostDetail -> add(LeaveRefresh.TIMELINE)
        is AppScreen.EventDetail -> add(LeaveRefresh.EVENT_LIST)
        is AppScreen.DmChat -> add(LeaveRefresh.DM_LIST)
        else -> Unit
    }
    when {
        dest == AppScreen.Home(HomeTab.MAP) -> add(LeaveRefresh.MAP_SCHEDULES)
        dest is AppScreen.Calendar -> add(LeaveRefresh.CALENDAR)
        dest == AppScreen.Home(HomeTab.SEARCH) -> add(LeaveRefresh.SEARCH_DISCOVER)
    }
}

/**
 * 通知ベルで離れた画面の Presenter を、画面ごとに預かる。通知画面から戻ったとき、同じ Presenter を使い直して
 * 入力中の文字(DM・コメント)や未保存の編集(プロフィール編集)を残す。
 * ベルを何度たどっても(DM トーク → ベル → 通知 → 投稿詳細 → ベル)、戻る道が残っている画面の分は残す。
 * 預けた画面が戻る先のどこにも無くなったら(下部ナビで別のタブへ移った・戻って通り過ぎたなど)、その分だけ捨てる。
 */
internal class ParkedPresenters {
    private var active: Pair<AppScreen, Any>? = null
    private val parked = mutableMapOf<AppScreen, Any>()

    /** いま表示している画面とその Presenter を覚える。 */
    fun setActive(screen: AppScreen, presenter: Any) {
        active = screen to presenter
    }

    /** [current] を離れる前に、その Presenter を預ける(覚えている画面が [current] でなければ何も預けない)。 */
    fun park(current: AppScreen) {
        val (screen, presenter) = active?.takeIf { it.first == current } ?: return
        parked[screen] = presenter
    }

    /** [screen] に預けた [type] の Presenter があれば取り出す(取り出したらその画面の預かりは空になる)。 */
    fun <T : Any> take(screen: AppScreen, type: KClass<T>): T? {
        val presenter = parked[screen] ?: return null
        if (!type.isInstance(presenter)) return null
        parked.remove(screen)
        @Suppress("UNCHECKED_CAST")
        return presenter as T
    }

    /** 預けた画面のうち、[current] から戻る先をたどって着けないものを捨てる。 */
    fun discardUnreachable(current: AppScreen) {
        parked.keys.removeAll { key -> !returnChainContains(current, key) }
    }

    /** ログイン・ログアウトで全部捨てる。 */
    fun clear() {
        active = null
        parked.clear()
    }
}

@OptIn(ExperimentalCoilApi::class)
private fun buildKamattaImageLoader(coilContext: coil3.PlatformContext): ImageLoader =
    ImageLoader.Builder(coilContext)
        .components {
            add(
                KtorNetworkFetcherFactory(
                    httpClient = { HttpClient(httpClientEngineFactory()) },
                    cacheStrategy = { CacheStrategy.DEFAULT },
                ),
            )
        }
        .diskCachePolicy(CachePolicy.DISABLED)
        .build()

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
    // ADR-0095: Android(OkHttp)・iOS(Darwin)共通の Ktor エンジンで画像を取得する。
    // 署名付き閲覧 URL には有効期限があるためディスクキャッシュは無効にし、永続化しない。
    setSingletonImageLoaderFactory(::buildKamattaImageLoader)

    val accountApi = remember(apiBaseUrl) { HttpAccountApi(apiBaseUrl) }
    val postApi = remember(apiBaseUrl) { HttpPostApi(apiBaseUrl) }
    val socialApi = remember(apiBaseUrl) { HttpSocialApi(apiBaseUrl) }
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
    val eventApi = remember(apiBaseUrl) { HttpEventApi(apiBaseUrl) }
    // イベントタブの並び順・絞り込みを保つため App 直下に置く。ログイン・新規登録・ログアウトで reset() する。
    val eventListPresenter = remember(eventApi, tokenStorage) { EventListPresenter(eventApi, tokenStorage) }
    var eventListRefreshSignal by remember { mutableIntStateOf(0) }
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
    // sd03-9: 未読の DM の目印(下部ナビの DM の赤い丸)。タイムラインと DM 一覧の取得結果で更新する
    var hasUnreadDm by remember { mutableStateOf(false) }
    // sd06-28: 通報を受け付けたことを元の画面の上に短く出す
    var toastMessage by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(toastMessage) {
        if (toastMessage != null) {
            kotlinx.coroutines.delay(2500)
            toastMessage = null
        }
    }
    val scope = rememberCoroutineScope()
    // 通知ベルで離れた画面の Presenter(戻ったときに入力中の文字などを残す)
    val parkedPresenters = remember { ParkedPresenters() }
    LaunchedEffect(screen) { parkedPresenters.discardUnreachable(screen) }
    // 画面を離れるときの読み直し(イベント詳細の戻る・下部ナビ)
    val runLeaveRefreshes: (Set<LeaveRefresh>) -> Unit = { refreshes ->
        if (LeaveRefresh.TIMELINE in refreshes) timelineRefreshSignal++
        if (LeaveRefresh.EVENT_LIST in refreshes) eventListRefreshSignal++
        if (LeaveRefresh.DM_LIST in refreshes) dmRefreshSignal++
        if (LeaveRefresh.MAP_SCHEDULES in refreshes) {
            scope.launch { campusMapPresenter.refreshCurrentSchedules() }
        }
        if (LeaveRefresh.CALENDAR in refreshes) {
            scope.launch { calendarPresenter.refresh() }
        }
        if (LeaveRefresh.SEARCH_DISCOVER in refreshes && !searchPresenter.state.value.isShowingResults) {
            scope.launch { searchPresenter.loadDiscover() }
        }
    }

    LaunchedEffect(accountApi, tokenStorage) {
        val presenter = SessionPresenter(accountApi, tokenStorage)
        screen = when (val result = presenter.checkInitialSession()) {
            is SessionStartResult.LoggedIn -> AppScreen.Home()
            is SessionStartResult.RequireLogin -> AppScreen.Login(result.initialMessage)
        }
    }

    CompositionLocalProvider(LocalApiBaseUrl provides apiBaseUrl) {
        KamattaTheme {
        ProvideTopBarActions(
            // sd19-1: 左上の丸いプロフィールボタン / sd16-1: 右上の通知ベル
            onOpenProfile = { screen = AppScreen.Profile() },
            onOpenNotifications = {
                parkedPresenters.park(screen)
                screen = notificationsFrom(screen)
            },
        ) {
        Surface(
            color = KamattaColors.Background,
            modifier = Modifier.fillMaxSize().safeDrawingPadding(),
        ) {
            val nav = bottomNavFor(screen)
            Column(modifier = Modifier.fillMaxSize()) {
            Box(modifier = Modifier.fillMaxWidth().weight(1f)) {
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
                                eventListPresenter.reset()
                                searchPresenter.reset()
                                dmListPresenter.reset()
                                calendarPresenter.reset()
                                parkedPresenters.clear()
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
                                eventListPresenter.reset()
                                searchPresenter.reset()
                                dmListPresenter.reset()
                                calendarPresenter.reset()
                                parkedPresenters.clear()
                                screen = AppScreen.Home()
                            },
                            onBackToLogin = { screen = AppScreen.Login() },
                        )
                    }
                    is AppScreen.Home -> {
                        HomePlaceholderScreen(
                            selectedTab = current.initialTab,
                            timelinePresenter = timelinePresenter,
                            timelineRefreshSignal = timelineRefreshSignal,
                            onOpenFilter = { tab, filter -> screen = AppScreen.Filter(tab, filter) },
                            onOpenComposer = { screen = AppScreen.PostComposer },
                            onOpenPostDetail = { postId -> screen = AppScreen.PostDetail(postId) },
                            onSessionExpired = { screen = AppScreen.Login() },
                            onUnreadDmChanged = { hasUnreadDm = it },
                            onOpenUserProfile = { userId ->
                                screen = AppScreen.UserProfile(userId, AppScreen.Home(HomeTab.TIMELINE))
                            },
                            onReportPost = { postId ->
                                screen = AppScreen.Report(
                                    ReportTargetKind.POST,
                                    postId,
                                    AppScreen.Home(HomeTab.TIMELINE),
                                )
                            },
                            onOpenCalendar = {
                                screen = AppScreen.Calendar(returnTo = AppScreen.Home(HomeTab.EVENTS))
                            },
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
                                    onOpenEventDetail = { id ->
                                        screen = AppScreen.EventDetail(id, AppScreen.Home(HomeTab.MAP))
                                    },
                                    onEditEvent = { id ->
                                        screen = AppScreen.EventEditor(id, AppScreen.Home(HomeTab.MAP))
                                    },
                                    // sd13 ref イベントの削除(sd40)。結果はマップに出し、予定を読み直す
                                    onDeleteEvent = { id ->
                                        scope.launch {
                                            val deleted = eventListPresenter.deleteEvent(id)
                                            campusMapPresenter.showNotice(
                                                if (deleted) "イベントを削除しました" else "イベントを削除できませんでした",
                                            )
                                            campusMapPresenter.refreshCurrentSchedules()
                                        }
                                    },
                                )
                            },
                            eventsTabContent = {
                                EventListScreen(
                                    presenter = eventListPresenter,
                                    refreshSignal = eventListRefreshSignal,
                                    onOpenFilter = { filter ->
                                        screen = AppScreen.EventFilter(
                                            initialFilter = filter,
                                            participatingOnly = eventListPresenter.state.value.participatingOnly,
                                        )
                                    },
                                    onOpenDetail = { id ->
                                        screen = AppScreen.EventDetail(id, AppScreen.Home(HomeTab.EVENTS))
                                    },
                                    onOpenEditor = { id ->
                                        screen = AppScreen.EventEditor(id, AppScreen.Home(HomeTab.EVENTS))
                                    },
                                    onReportEvent = { id ->
                                        screen = AppScreen.Report(
                                            ReportTargetKind.EVENT,
                                            id,
                                            AppScreen.Home(HomeTab.EVENTS),
                                        )
                                    },
                                    onSessionExpired = { screen = AppScreen.Login() },
                                )
                            },
                            searchTabContent = {
                                SearchScreen(
                                    presenter = searchPresenter,
                                    onOpenPostDetail = { postId ->
                                        screen = AppScreen.PostDetail(postId, AppScreen.Home(HomeTab.SEARCH))
                                    },
                                    onOpenUserProfile = { userId ->
                                        screen = AppScreen.UserProfile(userId, AppScreen.Home(HomeTab.SEARCH))
                                    },
                                    onOpenEventDetail = { eventId ->
                                        screen = AppScreen.EventDetail(eventId, AppScreen.Home(HomeTab.SEARCH))
                                    },
                                    onReportPost = { postId ->
                                        screen = AppScreen.Report(
                                            ReportTargetKind.POST,
                                            postId,
                                            AppScreen.Home(HomeTab.SEARCH),
                                        )
                                    },
                                    onStartDm = { partnerId ->
                                        screen = AppScreen.DmChat(
                                            partnerUserId = partnerId,
                                            returnTo = AppScreen.Home(HomeTab.SEARCH),
                                        )
                                    },
                                    onOpenFilter = { filter -> screen = AppScreen.SearchFilter(filter) },
                                    onOpenNextSchedule = { next ->
                                        searchPresenter.openNextSchedule(
                                            item = next,
                                            onOpenEventDetail = { eventId ->
                                                screen = AppScreen.EventDetail(
                                                    eventId,
                                                    AppScreen.Home(HomeTab.SEARCH),
                                                )
                                            },
                                            onOpenCalendar = { date, scheduleId ->
                                                scope.launch {
                                                    calendarPresenter.openOnDate(date, scheduleId)
                                                }
                                                screen = AppScreen.Calendar(returnTo = AppScreen.Home(HomeTab.SEARCH))
                                            },
                                        )
                                    },
                                    onSessionExpired = { screen = AppScreen.Login() },
                                )
                            },
                            dmTabContent = { onUnreadDmChanged ->
                                DmListScreen(
                                    presenter = dmListPresenter,
                                    refreshSignal = dmRefreshSignal,
                                    onOpenRoom = { roomId ->
                                        screen = AppScreen.DmChat(
                                            roomId = roomId,
                                            returnTo = AppScreen.Home(HomeTab.DM),
                                        )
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
                            parkedPresenters.take(current, PostDetailPresenter::class)
                                ?: PostDetailPresenter(current.postId, postApi, tokenStorage)
                        }
                        SideEffect { parkedPresenters.setActive(current, presenter) }
                        PostDetailScreen(
                            presenter = presenter,
                            onBack = {
                                timelineRefreshSignal++
                                screen = current.returnTo ?: AppScreen.Home()
                            },
                            onPostDeleted = {
                                timelineRefreshSignal++
                                screen = current.returnTo ?: AppScreen.Home()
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
                    is AppScreen.Settings -> {
                        val presenter = remember {
                            SettingsPresenter(accountApi, tokenStorage)
                        }
                        SettingsScreen(
                            presenter = presenter,
                            // プロフィールの歯車から開くので、開いたプロフィールへ戻る
                            onBack = { screen = current.returnTo },
                            onLoggedOutOrDeleted = {
                                campusMapPresenter.reset()
                                timelinePresenter.reset()
                                eventListPresenter.reset()
                                searchPresenter.reset()
                                dmListPresenter.reset()
                                calendarPresenter.reset()
                                parkedPresenters.clear()
                                screen = AppScreen.Login()
                            },
                        )
                    }
                    is AppScreen.EventDetail -> {
                        val presenter = remember(current.eventId) {
                            parkedPresenters.take(current, EventDetailPresenter::class)
                                ?: EventDetailPresenter(current.eventId, eventApi, tokenStorage)
                        }
                        SideEffect { parkedPresenters.setActive(current, presenter) }
                        val backFromDetail: () -> Unit = {
                            screen = current.returnTo
                            runLeaveRefreshes(leaveRefreshes(current, current.returnTo))
                        }
                        EventDetailScreen(
                            presenter = presenter,
                            onBack = backFromDetail,
                            onOpenEditor = { id -> screen = AppScreen.EventEditor(id, current) },
                            onReportEvent = { id ->
                                screen = AppScreen.Report(ReportTargetKind.EVENT, id, current)
                            },
                            onReportQuestion = { questionId ->
                                screen = AppScreen.Report(ReportTargetKind.QUESTION, questionId, current)
                            },
                            onDeleted = {
                                if (current.returnTo !is AppScreen.Calendar) {
                                    scope.launch { calendarPresenter.refresh() }
                                }
                                backFromDetail()
                            },
                            onSessionExpired = { screen = AppScreen.Login() },
                        )
                    }
                    is AppScreen.EventEditor -> {
                        val presenter = remember(current) {
                            EventEditorPresenter(
                                eventId = current.eventId,
                                eventApi = eventApi,
                                facilityApi = facilityApi,
                                postApi = postApi,
                                tokenStorage = tokenStorage,
                                mediaPicker = mediaPicker,
                            )
                        }
                        // sd09-65: 前の画面へ戻る
                        val back = {
                            screen = current.returnTo
                        }
                        EventEditorScreen(
                            presenter = presenter,
                            onBack = back,
                            onSaved = {
                                eventListRefreshSignal++
                                val dest = current.returnTo
                                if (dest == AppScreen.Home(HomeTab.MAP)) {
                                    scope.launch { campusMapPresenter.refreshCurrentSchedules() }
                                } else if (
                                    dest is AppScreen.Calendar ||
                                    (dest as? AppScreen.EventDetail)?.returnTo is AppScreen.Calendar
                                ) {
                                    scope.launch { calendarPresenter.refresh() }
                                }
                                back()
                            },
                            onSessionExpired = { screen = AppScreen.Login() },
                        )
                    }
                    is AppScreen.Calendar -> {
                        CalendarScreen(
                            presenter = calendarPresenter,
                            onBack = { screen = current.returnTo },
                            onAddSchedule = { initialDate ->
                                screen = AppScreen.ScheduleEditor(
                                    scheduleId = null,
                                    initialDate = initialDate,
                                    returnTo = current,
                                )
                            },
                            onEditSchedule = { scheduleId ->
                                screen = AppScreen.ScheduleEditor(
                                    scheduleId = scheduleId,
                                    initialDate = calendarPresenter.state.value.selectedDate.toIsoDate(),
                                    returnTo = current,
                                )
                            },
                            onOpenEventDetail = { eventId ->
                                screen = AppScreen.EventDetail(eventId, current)
                            },
                            onSessionExpired = { screen = AppScreen.Login() },
                        )
                    }
                    is AppScreen.EventFilter -> {
                        val presenter = remember(current) {
                            FilterPresenter(
                                api = postApi,
                                tokenStorage = tokenStorage,
                                tab = null,
                                initialFilter = current.initialFilter,
                                eventApi = eventApi,
                                participatingOnly = current.participatingOnly,
                            )
                        }
                        FilterScreen(
                            presenter = presenter,
                            onClose = { screen = AppScreen.Home(HomeTab.EVENTS) },
                            onApply = { filter ->
                                screen = AppScreen.Home(HomeTab.EVENTS)
                                scope.launch { eventListPresenter.applyFilter(filter) }
                            },
                            onSessionExpired = { screen = AppScreen.Login() },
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
                            parkedPresenters.take(current, DmChatPresenter::class) ?: DmChatPresenter(
                                initialRoomId = current.roomId,
                                initialPartnerUserId = current.partnerUserId,
                                api = dmApi,
                                tokenStorage = tokenStorage,
                                mediaPicker = mediaPicker,
                            )
                        }
                        SideEffect { parkedPresenters.setActive(current, presenter) }
                        DmChatScreen(
                            presenter = presenter,
                            onBack = {
                                dmRefreshSignal++
                                screen = current.returnTo
                            },
                            onReportMessage = { messageId ->
                                val returnScreen = current.copy(
                                    roomId = presenter.state.value.roomId ?: current.roomId,
                                )
                                screen = AppScreen.Report(
                                    ReportTargetKind.DIRECT_MESSAGE,
                                    messageId,
                                    returnScreen,
                                )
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
                            onClose = { screen = current.returnTo },
                            onSavedOrDeleted = {
                                screen = current.returnTo
                                scope.launch { calendarPresenter.refresh() }
                            },
                            onSessionExpired = { screen = AppScreen.Login() },
                        )
                    }
                    is AppScreen.Profile -> {
                        val presenter = remember(current) {
                            ProfilePresenter(
                                socialApi = socialApi,
                                postApi = postApi,
                                eventApi = eventApi,
                                tokenStorage = tokenStorage,
                                initialTab = current.initialTab,
                            )
                        }
                        val profileReturnTarget = { AppScreen.Profile(presenter.state.value.selectedTab) }
                        ProfileScreen(
                            presenter = presenter,
                            refreshSignal = 0,
                            onBack = { screen = AppScreen.Home() },
                            onOpenSettings = { screen = AppScreen.Settings(returnTo = profileReturnTarget()) },
                            onOpenProfileEdit = { screen = AppScreen.ProfileEdit },
                            onOpenFollowList = { userId, tab ->
                                screen = AppScreen.FollowList(userId, tab, profileReturnTarget())
                            },
                            onOpenPostDetail = { postId ->
                                screen = AppScreen.PostDetail(postId, profileReturnTarget())
                            },
                            onOpenUserProfile = { userId ->
                                screen = AppScreen.UserProfile(userId, profileReturnTarget())
                            },
                            onOpenEventDetail = { eventId ->
                                screen = AppScreen.EventDetail(eventId, AppScreen.Profile(ProfileTab.EVENTS))
                            },
                            onEditEvent = { eventId ->
                                screen = AppScreen.EventEditor(eventId, AppScreen.Profile(ProfileTab.EVENTS))
                            },
                            onReportEvent = { eventId ->
                                screen = AppScreen.Report(
                                    ReportTargetKind.EVENT,
                                    eventId,
                                    AppScreen.Profile(ProfileTab.EVENTS),
                                )
                            },
                            onEventDeleted = {
                                eventListRefreshSignal++
                                scope.launch { calendarPresenter.refresh() }
                            },
                            onSessionExpired = { screen = AppScreen.Login() },
                        )
                    }
                    AppScreen.ProfileEdit -> {
                        val presenter = remember {
                            parkedPresenters.take(current, ProfileEditPresenter::class)
                                ?: ProfileEditPresenter(socialApi, tokenStorage, mediaPicker)
                        }
                        SideEffect { parkedPresenters.setActive(current, presenter) }
                        ProfileEditScreen(
                            presenter = presenter,
                            onBack = { screen = AppScreen.Profile() },
                            // sd20-27: 保存したらプロフィール画面へ
                            onSaved = { screen = AppScreen.Profile() },
                            onSessionExpired = { screen = AppScreen.Login() },
                        )
                    }
                    is AppScreen.FollowList -> {
                        val presenter = remember(current) {
                            FollowListPresenter(current.userId, current.tab, socialApi, postApi, tokenStorage)
                        }
                        FollowListScreen(
                            presenter = presenter,
                            onBack = { screen = current.returnTo },
                            onOpenUserProfile = { userId -> screen = AppScreen.UserProfile(userId, current) },
                            onSessionExpired = { screen = AppScreen.Login() },
                        )
                    }
                    is AppScreen.UserProfile -> {
                        val presenter = remember(current) {
                            UserProfilePresenter(
                                targetUserId = current.userId,
                                socialApi = socialApi,
                                postApi = postApi,
                                eventApi = eventApi,
                                tokenStorage = tokenStorage,
                                initialTab = current.initialTab,
                            )
                        }
                        val userProfileReturnTarget = {
                            current.copy(initialTab = presenter.state.value.selectedTab)
                        }
                        UserProfileScreen(
                            presenter = presenter,
                            onBack = { screen = current.returnTo },
                            onOpenFollowList = { userId, tab ->
                                screen = AppScreen.FollowList(userId, tab, userProfileReturnTarget())
                            },
                            onOpenPostDetail = { postId ->
                                screen = AppScreen.PostDetail(postId, userProfileReturnTarget())
                            },
                            onOpenEventDetail = { eventId ->
                                screen = AppScreen.EventDetail(
                                    eventId,
                                    current.copy(initialTab = UserProfileTab.EVENTS),
                                )
                            },
                            onEditEvent = { eventId ->
                                screen = AppScreen.EventEditor(
                                    eventId,
                                    current.copy(initialTab = UserProfileTab.EVENTS),
                                )
                            },
                            onOpenDm = { userId ->
                                screen = AppScreen.DmChat(
                                    partnerUserId = userId,
                                    returnTo = userProfileReturnTarget(),
                                )
                            },
                            onOpenReportUser = { userId ->
                                screen = AppScreen.Report(
                                    ReportTargetKind.USER,
                                    userId,
                                    userProfileReturnTarget(),
                                )
                            },
                            onOpenReportPost = { postId ->
                                screen = AppScreen.Report(
                                    ReportTargetKind.POST,
                                    postId,
                                    userProfileReturnTarget(),
                                )
                            },
                            onOpenReportEvent = { eventId ->
                                screen = AppScreen.Report(
                                    ReportTargetKind.EVENT,
                                    eventId,
                                    current.copy(initialTab = UserProfileTab.EVENTS),
                                )
                            },
                            onEventDeleted = {
                                eventListRefreshSignal++
                                scope.launch { calendarPresenter.refresh() }
                            },
                            onSessionExpired = { screen = AppScreen.Login() },
                        )
                    }
                    is AppScreen.Notifications -> {
                        val presenter = remember { NotificationsPresenter(socialApi, tokenStorage) }
                        NotificationsScreen(
                            presenter = presenter,
                            // ベルを押した画面へ戻る(預けた Presenter があればその画面で使い直す)
                            onBack = { screen = current.returnTo },
                            onOpenPostDetail = { postId ->
                                screen = AppScreen.PostDetail(postId, current)
                            },
                            onOpenUserProfile = { userId ->
                                screen = AppScreen.UserProfile(userId, current)
                            },
                            onOpenEventDetail = { eventId ->
                                screen = AppScreen.EventDetail(eventId, current)
                            },
                            onSessionExpired = { screen = AppScreen.Login() },
                        )
                    }
                    is AppScreen.Report -> {
                        val presenter = remember(current) {
                            ReportPresenter(current.kind, current.targetId, socialApi, tokenStorage)
                        }
                        ReportScreen(
                            presenter = presenter,
                            onClose = { screen = current.returnTo },
                            onSubmitted = {
                                screen = current.returnTo
                                toastMessage = "通報を受け付けました"
                            },
                            onSessionExpired = { screen = AppScreen.Login() },
                        )
                    }
                }
                toastMessage?.let { message ->
                    // sd06-28(fragment_report_done.xml): 元の画面の上に短く出す
                    KamattaToast(
                        message = message,
                        modifier = Modifier.align(Alignment.BottomCenter).padding(bottom = 84.dp),
                    )
                }
            }
            // キーボードが出ている間は下部ナビを隠す(入力欄とキーボードの間に挟まらないように)
            val imeVisible = WindowInsets.ime.getBottom(LocalDensity.current) > 0
            if (nav.visible && !imeVisible) {
                KamattaBottomNav(
                    selected = nav.selected,
                    hasUnreadDm = hasUnreadDm,
                    onSelect = { tab ->
                        // 戻るボタンと同じ後始末をしてからタブへ移る
                        val refreshes = bottomNavRefreshes(screen, tab)
                        screen = AppScreen.Home(tab)
                        runLeaveRefreshes(refreshes)
                    },
                )
            }
            }
        }
        }
        }
    }
}

/** 画面ごとの下部ナビの出し方(レイアウト XML の「選択中のタブ」コメント)。 */
internal data class BottomNavVisibility(val visible: Boolean, val selected: HomeTab?)

private val HiddenNav = BottomNavVisibility(visible = false, selected = null)

/**
 * 下部ナビを出す画面と選択中のタブ。入力中心の画面(投稿作成・イベント投稿・予定の追加・通報・絞り込み・施設の投稿・ログイン)は出さない。
 * プロフィール・設定・通知・フォロー一覧・ユーザープロフィールは出すがどれも選択しない(「選択中のタブ: なし」)。
 * 投稿詳細・イベント詳細・カレンダー・DM トークは開いた元のタブを選ぶ(元がタブでなければレイアウトのタブ)。
 */
internal fun bottomNavFor(screen: AppScreen): BottomNavVisibility {
    fun from(returnTo: AppScreen?, default: HomeTab): BottomNavVisibility = when (returnTo) {
        is AppScreen.Home -> BottomNavVisibility(true, returnTo.initialTab)
        is AppScreen.Profile, AppScreen.ProfileEdit, is AppScreen.FollowList, is AppScreen.UserProfile,
        is AppScreen.Notifications, is AppScreen.Settings,
        -> BottomNavVisibility(true, null)
        is AppScreen.Calendar -> from(returnTo.returnTo, default)
        is AppScreen.EventDetail -> from(returnTo.returnTo, default)
        is AppScreen.PostDetail -> from(returnTo.returnTo, default)
        is AppScreen.DmChat -> from(returnTo.returnTo, default)
        else -> BottomNavVisibility(true, default)
    }
    return when (screen) {
        is AppScreen.Home -> BottomNavVisibility(true, screen.initialTab)
        is AppScreen.PostDetail -> from(screen.returnTo, HomeTab.TIMELINE)
        is AppScreen.EventDetail -> from(screen.returnTo, HomeTab.EVENTS)
        is AppScreen.Calendar -> from(screen.returnTo, HomeTab.EVENTS)
        is AppScreen.DmChat -> from(screen.returnTo, HomeTab.DM)
        is AppScreen.Profile, AppScreen.ProfileEdit, is AppScreen.FollowList, is AppScreen.UserProfile,
        is AppScreen.Notifications, is AppScreen.Settings,
        -> BottomNavVisibility(true, null)
        else -> HiddenNav
    }
}
