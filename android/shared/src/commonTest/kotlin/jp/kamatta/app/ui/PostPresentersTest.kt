package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.CreatePostRequest
import jp.kamatta.app.data.DeletePostResponse
import jp.kamatta.app.data.DepartmentItem
import jp.kamatta.app.data.DepartmentsResponse
import jp.kamatta.app.data.DraftItem
import jp.kamatta.app.data.DraftListResponse
import jp.kamatta.app.data.FollowingTimelineResponse
import jp.kamatta.app.data.IssuedUploadUrl
import jp.kamatta.app.data.LikeToggleResponse
import jp.kamatta.app.data.PollOptionItem
import jp.kamatta.app.data.PollVoteResponse
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.PostAuthor
import jp.kamatta.app.data.PostCountResponse
import jp.kamatta.app.data.PostDetailResponse
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.data.PostItem
import jp.kamatta.app.data.PostPoll
import jp.kamatta.app.data.SaveDraftRequest
import jp.kamatta.app.data.ShareToggleResponse
import jp.kamatta.app.data.TimelineResponse
import jp.kamatta.app.data.UploadUrlsRequest
import jp.kamatta.app.data.UploadUrlsResponse
import jp.kamatta.app.platform.MediaPickResult
import jp.kamatta.app.platform.MediaPicker
import jp.kamatta.app.platform.PickedMedia
import jp.kamatta.app.platform.TokenStorage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.test.runTest

private class FakePostTokenStorage(initial: String? = "tok-valid") : TokenStorage {
    var value: String? = initial
    override fun load(): String? = value
    override fun save(token: String) {
        value = token
    }
    override fun clear() {
        value = null
    }
}

private class FakeMediaPicker(
    var photoResult: MediaPickResult = MediaPickResult.Cancelled,
    var videoResult: MediaPickResult = MediaPickResult.Cancelled,
) : MediaPicker {
    override suspend fun pickPhotos(maxCount: Int): MediaPickResult = photoResult
    override suspend fun pickVideo(): MediaPickResult = videoResult
}

private class FakePostApi : PostApi {
    var departments: List<DepartmentItem> = listOf(
        DepartmentItem(1, "ITカレッジ", "ITスペシャリスト科"),
        DepartmentItem(2, "ITカレッジ", "AIシステム科"),
        DepartmentItem(3, "デザインカレッジ", "グラフィックデザイン科"),
    )
    var timelinePosts: MutableList<PostItem> = mutableListOf()
    var followingPosts: MutableList<PostItem> = mutableListOf()
    var hasUnreadDm: Boolean = false
    var drafts: MutableList<DraftItem> = mutableListOf()
    var detailByPostId: MutableMap<Long, PostDetailResponse> = mutableMapOf()
    var uploadedBinaries: MutableList<Pair<String, ByteArray>> = mutableListOf()
    var lastCreateRequest: CreatePostRequest? = null
    var lastSaveDraftRequest: SaveDraftRequest? = null
    var lastCountQuery: Pair<String, PostFilter>? = null
    var countValue: Long = 0

    override suspend fun getDepartments(token: String) = DepartmentsResponse(departments)

    override suspend fun getTimeline(token: String, filter: PostFilter, limit: Int, offset: Int) =
        TimelineResponse(timelinePosts.toList(), hasUnreadDm)

    override suspend fun getFollowingTimeline(
        token: String,
        filter: PostFilter,
        limit: Int,
        offset: Int,
    ) = FollowingTimelineResponse(followingPosts.toList())

    override suspend fun getPostCount(token: String, tab: String, filter: PostFilter): PostCountResponse {
        lastCountQuery = tab to filter
        return PostCountResponse(countValue)
    }

    override suspend fun getDrafts(token: String) = DraftListResponse(drafts.toList())

    override suspend fun saveDraft(token: String, request: SaveDraftRequest): DraftItem {
        lastSaveDraftRequest = request
        val item = DraftItem(
            postId = request.draftId ?: 99L,
            body = request.body,
            place = request.place,
            visibility = request.visibility,
            visibilityDepartmentIds = request.departmentIds,
            pollOptions = request.pollOptions,
            savedAt = "2026-12-17T12:00:00Z",
        )
        drafts.removeAll { it.postId == item.postId }
        drafts.add(0, item)
        return item
    }

    override suspend fun issueUploadUrls(
        token: String,
        request: UploadUrlsRequest,
    ): UploadUrlsResponse = UploadUrlsResponse(
        request.files.mapIndexed { idx, spec ->
            IssuedUploadUrl(
                uploadUrl = "/dev/media/upload/tok-$idx",
                storagePath = "posts/1/file-$idx.jpg",
                method = "PUT",
                contentType = spec.contentType,
                expiresInSecs = 300,
            )
        },
    )

    override suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray) {
        uploadedBinaries.add(uploadUrl to bytes)
    }

    override suspend fun createPost(token: String, request: CreatePostRequest): PostItem {
        lastCreateRequest = request
        return samplePost(
            postId = request.draftId ?: 100L,
            body = request.body,
            visibility = request.visibility,
            visibilityDeptIds = request.departmentIds,
        )
    }

    override suspend fun getPostDetail(token: String, postId: Long): PostDetailResponse =
        detailByPostId[postId] ?: throw ApiException(404, "見つからない")

    override suspend fun createComment(token: String, postId: Long, body: String): PostItem =
        samplePost(postId = 500L, body = body, replyToId = postId)

    override suspend fun toggleLike(token: String, postId: Long) =
        LikeToggleResponse(postId = postId, liked = true, likeCount = 1)

    override suspend fun toggleShare(token: String, postId: Long) =
        ShareToggleResponse(postId = postId, shared = true, shareCount = 1)

    override suspend fun votePoll(token: String, postId: Long, sortOrder: Int) = PollVoteResponse(
        postId = postId,
        alreadyVoted = false,
        poll = PostPoll(
            options = listOf(
                PollOptionItem(1, "はい", if (sortOrder == 1) 1 else 0),
                PollOptionItem(2, "いいえ", if (sortOrder == 2) 1 else 0),
            ),
            totalVotes = 1,
            myVote = sortOrder,
        ),
    )

    override suspend fun deletePost(token: String, postId: Long) =
        DeletePostResponse(postId = postId, status = "deleted")
}

private fun samplePost(
    postId: Long = 1L,
    body: String = "テスト投稿",
    replyToId: Long? = null,
    visibility: String = "whole_campus",
    visibilityDeptIds: List<Long> = emptyList(),
    isEdited: Boolean = false,
): PostItem = PostItem(
    postId = postId,
    replyToId = replyToId,
    author = PostAuthor(1L, "山田 花子", "student", "ITカレッジ", "ITスペシャリスト科", 2, null),
    body = body,
    visibility = visibility,
    visibilityDepartmentIds = visibilityDeptIds,
    postedAt = "2026-12-17T10:00:00Z",
    isEdited = isEdited,
    canDelete = true,
    poll = PostPoll(
        options = listOf(
            PollOptionItem(1, "はい", 0),
            PollOptionItem(2, "いいえ", 0),
        ),
        totalVotes = 0,
        myVote = null,
    ),
)

class PostPresentersTest {
    @Test
    fun sd03_timelineLoadsTabsReactionsAndDelete() = runTest {
        val api = FakePostApi().apply {
            timelinePosts.add(samplePost(1L, "全体投稿"))
            followingPosts.add(samplePost(2L, "フォロー中投稿"))
            hasUnreadDm = true
        }
        val presenter = TimelinePresenter(api, FakePostTokenStorage())

        presenter.load()
        assertEquals(1, presenter.state.value.posts.size)
        assertTrue(presenter.state.value.hasUnreadDm)

        presenter.toggleLike(1L)
        assertTrue(presenter.state.value.posts.first().likedByMe)
        assertEquals(1, presenter.state.value.posts.first().likeCount)

        presenter.toggleShare(1L)
        assertTrue(presenter.state.value.posts.first().sharedByMe)

        presenter.votePoll(1L, 1)
        assertEquals(1, presenter.state.value.posts.first().poll?.myVote)

        presenter.deletePost(1L)
        assertTrue(presenter.state.value.posts.isEmpty())
        assertEquals("投稿を削除しました", presenter.state.value.infoMessage)

        presenter.selectTab(TimelineTab.FOLLOWING)
        assertEquals(TimelineTab.FOLLOWING, presenter.state.value.selectedTab)
        assertEquals(listOf(2L), presenter.state.value.posts.map { it.postId })
    }

    @Test
    fun timelineResetClearsSessionExpiredAndPreviousUsersPosts() = runTest {
        val api = FakePostApi().apply { timelinePosts.add(samplePost(1L, "前の人に見えた投稿")) }
        val tokens = FakePostTokenStorage()
        val presenter = TimelinePresenter(api, tokens)
        presenter.load()
        presenter.applyFilter(PostFilter(grade = 2))
        assertEquals(1, presenter.state.value.posts.size)

        // トークンが消えて(401 と同じ)sessionExpired が立つ
        tokens.value = null
        presenter.load()
        assertTrue(presenter.state.value.sessionExpired)

        // ログインし直したときの reset() で初期状態に戻る
        presenter.reset()
        assertFalse(presenter.state.value.sessionExpired)
        assertTrue(presenter.state.value.posts.isEmpty())
        assertEquals(TimelineUiState(), presenter.state.value)
    }

    @Test
    fun sd04_composerValidatesUploadsMediaSelectsCollegeAndPublishesDraft() = runTest {
        val api = FakePostApi()
        val picker = FakeMediaPicker(
            photoResult = MediaPickResult.Success(
                listOf(PickedMedia(byteArrayOf(1, 2, 3), "image/jpeg", "a.jpg", isVideo = false)),
            ),
        )
        val presenter = PostComposerPresenter(api, FakePostTokenStorage(), picker)
        presenter.loadInitial()

        // 空本文はエラー(sd04-52)
        assertFalse(presenter.submitPost())
        assertNotNull(presenter.state.value.validationError)

        // カレッジ選択はそのカレッジの全学科(1, 2)をまとめて選ぶ(product-specs/アカウントと設定.md)
        presenter.toggleCollege("ITカレッジ")
        assertEquals(setOf(1L, 2L), presenter.state.value.selectedDepartmentIds)

        // 下書き保存 → 選択して復元
        presenter.updateBody("下書きの文章")
        presenter.togglePollEnabled()
        presenter.updatePollOption(0, "賛成")
        presenter.updatePollOption(1, "反対")
        assertTrue(presenter.saveDraft())
        assertEquals(1, presenter.state.value.drafts.size)

        val savedDraft = presenter.state.value.drafts.first()
        presenter.selectDraft(savedDraft)
        assertEquals(savedDraft.postId, presenter.state.value.editingDraftId)
        assertEquals(setOf(1L, 2L), presenter.state.value.selectedDepartmentIds)

        // 写真添付 + 投稿送信(一時 URL 発行 → PUT → POST /posts)
        presenter.pickPhotos()
        assertEquals(1, presenter.state.value.attachedMedia.size)
        assertTrue(presenter.submitPost())
        assertEquals(1, api.uploadedBinaries.size)
        assertEquals(listOf("posts/1/file-0.jpg"), api.lastCreateRequest?.media?.storagePaths)
        assertEquals(listOf(1L, 2L), api.lastCreateRequest?.departmentIds)
        assertTrue(presenter.state.value.drafts.isEmpty())
    }

    @Test
    fun sd05_detailHandlesNotFoundCommentsAndDelete() = runTest {
        val api = FakePostApi()
        val missing = PostDetailPresenter(999L, api, FakePostTokenStorage())
        missing.load()
        assertTrue(missing.state.value.notFound)

        api.detailByPostId[10L] = PostDetailResponse(
            post = samplePost(10L, "詳細投稿", isEdited = true),
            comments = emptyList(),
        )
        val detail = PostDetailPresenter(10L, api, FakePostTokenStorage())
        detail.load()
        assertFalse(detail.state.value.notFound)
        assertTrue(detail.state.value.post?.isEdited == true)

        // 空コメントは弾く(sd05-23)
        assertFalse(detail.submitComment())
        assertNotNull(detail.state.value.validationError)

        detail.updateCommentInput("コメント本文")
        assertTrue(detail.submitComment())
        assertEquals(1, detail.state.value.comments.size)
        assertEquals("", detail.state.value.commentInput)

        // コメント削除は一覧から消え、親投稿削除は postDeleted = true
        detail.deletePost(500L)
        assertTrue(detail.state.value.comments.isEmpty())
        detail.deletePost(10L)
        assertTrue(detail.state.value.postDeleted)
    }

    @Test
    fun sd10_filterLoadsOptionsCountsAndResets() = runTest {
        val api = FakePostApi().apply { countValue = 12 }
        val presenter = FilterPresenter(api, FakePostTokenStorage(), TimelineTab.ALL, PostFilter())
        presenter.load()
        assertEquals(12L, presenter.state.value.matchingCount)
        assertEquals(listOf("ITカレッジ", "デザインカレッジ"), presenter.state.value.colleges)

        api.countValue = 3
        presenter.selectCollege("ITカレッジ")
        presenter.selectDepartment(1L)
        presenter.selectGrade(2)
        assertEquals(3L, presenter.state.value.matchingCount)
        assertEquals("ITカレッジ", api.lastCountQuery?.second?.college)
        assertEquals(1L, api.lastCountQuery?.second?.departmentId)
        assertEquals(2, api.lastCountQuery?.second?.grade)

        api.countValue = 12
        presenter.reset()
        assertNull(presenter.state.value.selectedCollege)
        assertNull(presenter.state.value.selectedDepartmentId)
        assertNull(presenter.state.value.selectedGrade)
        assertEquals(12L, presenter.state.value.matchingCount)
    }

    @Test
    fun sd04_sd05_投稿本文とアンケート選択肢とコメントの上限は絵文字をコードポイント単位で数える() = runTest {
        val emoji = "\uD83D\uDE00" // UTF-16 では 2 単位、コードポイントは 1 文字
        val api = FakePostApi()
        val composer = PostComposerPresenter(api, FakePostTokenStorage(), FakeMediaPicker())
        composer.loadInitial()

        // 絵文字 301 個は 300 文字超で弾く
        composer.updateBody(emoji.repeat(301))
        assertFalse(composer.submitPost())
        assertEquals("本文は 300 文字以内で入力してください", composer.state.value.validationError)

        // 絵文字 300 個(UTF-16 で 600 単位)は通り、アンケート選択肢 31 個の絵文字は弾く
        composer.updateBody(emoji.repeat(300))
        composer.togglePollEnabled()
        composer.updatePollOption(0, emoji.repeat(31))
        composer.updatePollOption(1, "いいえ")
        assertFalse(composer.submitPost())
        assertEquals("アンケートの選択肢は 30 文字以内にしてください", composer.state.value.validationError)

        // アンケート選択肢 30 個の絵文字(UTF-16 で 60 単位)は通る
        composer.updatePollOption(0, emoji.repeat(30))
        assertTrue(composer.submitPost())
        assertEquals(emoji.repeat(300), api.lastCreateRequest?.body)
        assertEquals(emoji.repeat(30), api.lastCreateRequest?.pollOptions?.first())

        // コメント(sd05): 絵文字 301 個は弾き、300 個は通る
        api.detailByPostId[10L] = PostDetailResponse(
            post = samplePost(10L, "親投稿"),
            comments = emptyList(),
        )
        val detail = PostDetailPresenter(10L, api, FakePostTokenStorage())
        detail.load()
        detail.updateCommentInput(emoji.repeat(301))
        assertFalse(detail.submitComment())
        assertEquals("コメントは 300 文字以内で入力してください", detail.state.value.validationError)

        detail.updateCommentInput(emoji.repeat(300))
        assertTrue(detail.submitComment())
        assertEquals(1, detail.state.value.comments.size)
        assertEquals(emoji.repeat(300), detail.state.value.comments.first().body)
    }
}
