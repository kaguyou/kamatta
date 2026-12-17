package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.CreateCommentRequest
import jp.kamatta.app.data.CreatePostRequest
import jp.kamatta.app.data.CreateReportRequest
import jp.kamatta.app.data.CreateReportResponse
import jp.kamatta.app.data.DeletePostResponse
import jp.kamatta.app.data.DepartmentItem
import jp.kamatta.app.data.DepartmentsResponse
import jp.kamatta.app.data.DraftItem
import jp.kamatta.app.data.DraftListResponse
import jp.kamatta.app.data.EditableProfileResponse
import jp.kamatta.app.data.FollowListResponse
import jp.kamatta.app.data.FollowToggleResponse
import jp.kamatta.app.data.FollowUserItem
import jp.kamatta.app.data.FollowingTimelineResponse
import jp.kamatta.app.data.IssuedUploadUrl
import jp.kamatta.app.data.LikeToggleResponse
import jp.kamatta.app.data.NotificationActor
import jp.kamatta.app.data.NotificationItem
import jp.kamatta.app.data.NotificationListResponse
import jp.kamatta.app.data.OtherUserProfileResponse
import jp.kamatta.app.data.OwnProfileResponse
import jp.kamatta.app.data.PinPostResponse
import jp.kamatta.app.data.PollVoteResponse
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.PostAuthor
import jp.kamatta.app.data.PostCountResponse
import jp.kamatta.app.data.PostDetailResponse
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.data.PostItem
import jp.kamatta.app.data.PostPoll
import jp.kamatta.app.data.ReportReasonOption
import jp.kamatta.app.data.ReportTargetKind
import jp.kamatta.app.data.ReportTargetPreview
import jp.kamatta.app.data.SaveDraftRequest
import jp.kamatta.app.data.ShareToggleResponse
import jp.kamatta.app.data.SharedPostsResponse
import jp.kamatta.app.data.SocialApi
import jp.kamatta.app.data.TimelineResponse
import jp.kamatta.app.data.UpdateProfileRequest
import jp.kamatta.app.data.UploadFileSpec
import jp.kamatta.app.data.UploadUrlsRequest
import jp.kamatta.app.data.UploadUrlsResponse
import jp.kamatta.app.data.UserNotificationToggleResponse
import jp.kamatta.app.data.UserProfileDetail
import jp.kamatta.app.platform.MediaPickResult
import jp.kamatta.app.platform.MediaPicker
import jp.kamatta.app.platform.PickedMedia
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class InMemorySocialTokenStorage(var value: String? = "valid-token") : TokenStorage {
    override fun load(): String? = value
    override fun save(token: String) {
        value = token
    }
    override fun clear() {
        value = null
    }
}

private class FakeSocialMediaPicker(var nextResult: MediaPickResult = MediaPickResult.Cancelled) :
    MediaPicker {
    override suspend fun pickPhotos(maxCount: Int): MediaPickResult = nextResult
    override suspend fun pickVideo(): MediaPickResult = MediaPickResult.Cancelled
}

private fun sampleProfile(
    userId: Long = 1L,
    displayName: String = "田中 太郎",
    userType: String = "student",
    followerCount: Int = 5,
) = UserProfileDetail(
    userId = userId,
    displayName = displayName,
    userType = userType,
    college = if (userType == "staff") null else "ITカレッジ",
    departmentName = if (userType == "staff") null else "AIシステム科",
    grade = if (userType == "staff") null else 2,
    bio = "よろしく",
    postCount = 1,
    followingCount = 2,
    followerCount = followerCount,
)

private fun samplePost(
    postId: Long = 10L,
    body: String = "最初の投稿",
    isPinned: Boolean = false,
    isEdited: Boolean = false,
) = PostItem(
    postId = postId,
    author = PostAuthor(
        userId = 1L,
        displayName = "田中 太郎",
        userType = "student",
        college = "ITカレッジ",
        departmentName = "AIシステム科",
        grade = 2,
    ),
    body = body,
    visibility = "whole_campus",
    postedAt = "2026-12-17T02:00:00Z",
    isEdited = isEdited,
    isPinned = isPinned,
    canDelete = true,
)

private class FakeSocialApi : SocialApi {
    var ownProfile: OwnProfileResponse = OwnProfileResponse(
        profile = sampleProfile(),
        posts = listOf(samplePost(10L, "最初の投稿")),
    )
    var sharedPosts: List<PostItem> = listOf(samplePost(20L, "共有した投稿"))
    var editableProfile: EditableProfileResponse = EditableProfileResponse(
        userId = 1L,
        displayName = "田中 太郎",
        userType = "student",
        college = "ITカレッジ",
        departmentName = "AIシステム科",
        grade = 2,
        bio = "よろしく",
        iconStoragePath = "profiles/1/old.png",
        availableGrades = listOf(1, 2, 3, 4),
    )
    var lastUpdateProfile: UpdateProfileRequest? = null
    var uploadedBytes: ByteArray? = null
    var followList: FollowListResponse = FollowListResponse(
        userId = 1L,
        displayName = "田中 太郎",
        followingCount = 1,
        followerCount = 2,
        tab = "followers",
        users = listOf(
            FollowUserItem(
                userId = 2L,
                displayName = "山田 花子",
                userType = "student",
                isFollowing = false,
                isFollowedBy = true,
                isMutual = false,
            ),
            FollowUserItem(
                userId = 3L,
                displayName = "佐々木 誠",
                userType = "staff",
                isFollowing = true,
                isFollowedBy = true,
                isMutual = true,
            ),
        ),
    )
    var otherProfile: OtherUserProfileResponse = OtherUserProfileResponse(
        profile = sampleProfile(userId = 2L, displayName = "山田 花子", followerCount = 5),
        isSelf = false,
        isFollowing = false,
        isFollowedBy = true,
        notifyEnabled = false,
        posts = listOf(samplePost(30L, "相手の投稿")),
    )
    var notifications: NotificationListResponse = NotificationListResponse(
        notifications = listOf(
            NotificationItem(
                notificationId = 1L,
                notificationKind = 3,
                detail = "コメント: こんにちは",
                wasRead = false,
                createdAt = "2026-12-17T03:00:00Z",
                actor = NotificationActor(2L, "山田 花子", "student"),
                postId = 31L,
                targetPostId = 10L,
                targetPostPreview = "最初の投稿",
                replyBody = "こんにちは",
            ),
        ),
        markedReadCount = 1L,
    )
    var reportPreview: ReportTargetPreview = ReportTargetPreview(
        targetType = "post",
        targetId = 10L,
        displayName = "田中 太郎",
        userType = "student",
        summary = "最初の投稿",
        occurredAt = "2026-12-17T02:00:00Z",
        alreadyReported = false,
    )
    var nextError: Throwable? = null
    var lastCreatedReport: CreateReportRequest? = null
    var lastNotificationFilter: String? = null

    override suspend fun getOwnProfile(token: String, limit: Int, offset: Int): OwnProfileResponse {
        nextError?.let { throw it }
        return ownProfile
    }

    override suspend fun getOwnSharedPosts(
        token: String,
        limit: Int,
        offset: Int,
    ): SharedPostsResponse {
        nextError?.let { throw it }
        return SharedPostsResponse(sharedPosts)
    }

    override suspend fun editPost(token: String, postId: Long, body: String): PostItem {
        nextError?.let { throw it }
        return samplePost(postId = postId, body = body, isEdited = true)
    }

    override suspend fun togglePinPost(token: String, postId: Long): PinPostResponse {
        nextError?.let { throw it }
        val current = ownProfile.posts.find { it.postId == postId }?.isPinned ?: false
        return PinPostResponse(postId = postId, isPinned = !current)
    }

    override suspend fun getEditableProfile(token: String): EditableProfileResponse {
        nextError?.let { throw it }
        return editableProfile
    }

    override suspend fun issueProfileImageUploadUrl(
        token: String,
        spec: UploadFileSpec,
    ): IssuedUploadUrl {
        nextError?.let { throw it }
        return IssuedUploadUrl(
            uploadUrl = "/dev/media/upload/t1",
            storagePath = "profiles/1/new.png",
            method = "PUT",
            contentType = spec.contentType,
            expiresInSecs = 300,
        )
    }

    override suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray) {
        nextError?.let { throw it }
        uploadedBytes = bytes
    }

    override suspend fun updateProfile(
        token: String,
        request: UpdateProfileRequest,
    ): UserProfileDetail {
        nextError?.let { throw it }
        lastUpdateProfile = request
        return sampleProfile(displayName = request.displayName)
    }

    override suspend fun getFollows(
        token: String,
        userId: Long,
        tab: String,
        query: String?,
        filter: PostFilter,
        limit: Int,
        offset: Int,
    ): FollowListResponse {
        nextError?.let { throw it }
        return followList.copy(tab = tab)
    }

    override suspend fun getUserProfile(
        token: String,
        userId: Long,
        limit: Int,
        offset: Int,
    ): OtherUserProfileResponse {
        nextError?.let { throw it }
        return otherProfile
    }

    override suspend fun toggleFollow(token: String, userId: Long): FollowToggleResponse {
        nextError?.let { throw it }
        val next = !otherProfile.isFollowing
        val nextCnt = if (next) otherProfile.profile.followerCount + 1 else otherProfile.profile.followerCount - 1
        otherProfile = otherProfile.copy(
            isFollowing = next,
            profile = otherProfile.profile.copy(followerCount = nextCnt),
        )
        return FollowToggleResponse(userId = userId, following = next, followerCount = nextCnt)
    }

    override suspend fun toggleUserNotification(
        token: String,
        userId: Long,
    ): UserNotificationToggleResponse {
        nextError?.let { throw it }
        val next = !otherProfile.notifyEnabled
        otherProfile = otherProfile.copy(notifyEnabled = next)
        return UserNotificationToggleResponse(userId = userId, notifyEnabled = next)
    }

    override suspend fun getNotifications(
        token: String,
        filter: String,
        limit: Int,
        offset: Int,
    ): NotificationListResponse {
        nextError?.let { throw it }
        lastNotificationFilter = filter
        return notifications
    }

    override suspend fun getReportTarget(
        token: String,
        targetType: String,
        targetId: Long,
    ): ReportTargetPreview {
        nextError?.let { throw it }
        return reportPreview
    }

    override suspend fun createReport(
        token: String,
        request: CreateReportRequest,
    ): CreateReportResponse {
        nextError?.let { throw it }
        lastCreatedReport = request
        return CreateReportResponse(reportId = 77L, status = "pending")
    }
}

private class StubPostApiForSocial : PostApi {
    override suspend fun getDepartments(token: String): DepartmentsResponse =
        DepartmentsResponse(listOf(DepartmentItem(1L, "ITカレッジ", "AIシステム科")))
    override suspend fun getTimeline(token: String, filter: PostFilter, limit: Int, offset: Int) =
        TimelineResponse(emptyList())
    override suspend fun getFollowingTimeline(
        token: String,
        filter: PostFilter,
        limit: Int,
        offset: Int,
    ) = FollowingTimelineResponse(emptyList())
    override suspend fun getPostCount(token: String, tab: String, filter: PostFilter) =
        PostCountResponse(0)
    override suspend fun getDrafts(token: String) = DraftListResponse(emptyList())
    override suspend fun saveDraft(token: String, request: SaveDraftRequest): DraftItem =
        error("unused")
    override suspend fun issueUploadUrls(token: String, request: UploadUrlsRequest) =
        UploadUrlsResponse(emptyList())
    override suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray) {}
    override suspend fun createPost(token: String, request: CreatePostRequest) = samplePost()
    override suspend fun getPostDetail(token: String, postId: Long) =
        PostDetailResponse(samplePost(postId), emptyList())
    override suspend fun createComment(token: String, postId: Long, body: String) = samplePost()
    override suspend fun toggleLike(token: String, postId: Long) =
        LikeToggleResponse(postId, true, 1)
    override suspend fun toggleShare(token: String, postId: Long) =
        ShareToggleResponse(postId, true, 1)
    override suspend fun votePoll(token: String, postId: Long, sortOrder: Int) =
        PollVoteResponse(postId, false, PostPoll(emptyList(), 0, sortOrder))
    override suspend fun deletePost(token: String, postId: Long) =
        DeletePostResponse(postId, "deleted")
}

class SocialPresentersTest {
    @Test
    fun sd19ProfilePresenterLoadsEditsPinsAndSwitchesTabs() = runTest {
        val api = FakeSocialApi()
        val presenter = ProfilePresenter(api, StubPostApiForSocial(), InMemorySocialTokenStorage())

        presenter.load()
        assertEquals("田中 太郎", presenter.state.value.profile?.displayName)
        assertEquals(1, presenter.state.value.posts.size)

        // 空本文の編集はバリデーションエラー
        presenter.startEditPost(presenter.state.value.posts.first())
        presenter.updateEditingBody("   ")
        assertFalse(presenter.submitEditPost())
        assertNotNull(presenter.state.value.editValidationError)

        // 正常編集
        presenter.updateEditingBody("更新後の本文")
        assertTrue(presenter.submitEditPost())
        assertEquals("更新後の本文", presenter.state.value.posts.first().body)
        assertTrue(presenter.state.value.posts.first().isEdited)

        // 固定切り替え
        presenter.togglePinPost(10L)
        assertTrue(presenter.state.value.posts.first().isPinned)

        // 共有タブ切替
        presenter.selectTab(ProfileTab.SHARES)
        assertEquals(1, presenter.state.value.sharedPosts.size)

        // reset() で初期状態に戻る
        presenter.reset()
        assertNull(presenter.state.value.profile)
    }

    @Test
    fun sd20ProfileEditPresenterUploadsImageValidatesAndSaves() = runTest {
        val api = FakeSocialApi()
        val picker = FakeSocialMediaPicker(
            MediaPickResult.Success(
                listOf(PickedMedia(byteArrayOf(1, 2, 3), "image/png", "icon.png", isVideo = false)),
            ),
        )
        val presenter = ProfileEditPresenter(api, InMemorySocialTokenStorage(), picker)

        presenter.load()
        assertEquals("田中 太郎", presenter.state.value.displayName)

        // 画像アップロード
        presenter.pickAndUploadIcon()
        assertEquals("profiles/1/new.png", presenter.state.value.iconStoragePath)
        assertNotNull(api.uploadedBytes)

        // 名前空はエラー
        presenter.updateDisplayName("   ")
        assertFalse(presenter.save())
        assertNotNull(presenter.state.value.validationError)

        // 自己紹介 201 文字はエラー
        presenter.updateDisplayName("田中 太郎")
        presenter.updateBio("あ".repeat(201))
        assertFalse(presenter.save())
        assertNotNull(presenter.state.value.validationError)

        // 正常保存
        presenter.selectGrade(3)
        presenter.updateBio("新しい自己紹介")
        assertTrue(presenter.save())
        assertTrue(presenter.state.value.saved)
        assertEquals(3, api.lastUpdateProfile?.grade)
        assertEquals("profiles/1/new.png", api.lastUpdateProfile?.iconUrl)

        // 画像を外して保存すると null を送る(外の URL を入れる欄は無い)
        presenter.clearIcon()
        assertEquals("", presenter.state.value.iconStoragePath)
        assertTrue(presenter.save())
        assertNull(api.lastUpdateProfile?.iconUrl)
    }

    @Test
    fun sd20ProfileEditPresenterCountsEmojiAsOneCharacterLikeBackend() = runTest {
        val api = FakeSocialApi()
        val presenter = ProfileEditPresenter(api, InMemorySocialTokenStorage(), FakeSocialMediaPicker(MediaPickResult.Cancelled))
        presenter.load()

        // 絵文字(サロゲートペア)は backend と同じく 1 文字。名前 100 文字・自己紹介 200 文字ちょうどは通る
        presenter.updateDisplayName("😀".repeat(100))
        presenter.updateBio("🍣".repeat(200))
        assertTrue(presenter.save(), "UTF-16 で数えると 200・400 になって断ってしまう")
        assertEquals("😀".repeat(100), api.lastUpdateProfile?.displayName)

        // 1 文字でも超えたら断る
        presenter.updateDisplayName("😀".repeat(101))
        assertFalse(presenter.save())
        assertEquals("名前は 100 文字以内で入力してください", presenter.state.value.validationError)
        presenter.updateDisplayName("田中 太郎")
        presenter.updateBio("🍣".repeat(201))
        assertFalse(presenter.save())
        assertEquals("自己紹介は 200 文字以内で入力してください", presenter.state.value.validationError)
    }

    @Test
    fun sd21FollowListPresenterSplitsNotFollowingAndMutualAndToggles() = runTest {
        val api = FakeSocialApi()
        val presenter = FollowListPresenter(
            targetUserId = 1L,
            initialTab = FollowListTab.FOLLOWERS,
            socialApi = api,
            postApi = StubPostApiForSocial(),
            tokenStorage = InMemorySocialTokenStorage(),
        )

        presenter.load()
        assertEquals(1, presenter.state.value.notFollowingUsers.size)
        assertEquals(1, presenter.state.value.mutualUsers.size)

        presenter.toggleFollow(2L)
        assertEquals(0, presenter.state.value.notFollowingUsers.size)
        assertEquals(2, presenter.state.value.mutualUsers.size)

        presenter.selectTab(FollowListTab.FOLLOWING)
        assertEquals(FollowListTab.FOLLOWING, presenter.state.value.selectedTab)
    }

    @Test
    fun sd22UserProfilePresenterTogglesFollowAndBellAndHandles404() = runTest {
        val api = FakeSocialApi()
        val presenter = UserProfilePresenter(2L, api, StubPostApiForSocial(), InMemorySocialTokenStorage())

        presenter.load()
        assertEquals("山田 花子", presenter.state.value.profile?.displayName)
        assertFalse(presenter.state.value.isFollowing)
        assertFalse(presenter.state.value.notifyEnabled)

        presenter.toggleFollow()
        assertTrue(presenter.state.value.isFollowing)
        assertEquals(6, presenter.state.value.profile?.followerCount)

        presenter.toggleNotification()
        assertTrue(presenter.state.value.notifyEnabled)

        // 404 は notFound になる
        api.nextError = ApiException(404, "見つからない")
        presenter.load()
        assertTrue(presenter.state.value.notFound)
    }

    @Test
    fun sd16NotificationsPresenterLoadsFiltersAndResets() = runTest {
        val api = FakeSocialApi()
        val presenter = NotificationsPresenter(api, InMemorySocialTokenStorage())

        presenter.load()
        assertEquals(1, presenter.state.value.notifications.size)
        assertEquals(1L, presenter.state.value.markedReadCount)
        assertEquals("all", api.lastNotificationFilter)

        presenter.selectTab(NotificationTab.POSTS)
        assertEquals("posts", api.lastNotificationFilter)

        presenter.reset()
        assertTrue(presenter.state.value.notifications.isEmpty())
    }

    @Test
    fun sd06ReportPresenterValidatesOtherDetailAndHandlesDuplicate409() = runTest {
        val api = FakeSocialApi()
        val presenter = ReportPresenter(
            ReportTargetKind.POST,
            10L,
            api,
            InMemorySocialTokenStorage(),
        )

        presenter.load()
        assertNotNull(presenter.state.value.preview)

        // 理由未選択は不可
        assertFalse(presenter.submit())
        assertNotNull(presenter.state.value.validationError)

        // その他で詳細空(全角空白含む)は不可
        presenter.selectReason(ReportReasonOption.OTHER)
        presenter.updateDetail("  \u3000 ")
        assertFalse(presenter.submit())
        assertNotNull(presenter.state.value.validationError)

        // その他で詳細あり → 送信成功
        presenter.updateDetail("具体的な理由")
        assertTrue(presenter.submit())
        assertTrue(presenter.state.value.submitted)
        assertEquals(7, api.lastCreatedReport?.reason)

        // 409 重複通報 → 「すでに通報済みです」
        api.nextError = ApiException(409, "すでに通報済みです")
        val dupPresenter = ReportPresenter(
            ReportTargetKind.POST,
            10L,
            api,
            InMemorySocialTokenStorage(),
        )
        api.nextError = null
        dupPresenter.load()
        dupPresenter.selectReason(ReportReasonOption.SPAM)
        api.nextError = ApiException(409, "すでに通報済みです")
        assertFalse(dupPresenter.submit())
        assertEquals("すでに通報済みです", dupPresenter.state.value.errorMessage)
        assertTrue(dupPresenter.state.value.preview?.alreadyReported == true)
    }

    @Test
    fun sd16NotificationDestinationFollowsKindAndTarget() {
        fun item(kind: Int, postId: Long? = null, eventId: Long? = null, actorId: Long? = 9L) = NotificationItem(
            notificationId = 1L,
            notificationKind = kind,
            detail = "d",
            createdAt = "2026-12-17T01:00:00Z",
            actor = actorId?.let { NotificationActor(it, "相手", "student") },
            targetPostId = postId,
            eventId = eventId,
        )
        // sd16-11〜12: いいね・返信・共有・新しい投稿は投稿詳細へ
        assertEquals(NotificationDestination.PostDetail(5L), notificationDestination(item(1, postId = 5L)))
        assertEquals(NotificationDestination.PostDetail(5L), notificationDestination(item(3, postId = 5L)))
        // sd16-13〜14: フォローはユーザープロフィールへ
        assertEquals(NotificationDestination.UserProfile(9L), notificationDestination(item(4)))
        // sd16-15〜16: イベントの通知はイベント詳細へ
        assertEquals(NotificationDestination.EventDetail(3L), notificationDestination(item(10, eventId = 3L)))
        // 対象が消えた通知は押しても動かない
        assertEquals(NotificationDestination.None, notificationDestination(item(1, actorId = null)))
    }

    @Test
    fun socialPresentersExpireSessionOn401AndClearToken() = runTest {
        val api = FakeSocialApi()
        api.nextError = ApiException(401, "ログインが必要")

        val tokens1 = InMemorySocialTokenStorage()
        val notifications = NotificationsPresenter(api, tokens1)
        notifications.load()
        assertTrue(notifications.state.value.sessionExpired)
        assertNull(tokens1.value)

        val tokens2 = InMemorySocialTokenStorage()
        val userProfile = UserProfilePresenter(2L, api, StubPostApiForSocial(), tokens2)
        userProfile.load()
        assertTrue(userProfile.state.value.sessionExpired)
        assertNull(tokens2.value)

        val tokens3 = InMemorySocialTokenStorage()
        val report = ReportPresenter(ReportTargetKind.USER, 2L, api, tokens3)
        report.load()
        assertTrue(report.state.value.sessionExpired)
        assertNull(tokens3.value)

        // トークンが無ければ API を呼ばずにログインへ戻す
        api.nextError = null
        val noToken = NotificationsPresenter(api, InMemorySocialTokenStorage(null))
        noToken.load()
        assertTrue(noToken.state.value.sessionExpired)
    }

    @Test
    fun sd06ReportPresenterShowsNotFoundAndRejectsTooLongDetail() = runTest {
        val api = FakeSocialApi()
        api.nextError = ApiException(404, "見つからない")
        val missing = ReportPresenter(ReportTargetKind.POST, 999L, api, InMemorySocialTokenStorage())
        missing.load()
        assertTrue(missing.state.value.notFound)
        assertNull(missing.state.value.preview)

        api.nextError = null
        val presenter = ReportPresenter(ReportTargetKind.POST, 10L, api, InMemorySocialTokenStorage())
        presenter.load()
        presenter.selectReason(ReportReasonOption.SPAM)
        presenter.updateDetail("あ".repeat(501))
        assertFalse(presenter.submit())
        assertNotNull(presenter.state.value.validationError)
        // ほかの理由なら詳細は任意(空なら null で送る)
        presenter.updateDetail("")
        assertTrue(presenter.submit())
        assertNull(api.lastCreatedReport?.detail)
    }

    @Test
    fun sd06ReportPresenterCountsEmojiAsOneCharacterLikeBackend() = runTest {
        val api = FakeSocialApi()
        val presenter = ReportPresenter(ReportTargetKind.POST, 10L, api, InMemorySocialTokenStorage())
        presenter.load()
        presenter.selectReason(ReportReasonOption.OTHER)

        // 絵文字 501 個は 501 文字なので断る
        presenter.updateDetail("😀".repeat(501))
        assertFalse(presenter.submit())
        assertEquals("詳細は 500 文字以内で入力してください", presenter.state.value.validationError)

        // 絵文字 500 個(UTF-16 では 1000)は backend と同じく 500 文字として通る
        presenter.updateDetail("😀".repeat(500))
        assertTrue(presenter.submit())
        assertEquals("😀".repeat(500), api.lastCreatedReport?.detail)
    }
}
