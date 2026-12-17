package jp.kamatta.app.ui

import jp.kamatta.app.data.AccountApi
import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.LoginResponse
import jp.kamatta.app.data.NotificationKind
import jp.kamatta.app.data.RegisterCheckResponse
import jp.kamatta.app.data.RegisterResponse
import jp.kamatta.app.data.SessionCheckResponse
import jp.kamatta.app.data.StatusResponse
import jp.kamatta.app.data.UpdateNotificationKindResponse
import jp.kamatta.app.data.UpdateNotifyOnResponse
import jp.kamatta.app.data.UserSettingsResponse
import jp.kamatta.app.platform.GoogleSignInProvider
import jp.kamatta.app.platform.GoogleSignInResult
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class InMemoryTokenStorage(private var token: String? = null) : TokenStorage {
    override fun load(): String? = token
    override fun save(token: String) {
        this.token = token
    }
    override fun clear() {
        this.token = null
    }
}

private class FakeGoogleSignIn(var result: GoogleSignInResult) : GoogleSignInProvider {
    override suspend fun signIn(): GoogleSignInResult = result
}

private class FakeAccountApi : AccountApi {
    var sessionResponse: SessionCheckResponse = SessionCheckResponse(status = "no_token")
    var loginResponse: LoginResponse = LoginResponse(status = "not_registered")
    var registerCheckResponse: RegisterCheckResponse = RegisterCheckResponse(status = "unregistered")
    var registerResponse: RegisterResponse = RegisterResponse(status = "success", userId = 1, token = "tok-reg")
    var registerChoiceResponse: RegisterResponse = RegisterResponse(status = "success", userId = 1, token = "tok-choice")
    var settingsResponse: UserSettingsResponse = UserSettingsResponse(
        userId = 1,
        displayName = "田中 太郎",
        userType = "student",
        college = null,
        departmentName = null,
        grade = 2,
        email = "a024c0001@g.neec.ac.jp",
        notifyOn = true,
        disabledNotificationKinds = listOf(1),
    )
    var failWith: Throwable? = null
    var lastLoginIdToken: String? = null
    var lastChoice: String? = null
    var logoutCalled = false
    var deleteCalled = false
    val updatedKinds = mutableListOf<Pair<Int, Boolean>>()
    var lastGlobalNotifyOn: Boolean? = null

    private fun checkFail() {
        failWith?.let { throw it }
    }

    override suspend fun checkSession(token: String?): SessionCheckResponse {
        checkFail()
        return sessionResponse
    }

    override suspend fun login(idToken: String): LoginResponse {
        checkFail()
        lastLoginIdToken = idToken
        return loginResponse
    }

    override suspend fun checkRegistration(idToken: String): RegisterCheckResponse {
        checkFail()
        return registerCheckResponse
    }

    override suspend fun register(idToken: String): RegisterResponse {
        checkFail()
        return registerResponse
    }

    override suspend fun registerWithChoice(idToken: String, choice: String): RegisterResponse {
        checkFail()
        lastChoice = choice
        return registerChoiceResponse
    }

    override suspend fun getSettings(token: String): UserSettingsResponse {
        checkFail()
        return settingsResponse
    }

    override suspend fun updateGlobalNotifications(token: String, notifyOn: Boolean): UpdateNotifyOnResponse {
        checkFail()
        lastGlobalNotifyOn = notifyOn
        return UpdateNotifyOnResponse(notifyOn)
    }

    override suspend fun updateNotificationKind(
        token: String,
        kind: Int,
        enabled: Boolean,
    ): UpdateNotificationKindResponse {
        checkFail()
        updatedKinds.add(kind to enabled)
        return UpdateNotificationKindResponse(kind, enabled)
    }

    override suspend fun logout(token: String): StatusResponse {
        checkFail()
        logoutCalled = true
        return StatusResponse("logged_out")
    }

    override suspend fun deleteAccount(token: String): StatusResponse {
        checkFail()
        deleteCalled = true
        return StatusResponse("deleted")
    }
}

class AccountPresentersTest {
    @Test
    fun 起動時のセッション確認でログイン中と停止中とトークン無しを振り分ける() = runTest {
        val api = FakeAccountApi()
        val storage = InMemoryTokenStorage("saved-tok")
        val presenter = SessionPresenter(api, storage)

        api.sessionResponse = SessionCheckResponse(status = "logged_in", userId = 10)
        assertEquals(SessionStartResult.LoggedIn(10), presenter.checkInitialSession())
        assertEquals("saved-tok", storage.load())

        api.sessionResponse = SessionCheckResponse(status = "suspended")
        val susp = presenter.checkInitialSession() as SessionStartResult.RequireLogin
        assertTrue(susp.initialMessage.orEmpty().contains("利用停止"))
        assertNull(storage.load())

        storage.save("stale-tok")
        api.sessionResponse = SessionCheckResponse(status = "no_token")
        val noTok = presenter.checkInitialSession() as SessionStartResult.RequireLogin
        assertNull(noTok.initialMessage)
        assertNull(storage.load())
    }

    @Test
    fun ログイン画面は成功時にトークンを保存し各エラー文言を出し分ける() = runTest {
        val api = FakeAccountApi()
        val storage = InMemoryTokenStorage()
        val google = FakeGoogleSignIn(GoogleSignInResult.Success("google-jwt"))
        val presenter = LoginPresenter(api, storage, google)

        // sd01-35: 学校のアカウント以外
        api.loginResponse = LoginResponse(status = "not_school_account")
        assertFalse(presenter.onGoogleLoginClick())
        assertTrue(presenter.state.value.message.orEmpty().contains("g.neec.ac.jp"))

        // sd01-36: 未登録
        api.loginResponse = LoginResponse(status = "not_registered")
        assertFalse(presenter.onGoogleLoginClick())
        assertTrue(presenter.state.value.message.orEmpty().contains("新規登録"))

        // sd01-37: 利用停止中
        api.loginResponse = LoginResponse(status = "suspended")
        assertFalse(presenter.onGoogleLoginClick())
        assertTrue(presenter.state.value.message.orEmpty().contains("利用停止"))

        // 成功
        api.loginResponse = LoginResponse(status = "success", userId = 5, token = "auto-tok")
        assertTrue(presenter.onGoogleLoginClick())
        assertEquals("auto-tok", storage.load())
        assertEquals(5L, presenter.state.value.loggedInUserId)

        // 開発用ログイン
        assertTrue(presenter.onDevLoginClick("u1", "a024c0001@g.neec.ac.jp"))
        assertEquals("dev:u1:a024c0001@g.neec.ac.jp", api.lastLoginIdToken)
    }

    @Test
    fun 新規登録画面は未登録でそのまま登録し30日以内削除は復活と新規の選択を出せる() = runTest {
        val api = FakeAccountApi()
        val storage = InMemoryTokenStorage()
        val google = FakeGoogleSignIn(GoogleSignInResult.Success("google-jwt"))
        val presenter = RegisterPresenter(api, storage, google)

        // 未登録 → 即登録
        api.registerCheckResponse = RegisterCheckResponse(status = "unregistered")
        api.registerResponse = RegisterResponse(status = "success", userId = 1, token = "tok-1")
        assertTrue(presenter.onGoogleRegisterClick())
        assertEquals("tok-1", storage.load())

        // 削除後 30 日以内 → 選択ダイアログ表示 → 復活
        api.registerCheckResponse = RegisterCheckResponse(
            status = "deleted_within_30_days",
            deletedAt = "2026-12-10T00:00:00Z",
            restoreDeadline = "2027-01-09T00:00:00Z",
        )
        assertFalse(presenter.onGoogleRegisterClick())
        assertNotNull(presenter.state.value.pendingRestoreChoice)

        api.registerChoiceResponse = RegisterResponse(status = "success", userId = 1, token = "tok-restored")
        assertTrue(presenter.onChooseRestoreOrNew(restore = true))
        assertEquals("restore", api.lastChoice)
        assertEquals("tok-restored", storage.load())
        assertNull(presenter.state.value.pendingRestoreChoice)

        // 利用停止中
        api.registerCheckResponse = RegisterCheckResponse(status = "suspended")
        assertFalse(presenter.onGoogleRegisterClick())
        assertTrue(presenter.state.value.message.orEmpty().contains("利用停止"))
    }

    @Test
    fun 設定画面は通知設定の更新とログアウトとアカウント削除でトークンを消す() = runTest {
        val api = FakeAccountApi()
        val storage = InMemoryTokenStorage("tok-active")
        val presenter = SettingsPresenter(api, storage)

        presenter.load()
        assertFalse(presenter.state.value.isLoading)
        assertEquals("田中 太郎", presenter.state.value.settings?.displayName)
        assertFalse(presenter.state.value.isKindEnabled(NotificationKind.LIKE))
        assertTrue(presenter.state.value.isKindEnabled(NotificationKind.SHARE))

        // 共有(2) をオフにする
        presenter.toggleNotificationKind(NotificationKind.SHARE, enabled = false)
        assertEquals(listOf(2 to false), api.updatedKinds)
        assertFalse(presenter.state.value.isKindEnabled(NotificationKind.SHARE))

        // 全体通知をオフにする(種類別設定は保持され、全体オフ時は種類別スイッチが動かない)
        presenter.toggleGlobalNotifications(false)
        assertEquals(false, api.lastGlobalNotifyOn)
        presenter.toggleNotificationKind(NotificationKind.REPLY, enabled = false)
        assertEquals(1, api.updatedKinds.size)

        // ログアウト
        assertTrue(presenter.confirmLogout())
        assertTrue(api.logoutCalled)
        assertNull(storage.load())

        // アカウント削除
        storage.save("tok-active-2")
        assertTrue(presenter.confirmDeleteAccount())
        assertTrue(api.deleteCalled)
        assertNull(storage.load())

        // 401 ならセッション切れにする
        storage.save("tok-expired")
        api.failWith = ApiException(401, "認証されていない")
        presenter.load()
        assertTrue(presenter.state.value.sessionExpired)
        assertNull(storage.load())
    }
}
