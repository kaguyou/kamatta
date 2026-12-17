package jp.kamatta.app

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import jp.kamatta.app.data.HttpAccountApi
import jp.kamatta.app.data.HttpFacilityApi
import jp.kamatta.app.platform.PlatformContext
import jp.kamatta.app.platform.createGoogleSignInProvider
import jp.kamatta.app.platform.createTokenStorage
import jp.kamatta.app.ui.CampusMapPresenter
import jp.kamatta.app.ui.CampusMapScreen
import jp.kamatta.app.ui.FacilityPostPresenter
import jp.kamatta.app.ui.FacilityPostScreen
import jp.kamatta.app.ui.HomePlaceholderScreen
import jp.kamatta.app.ui.HomeTab
import jp.kamatta.app.ui.KamattaTheme
import jp.kamatta.app.ui.LoginPresenter
import jp.kamatta.app.ui.LoginScreen
import jp.kamatta.app.ui.RegisterPresenter
import jp.kamatta.app.ui.RegisterScreen
import jp.kamatta.app.ui.SessionPresenter
import jp.kamatta.app.ui.SessionStartResult
import jp.kamatta.app.ui.SettingsPresenter
import jp.kamatta.app.ui.SettingsScreen
import kotlinx.coroutines.launch

private sealed interface AppScreen {
    data object CheckingSession : AppScreen
    data class Login(val initialMessage: String? = null) : AppScreen
    data object Register : AppScreen
    data class Home(val initialTab: HomeTab = HomeTab.TIMELINE) : AppScreen
    data object Settings : AppScreen
    data class FacilityPost(
        val initialOutdoor: Boolean = false,
        val initialBuildingId: Long? = null,
        val initialFloorNumber: Int? = null,
    ) : AppScreen
}

/**
 * Android / iOS で共有するアプリの起点。
 * 起動時に GET /auth/session を確認し、ログイン済みなら仮ホーム、未ログイン/停止中なら sd01 ログイン画面へ進む。
 */
@Composable
fun App(
    apiBaseUrl: String,
    platformContext: PlatformContext,
    isDebug: Boolean = false,
) {
    val api = remember(apiBaseUrl) { HttpAccountApi(apiBaseUrl) }
    val facilityApi = remember(apiBaseUrl) { HttpFacilityApi(apiBaseUrl) }
    val tokenStorage = remember(platformContext) { createTokenStorage(platformContext) }
    val googleSignIn = remember(platformContext) { createGoogleSignInProvider(platformContext) }
    // ホームのタブを行き来しても選択を保つため App 直下に置く。ログイン・新規登録・ログアウトで reset() する。
    val campusMapPresenter = remember(facilityApi, tokenStorage) {
        CampusMapPresenter(facilityApi, tokenStorage)
    }
    val scope = rememberCoroutineScope()
    var screen by remember { mutableStateOf<AppScreen>(AppScreen.CheckingSession) }

    LaunchedEffect(api, tokenStorage) {
        val presenter = SessionPresenter(api, tokenStorage)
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
                        LoginPresenter(api, tokenStorage, googleSignIn, current.initialMessage)
                    }
                    LoginScreen(
                        presenter = presenter,
                        isDebug = isDebug,
                        onLoginSuccess = {
                            campusMapPresenter.reset()
                            screen = AppScreen.Home()
                        },
                        onNavigateToRegister = { screen = AppScreen.Register },
                    )
                }
                AppScreen.Register -> {
                    val presenter = remember {
                        RegisterPresenter(api, tokenStorage, googleSignIn)
                    }
                    RegisterScreen(
                        presenter = presenter,
                        isDebug = isDebug,
                        onRegisterSuccess = {
                            campusMapPresenter.reset()
                            screen = AppScreen.Home()
                        },
                        onBackToLogin = { screen = AppScreen.Login() },
                    )
                }
                is AppScreen.Home -> {
                    HomePlaceholderScreen(
                        onOpenSettings = { screen = AppScreen.Settings },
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
                    )
                }
                AppScreen.Settings -> {
                    val presenter = remember {
                        SettingsPresenter(api, tokenStorage)
                    }
                    SettingsScreen(
                        presenter = presenter,
                        onBack = { screen = AppScreen.Home() },
                        onLoggedOutOrDeleted = {
                            campusMapPresenter.reset()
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
            }
        }
    }
}
