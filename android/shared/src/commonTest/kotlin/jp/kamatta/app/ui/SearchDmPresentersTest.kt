package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.CreateCommentRequest
import jp.kamatta.app.data.CreatePostRequest
import jp.kamatta.app.data.DeletePostResponse
import jp.kamatta.app.data.DepartmentsResponse
import jp.kamatta.app.data.DmApi
import jp.kamatta.app.data.DmMediaItem
import jp.kamatta.app.data.DmMessageItem
import jp.kamatta.app.data.DmMessagesResponse
import jp.kamatta.app.data.DmPartner
import jp.kamatta.app.data.DmRoomListResponse
import jp.kamatta.app.data.DmRoomSummary
import jp.kamatta.app.data.DraftItem
import jp.kamatta.app.data.DraftListResponse
import jp.kamatta.app.data.FollowingTimelineResponse
import jp.kamatta.app.data.IssuedUploadUrl
import jp.kamatta.app.data.LikeToggleResponse
import jp.kamatta.app.data.NextScheduleItem
import jp.kamatta.app.data.OpenDmRoomResponse
import jp.kamatta.app.data.PollVoteResponse
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.PostAuthor
import jp.kamatta.app.data.PostCountResponse
import jp.kamatta.app.data.PostDetailResponse
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.data.PostItem
import jp.kamatta.app.data.SaveDraftRequest
import jp.kamatta.app.data.SearchApi
import jp.kamatta.app.data.SearchDiscoverResponse
import jp.kamatta.app.data.SearchFacilityItem
import jp.kamatta.app.data.SearchResponse
import jp.kamatta.app.data.SearchTab
import jp.kamatta.app.data.SearchUserItem
import jp.kamatta.app.data.SendDmRequest
import jp.kamatta.app.data.ShareToggleResponse
import jp.kamatta.app.data.TimelineResponse
import jp.kamatta.app.data.TrendingKeyword
import jp.kamatta.app.data.UploadUrlsRequest
import jp.kamatta.app.data.UploadUrlsResponse
import jp.kamatta.app.platform.MediaPickResult
import jp.kamatta.app.platform.MediaPicker
import jp.kamatta.app.platform.PickedMedia
import jp.kamatta.app.platform.TokenStorage
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class SearchDmTokenStorage(var token: String? = "valid-token") : TokenStorage {
    override fun load(): String? = token
    override fun save(token: String) {
        this.token = token
    }
    override fun clear() {
        token = null
    }
}

private class SearchDmMediaPicker(
    var photoResult: MediaPickResult = MediaPickResult.Cancelled,
    var videoResult: MediaPickResult = MediaPickResult.Cancelled,
) : MediaPicker {
    override suspend fun pickPhotos(maxCount: Int): MediaPickResult = photoResult
    override suspend fun pickVideo(): MediaPickResult = videoResult
}

private class FakeSearchApi : SearchApi {
    var discoverResult: () -> SearchDiscoverResponse = {
        SearchDiscoverResponse(
            recentKeywords = listOf("図書館"),
            trending = listOf(TrendingKeyword("新歓交流会", 4)),
            nextSchedule = NextScheduleItem(
                kind = "user_schedule",
                id = 1,
                title = "4限 情報処理演習",
                startsAt = "2026-12-17T05:40:00Z",
                endsAt = "2026-12-17T07:10:00Z",
                allDay = false,
                category = 1,
            ),
        )
    }
    val recordedCalls = mutableListOf<Triple<String, SearchTab, Boolean>>()
    /** 置くと、検索の応答をこれが完了するまで止める(応答待ちの間の操作を試すため)。 */
    var searchGate: CompletableDeferred<Unit>? = null
    var searchResult: (String, SearchTab) -> SearchResponse = { q, tab ->
        SearchResponse(
            keyword = q,
            tab = tab.apiValue,
            facilities = listOf(SearchFacilityItem(10, "中央図書館", 2, 1, "1号館", 3, null, 1)),
            posts = listOf(
                PostItem(
                    postId = 100,
                    author = PostAuthor(2, "山田 花子", "student"),
                    body = "図書館 空いてます",
                    visibility = "whole_campus",
                    postedAt = "2026-12-17T03:00:00Z",
                    likeCount = 2,
                ),
            ),
            users = listOf(SearchUserItem(2, "山田 花子", "student")),
        )
    }

    override suspend fun getDiscover(token: String): SearchDiscoverResponse = discoverResult()

    override suspend fun search(
        token: String,
        query: String,
        tab: SearchTab,
        filter: PostFilter,
        recordHistory: Boolean,
        limit: Int,
        offset: Int,
    ): SearchResponse {
        recordedCalls.add(Triple(query, tab, recordHistory))
        searchGate?.await()
        return searchResult(query, tab)
    }
}

private class StubPostApi : PostApi {
    override suspend fun getDepartments(token: String) = DepartmentsResponse(emptyList())
    override suspend fun getTimeline(token: String, filter: PostFilter, limit: Int, offset: Int) =
        TimelineResponse(emptyList())
    override suspend fun getFollowingTimeline(token: String, filter: PostFilter, limit: Int, offset: Int) =
        FollowingTimelineResponse(emptyList())
    override suspend fun getPostCount(token: String, tab: String, filter: PostFilter) =
        PostCountResponse(0)
    override suspend fun getDrafts(token: String) = DraftListResponse(emptyList())
    override suspend fun saveDraft(token: String, request: SaveDraftRequest): DraftItem = error("unused")
    override suspend fun issueUploadUrls(token: String, request: UploadUrlsRequest) =
        UploadUrlsResponse(emptyList())
    override suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray) = Unit
    override suspend fun createPost(token: String, request: CreatePostRequest): PostItem = error("unused")
    override suspend fun getPostDetail(token: String, postId: Long): PostDetailResponse = error("unused")
    override suspend fun createComment(token: String, postId: Long, body: String): PostItem = error("unused")
    override suspend fun toggleLike(token: String, postId: Long) = LikeToggleResponse(postId, true, 3)
    override suspend fun toggleShare(token: String, postId: Long) = ShareToggleResponse(postId, true, 1)
    override suspend fun votePoll(token: String, postId: Long, sortOrder: Int): PollVoteResponse = error("unused")
    override suspend fun deletePost(token: String, postId: Long) = DeletePostResponse(postId, "deleted")
}

private class FakeDmApi : DmApi {
    var roomsResponse: () -> DmRoomListResponse = {
        DmRoomListResponse(
            rooms = listOf(
                DmRoomSummary(
                    roomId = 1,
                    partner = DmPartner(2, "山田 花子", "student"),
                    lastMessageBody = "ありがとう！",
                    lastMessageAt = "2026-12-17T04:00:00Z",
                    unreadCount = 1,
                ),
            ),
            hasUnreadDm = true,
        )
    }
    var partner = DmPartner(2, "山田 花子", "student")
    val messages = mutableListOf(
        DmMessageItem(
            messageId = 1,
            roomId = 1,
            senderId = 2,
            isMine = false,
            body = "こんにちは",
            sentAt = "2026-12-17T03:00:00Z",
            isRead = true,
        ),
    )
    var uploadedCount = 0
    var fail401 = false
    var failNextListWith: Throwable? = null
    /** ページ当たりの返却上限(テストで小さいページサイズを試すときに上書きする)。 */
    var pageLimitOverride: Int? = null
    /** 受け取った after_id と before_id の記録。 */
    val afterIds = mutableListOf<Long?>()
    val beforeIds = mutableListOf<Long?>()
    /** 過去取得(before_id 付き)の応答をテストが開けるまで止めておく門(通信中の取り消しを試すため)。 */
    var beforeGate: CompletableDeferred<Unit>? = null

    override suspend fun listRooms(token: String): DmRoomListResponse {
        if (fail401) throw ApiException(401, "未認証")
        return roomsResponse()
    }

    override suspend fun openRoom(token: String, partnerUserId: Long): OpenDmRoomResponse {
        if (fail401) throw ApiException(401, "未認証")
        return OpenDmRoomResponse(roomId = 1, partner = partner, created = true)
    }

    override suspend fun listMessages(
        token: String,
        roomId: Long,
        afterId: Long?,
        beforeId: Long?,
        limit: Int,
    ): DmMessagesResponse {
        if (fail401) throw ApiException(401, "未認証")
        if (beforeId != null) beforeGate?.await()
        failNextListWith?.let { err ->
            failNextListWith = null
            throw err
        }
        afterIds.add(afterId)
        beforeIds.add(beforeId)
        val effectiveLimit = pageLimitOverride ?: limit
        val sorted = messages.sortedBy { it.messageId }
        val (page, hasMore) = when {
            afterId != null -> {
                val newer = sorted.filter { it.messageId > afterId }
                newer.take(effectiveLimit) to (newer.size > effectiveLimit)
            }
            beforeId != null -> {
                val older = sorted.filter { it.messageId < beforeId }
                older.takeLast(effectiveLimit) to (older.size > effectiveLimit)
            }
            else -> {
                sorted.takeLast(effectiveLimit) to (sorted.size > effectiveLimit)
            }
        }
        val responsePartner = if (afterId != null || beforeId != null) partner.copy(iconUrl = null) else partner
        return DmMessagesResponse(roomId = roomId, partner = responsePartner, messages = page, hasMore = hasMore)
    }

    override suspend fun issueUploadUrls(token: String, request: UploadUrlsRequest): UploadUrlsResponse {
        return UploadUrlsResponse(
            uploads = request.files.mapIndexed { idx, spec ->
                IssuedUploadUrl(
                    uploadUrl = "/dev/media/upload/t$idx",
                    storagePath = "dm/1/file$idx.jpg",
                    method = "PUT",
                    contentType = spec.contentType,
                    expiresInSecs = 300,
                )
            },
        )
    }

    override suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray) {
        uploadedCount++
    }

    override suspend fun sendMessage(token: String, roomId: Long, request: SendDmRequest): DmMessageItem {
        val nextId = (messages.maxOfOrNull { it.messageId } ?: 0L) + 1L
        val created = DmMessageItem(
            messageId = nextId,
            roomId = roomId,
            senderId = 1,
            isMine = true,
            body = request.body,
            sentAt = "2026-12-17T04:10:00Z",
            isRead = false,
            media = request.media?.storagePaths?.mapIndexed { idx, p ->
                DmMediaItem(idx + 1, request.media.fileKind, "https://signed.example/$p")
            } ?: emptyList(),
        )
        messages.add(created)
        return created
    }
}

class SearchDmPresentersTest {

    @Test
    fun sd15_話題を読み込んだ時刻を覚え_失敗では変えない() = runTest {
        val api = FakeSearchApi()
        var clock = 1_797_819_600L // 2026-12-21T02:20:00Z(11:20 JST)
        val presenter = SearchPresenter(api, StubPostApi(), SearchDmTokenStorage(), nowEpochSeconds = { clock })
        assertNull(presenter.state.value.discoverLoadedAtEpochSeconds)

        presenter.loadDiscover()
        assertEquals(1_797_819_600L, presenter.state.value.discoverLoadedAtEpochSeconds)
        assertEquals("11:20 更新", trendingUpdatedLabel(presenter.state.value.discoverLoadedAtEpochSeconds))

        clock += 600
        api.discoverResult = { throw IllegalStateException("network") }
        presenter.loadDiscover()
        assertEquals(1_797_819_600L, presenter.state.value.discoverLoadedAtEpochSeconds)
    }

    @Test
    fun sd15_検索前情報の読み込みと全角空白拒否とタブ切替とresetを確認できる() = runTest {
        val api = FakeSearchApi()
        val tokens = SearchDmTokenStorage()
        val presenter = SearchPresenter(api, StubPostApi(), tokens)

        presenter.loadDiscover()
        assertEquals(listOf("図書館"), presenter.state.value.recentKeywords)
        assertEquals("4限 情報処理演習", presenter.state.value.nextSchedule?.title)

        // 全角スペースのみは API を呼ばずにエラー表示
        presenter.submitSearch("　  　")
        assertNotNull(presenter.state.value.errorMessage)
        assertTrue(api.recordedCalls.isEmpty())

        // キーワード検索は履歴記録あり(true)、タブ切替は履歴記録なし(false)
        presenter.submitSearch("　図書館 ")
        assertEquals("図書館", presenter.state.value.activeKeyword)
        assertEquals(1, presenter.state.value.posts.size)
        assertEquals(Triple("図書館", SearchTab.POPULAR, true), api.recordedCalls[0])

        presenter.selectTab(SearchTab.USERS)
        assertEquals(Triple("図書館", SearchTab.USERS, false), api.recordedCalls[1])
        assertEquals("山田 花子", presenter.state.value.users.first().displayName)

        // いいね操作の反映と reset
        presenter.selectTab(SearchTab.POPULAR)
        presenter.toggleLike(100)
        assertEquals(3, presenter.state.value.posts.first().likeCount)

        presenter.reset()
        assertNull(presenter.state.value.activeKeyword)
        assertTrue(presenter.state.value.recentKeywords.isEmpty())
    }

    @Test
    fun sd15_検索の応答待ちに検索前の画面へ戻ったら届いた応答で結果画面に戻らない() = runTest {
        val api = FakeSearchApi()
        val presenter = SearchPresenter(api, StubPostApi(), SearchDmTokenStorage())
        val gate = CompletableDeferred<Unit>()
        api.searchGate = gate

        val pending = launch { presenter.submitSearch("図書館") }
        runCurrent()
        assertTrue(presenter.state.value.isLoading)

        api.searchGate = null
        presenter.backToDiscover()
        gate.complete(Unit)
        pending.join()
        advanceUntilIdle()

        assertNull(presenter.state.value.activeKeyword)
        assertTrue(presenter.state.value.posts.isEmpty())
    }

    @Test
    fun sd17_dm一覧の取得と401セッション切れとresetを確認できる() = runTest {
        val api = FakeDmApi()
        val tokens = SearchDmTokenStorage()
        val presenter = DmListPresenter(api, tokens)

        presenter.load()
        assertTrue(presenter.state.value.hasUnreadDm)
        assertEquals(1, presenter.state.value.rooms.size)
        assertEquals(1L, presenter.state.value.rooms.first().unreadCount)

        api.fail401 = true
        presenter.load()
        assertTrue(presenter.state.value.sessionExpired)
        assertNull(tokens.token)

        presenter.reset()
        assertFalse(presenter.state.value.sessionExpired)
        assertTrue(presenter.state.value.rooms.isEmpty())
    }

    @Test
    fun sd18_dmトークの開室と写真送信とポーリングと絵文字300文字上限を確認できる() = runTest {
        val api = FakeDmApi()
        val tokens = SearchDmTokenStorage()
        val picker = SearchDmMediaPicker(
            photoResult = MediaPickResult.Success(
                listOf(PickedMedia(byteArrayOf(1, 2, 3), "image/jpeg", "a.jpg", isVideo = false)),
            ),
        )
        val presenter = DmChatPresenter(
            initialRoomId = null,
            initialPartnerUserId = 2,
            api = api,
            tokenStorage = tokens,
            mediaPicker = picker,
        )

        presenter.loadInitial()
        assertEquals(1L, presenter.state.value.roomId)
        assertEquals(1, presenter.state.value.messages.size)

        // 空送信はエラー
        assertFalse(presenter.sendMessage())
        assertNotNull(presenter.state.value.validationError)

        // 絵文字 300 個は通るが 301 個はコードポイント数で断る
        val emoji301 = "\uD83D\uDE00".repeat(301)
        presenter.updateMessageInput(emoji301)
        assertEquals(301, presenter.state.value.bodyCodePointCount())
        assertFalse(presenter.sendMessage())

        // 写真添付 + 本文送信 -> アップロード URL 発行 → PUT → 送信
        presenter.updateMessageInput("写真送ります")
        presenter.pickPhotos()
        assertEquals(1, presenter.state.value.attachedMedia.size)
        assertTrue(presenter.sendMessage())
        assertEquals(1, api.uploadedCount)
        assertEquals(2, presenter.state.value.messages.size)
        assertEquals("", presenter.state.value.messageInput)

        // 相手から新着が届いたあとにポーリングすると差分だけ追加される(ADR-0092)
        api.messages.add(
            DmMessageItem(
                messageId = 3,
                roomId = 1,
                senderId = 2,
                isMine = false,
                body = "見ました！",
                sentAt = "2026-12-17T04:15:00Z",
                isRead = true,
            ),
        )
        presenter.pollNewMessages()
        assertEquals(3, presenter.state.value.messages.size)
        assertEquals("見ました！", presenter.state.value.messages.last().body)
    }

    @Test
    fun sd18_相手の新着の後に自分が送信してもポーリングで相手の新着を取りこぼさない() = runTest {
        val api = FakeDmApi()
        val presenter = DmChatPresenter(
            initialRoomId = 1,
            initialPartnerUserId = null,
            api = api,
            tokenStorage = SearchDmTokenStorage(),
            mediaPicker = SearchDmMediaPicker(),
        )
        presenter.loadInitial()

        // 相手が 2 を送り、次のポーリングより先に自分が 3 を送る
        api.messages.add(
            DmMessageItem(
                messageId = 2,
                roomId = 1,
                senderId = 2,
                isMine = false,
                body = "いま図書館です",
                sentAt = "2026-12-17T04:05:00Z",
                isRead = true,
            ),
        )
        presenter.updateMessageInput("了解です")
        assertTrue(presenter.sendMessage())
        presenter.pollNewMessages()

        // 送信の応答ではカーソルを進めないので、ポーリングは after_id=1 で 2 と 3 を受け取る
        assertEquals(1L, api.afterIds.last())
        assertEquals(listOf(1L, 2L, 3L), presenter.state.value.messages.map { it.messageId })

        // 次のポーリングは 3 より後だけを聞く
        presenter.pollNewMessages()
        assertEquals(3L, api.afterIds.last())
        assertEquals(listOf(1L, 2L, 3L), presenter.state.value.messages.map { it.messageId })
    }

    @Test
    fun sd15_検索結果と次の予定からプロフィールとイベント詳細とカレンダーへ正しいIDと日付を渡す() = runTest {
        val presenter = SearchPresenter(
            FakeSearchApi(),
            StubPostApi(),
            SearchDmTokenStorage(),
        )
        var openedUserId: Long? = null
        presenter.openUser(42L) { openedUserId = it }
        assertEquals(42L, openedUserId)

        var openedEventId: Long? = null
        presenter.openEvent(77L) { openedEventId = it }
        assertEquals(77L, openedEventId)

        // ユーザー予定(UTC 2026-12-17T16:00:00Z = JST 2026-12-18 01:00) → JST 2026-12-18 + scheduleId
        var calDate: jp.kamatta.app.util.JstDate? = null
        var calScheduleId: Long? = null
        var nextEventId: Long? = null
        presenter.openNextSchedule(
            item = NextScheduleItem(
                kind = "user_schedule",
                id = 91L,
                title = "データベース演習",
                startsAt = "2026-12-17T16:00:00Z",
                endsAt = "2026-12-17T17:30:00Z",
            ),
            onOpenEventDetail = { nextEventId = it },
            onOpenCalendar = { date, scheduleId ->
                calDate = date
                calScheduleId = scheduleId
            },
        )
        assertNull(nextEventId)
        assertEquals(jp.kamatta.app.util.JstDate(2026, 12, 18), calDate)
        assertEquals(91L, calScheduleId)

        // イベントの次の予定はイベント詳細(sd08)を直接開き、カレンダーは開かない
        calDate = null
        calScheduleId = null
        presenter.openNextSchedule(
            item = NextScheduleItem(
                kind = "event",
                id = 12L,
                title = "新歓イベント",
                startsAt = "2026-12-20T01:00:00Z",
                endsAt = "2026-12-20T03:00:00Z",
            ),
            onOpenEventDetail = { nextEventId = it },
            onOpenCalendar = { date, scheduleId ->
                calDate = date
                calScheduleId = scheduleId
            },
        )
        assertEquals(12L, nextEventId)
        assertNull(calDate)
        assertNull(calScheduleId)
    }

    @Test
    fun sd18_DMメッセージ通報は相手のメッセージIDだけを通報画面へ渡す() = runTest {
        val api = FakeDmApi()
        val presenter = DmChatPresenter(
            initialRoomId = 1,
            initialPartnerUserId = null,
            api = api,
            tokenStorage = SearchDmTokenStorage(),
            mediaPicker = SearchDmMediaPicker(),
        )
        val partnerMsg = DmMessageItem(
            messageId = 501L,
            roomId = 1L,
            senderId = 2L,
            isMine = false,
            body = "不適切なメッセージ",
            sentAt = "2026-12-17T04:00:00Z",
            isRead = true,
        )
        val myMsg = partnerMsg.copy(messageId = 502L, senderId = 1L, isMine = true)

        var reportedId: Long? = null
        presenter.reportMessage(myMsg) { reportedId = it }
        assertNull(reportedId)

        presenter.reportMessage(partnerMsg) { reportedId = it }
        assertEquals(501L, reportedId)
    }

    @Test
    fun sd18_ポーリングで同じ相手のiconUrlがnullまたは別トークンでも前のiconUrlを保ち退会や停止なら消す() = runTest {
        val api = FakeDmApi()
        api.partner = DmPartner(
            userId = 2,
            displayName = "山田 花子",
            userType = "student",
            iconUrl = "/dev/media/files/tok1",
            isDeleted = false,
            canSend = true,
        )
        val presenter = DmChatPresenter(
            initialRoomId = 1,
            initialPartnerUserId = null,
            api = api,
            tokenStorage = SearchDmTokenStorage(),
            mediaPicker = SearchDmMediaPicker(),
        )
        presenter.loadInitial()
        assertEquals("/dev/media/files/tok1", presenter.state.value.partner?.iconUrl)

        // backend が after_id ありのポーリングで icon_url = null を返しても前の iconUrl を保つ
        api.partner = api.partner.copy(iconUrl = null)
        presenter.pollNewMessages()
        assertEquals("/dev/media/files/tok1", presenter.state.value.partner?.iconUrl)

        // 新しい署名トークンが返っても同じ有効な相手なら前の iconUrl を保ち再読み込みしない
        api.partner = api.partner.copy(iconUrl = "/dev/media/files/tok2")
        presenter.pollNewMessages()
        assertEquals("/dev/media/files/tok1", presenter.state.value.partner?.iconUrl)

        // 相手が退会・利用停止になったらアイコンを消し送信不可に更新する
        api.partner = api.partner.copy(iconUrl = null, isDeleted = false, canSend = false)
        presenter.pollNewMessages()
        assertNull(presenter.state.value.partner?.iconUrl)
        assertFalse(presenter.state.value.canSendToPartner)
    }

    @Test
    fun sd18_過去メッセージをbefore_idでさかのぼりアイコン保持とポーリング非重複と終了判定を確認できる() = runTest {
        val api = FakeDmApi()
        api.partner = DmPartner(
            userId = 2,
            displayName = "山田 花子",
            userType = "student",
            iconUrl = "/dev/media/files/partner-icon",
            isDeleted = false,
            canSend = true,
        )
        api.messages.clear()
        for (id in 1L..5L) {
            api.messages.add(
                DmMessageItem(
                    messageId = id,
                    roomId = 1,
                    senderId = if (id % 2L == 1L) 2L else 1L,
                    isMine = id % 2L == 0L,
                    body = "メッセージ$id",
                    sentAt = "2026-12-17T03:0$id:00Z",
                    isRead = true,
                ),
            )
        }
        api.pageLimitOverride = 2

        val presenter = DmChatPresenter(
            initialRoomId = 1,
            initialPartnerUserId = null,
            api = api,
            tokenStorage = SearchDmTokenStorage(),
            mediaPicker = SearchDmMediaPicker(),
        )

        // 初期取得: 最新 2 件 [4, 5], hasMoreOlder=true, アイコンあり
        presenter.loadInitial()
        assertEquals(listOf(4L, 5L), presenter.state.value.messages.map { it.messageId })
        assertTrue(presenter.state.value.hasMoreOlder)
        assertEquals("/dev/media/files/partner-icon", presenter.state.value.partner?.iconUrl)

        // 過去ページ 1 回目: before_id=4 で [2, 3] を先頭に追加、アイコン保持、hasMoreOlder=true
        val prepended1 = presenter.loadOlderMessages()
        assertEquals(2, prepended1)
        assertEquals(4L, api.beforeIds.last())
        assertEquals(listOf(2L, 3L, 4L, 5L), presenter.state.value.messages.map { it.messageId })
        assertTrue(presenter.state.value.hasMoreOlder)
        assertEquals("/dev/media/files/partner-icon", presenter.state.value.partner?.iconUrl)

        // 新着 6 通目が届いた状態でポーリング: 重複せず末尾に追加され、hasMoreOlder は true のまま
        api.messages.add(
            DmMessageItem(
                messageId = 6L,
                roomId = 1,
                senderId = 2L,
                isMine = false,
                body = "新着6",
                sentAt = "2026-12-17T03:06:00Z",
                isRead = true,
            ),
        )
        presenter.pollNewMessages()
        assertEquals(5L, api.afterIds.last())
        assertEquals(listOf(2L, 3L, 4L, 5L, 6L), presenter.state.value.messages.map { it.messageId })
        assertTrue(presenter.state.value.hasMoreOlder)

        // 過去取得が失敗しても既存のメッセージは維持され isLoadingOlder が false に戻る
        api.failNextListWith = ApiException(500, "一時エラー")
        assertEquals(0, presenter.loadOlderMessages())
        assertFalse(presenter.state.value.isLoadingOlder)
        assertNotNull(presenter.state.value.errorMessage)
        assertEquals(listOf(2L, 3L, 4L, 5L, 6L), presenter.state.value.messages.map { it.messageId })

        // 過去ページ 2 回目: before_id=2 で [1] を追加し hasMoreOlder=false
        val prepended2 = presenter.loadOlderMessages()
        assertEquals(1, prepended2)
        assertEquals(2L, api.beforeIds.last())
        assertEquals(listOf(1L, 2L, 3L, 4L, 5L, 6L), presenter.state.value.messages.map { it.messageId })
        assertFalse(presenter.state.value.hasMoreOlder)

        // hasMoreOlder=false の後は API を呼ばない
        val beforeCalls = api.beforeIds.size
        assertEquals(0, presenter.loadOlderMessages())
        assertEquals(beforeCalls, api.beforeIds.size)
    }

    private fun dmMessagesApi(ids: LongRange, pageLimit: Int): FakeDmApi {
        val api = FakeDmApi()
        api.messages.clear()
        for (id in ids) {
            api.messages.add(
                DmMessageItem(
                    messageId = id,
                    roomId = 1,
                    senderId = 2L,
                    isMine = false,
                    body = "メッセージ$id",
                    sentAt = "2026-12-17T03:00:00Z",
                    isRead = true,
                ),
            )
        }
        api.pageLimitOverride = pageLimit
        return api
    }

    @Test
    fun sd18_過去取得の通信中に取り消されたらエラーにせず読み込み中だけ戻す() = runTest {
        val api = dmMessagesApi(1L..5L, pageLimit = 2)
        val presenter = DmChatPresenter(
            initialRoomId = 1,
            initialPartnerUserId = null,
            api = api,
            tokenStorage = SearchDmTokenStorage(),
            mediaPicker = SearchDmMediaPicker(),
        )
        presenter.loadInitial()
        assertEquals(listOf(4L, 5L), presenter.state.value.messages.map { it.messageId })

        val gate = CompletableDeferred<Unit>()
        api.beforeGate = gate
        val job = launch { presenter.loadOlderMessages() }
        runCurrent()
        assertTrue(presenter.state.value.isLoadingOlder)

        job.cancel()
        advanceUntilIdle()

        assertTrue(job.isCancelled)
        assertFalse(presenter.state.value.isLoadingOlder)
        assertNull(presenter.state.value.errorMessage)
        assertEquals(listOf(4L, 5L), presenter.state.value.messages.map { it.messageId })
        assertTrue(presenter.state.value.hasMoreOlder)

        // 取り消しの後も、もう一度読み込める
        api.beforeGate = null
        assertEquals(2, presenter.loadOlderMessages())
        assertEquals(listOf(2L, 3L, 4L, 5L), presenter.state.value.messages.map { it.messageId })
    }

    @Test
    fun sd18_過去取得は通信が終わってから先頭へ足し件数を返す() = runTest {
        val api = dmMessagesApi(1L..5L, pageLimit = 2)
        val presenter = DmChatPresenter(
            initialRoomId = 1,
            initialPartnerUserId = null,
            api = api,
            tokenStorage = SearchDmTokenStorage(),
            mediaPicker = SearchDmMediaPicker(),
        )
        presenter.loadInitial()

        val gate = CompletableDeferred<Unit>()
        api.beforeGate = gate
        val result = CompletableDeferred<Int>()
        launch { result.complete(presenter.loadOlderMessages()) }
        runCurrent()
        assertTrue(presenter.state.value.isLoadingOlder)
        assertEquals(listOf(4L, 5L), presenter.state.value.messages.map { it.messageId })

        gate.complete(Unit)
        advanceUntilIdle()

        assertEquals(2, result.await())
        assertFalse(presenter.state.value.isLoadingOlder)
        assertNull(presenter.state.value.errorMessage)
        assertEquals(listOf(2L, 3L, 4L, 5L), presenter.state.value.messages.map { it.messageId })
    }

    @Test
    fun sd18_位置の目印は先頭行が見えていても0に丸めず負のoffsetで覚える() {
        // 先頭の「古いメッセージを読み込む」行が見えていて、メッセージ 4 は画面の上から 48px の所にある
        val withHeader = captureDmScrollAnchor(listOf("load_older_header" to 0, 4L to 48, 5L to 120))
        assertEquals(DmScrollAnchor(messageId = 4L, scrollOffset = -48), withHeader)

        // 先頭行が隠れ、メッセージ 4 の上端が 20px 画面外にある
        val scrolled = captureDmScrollAnchor(listOf(4L to -20, 5L to 60))
        assertEquals(DmScrollAnchor(messageId = 4L, scrollOffset = 20), scrolled)

        // メッセージ行が見えていなければ目印は無い
        assertNull(captureDmScrollAnchor(listOf("load_older_header" to 0)))
    }

    @Test
    fun sd18_位置を戻す行は先頭へ足した後のメッセージの位置に先頭行の数を足す() {
        val messages = (2L..5L).map {
            DmMessageItem(
                messageId = it,
                roomId = 1,
                senderId = 2L,
                isMine = false,
                body = "メッセージ$it",
                sentAt = "2026-12-17T03:00:00Z",
                isRead = true,
            )
        }
        val anchor = DmScrollAnchor(messageId = 4L, scrollOffset = -48)
        assertEquals(3, dmAnchorRestoreIndex(anchor, messages, headerCount = 1))
        assertEquals(2, dmAnchorRestoreIndex(anchor, messages, headerCount = 0))
        assertNull(dmAnchorRestoreIndex(DmScrollAnchor(99L, 0), messages, headerCount = 1))
    }

    @Test
    fun sd18_空ルームのポーリングはafterId_0で差分取得し前のiconUrlを保つ() = runTest {
        val api = FakeDmApi()
        api.messages.clear()
        api.partner = DmPartner(
            userId = 2,
            displayName = "山田 花子",
            userType = "student",
            iconUrl = "/dev/media/files/tok1",
            isDeleted = false,
            canSend = true,
        )
        val presenter = DmChatPresenter(
            initialRoomId = 1,
            initialPartnerUserId = null,
            api = api,
            tokenStorage = SearchDmTokenStorage(),
            mediaPicker = SearchDmMediaPicker(),
        )

        presenter.loadInitial()
        assertTrue(presenter.state.value.messages.isEmpty())
        assertEquals("/dev/media/files/tok1", presenter.state.value.partner?.iconUrl)

        // backend が after_id=0 の差分ポーリングで icon_url=null を返しても前の iconUrl を保つ
        api.partner = api.partner.copy(iconUrl = null)
        presenter.pollNewMessages()
        presenter.pollNewMessages()

        assertEquals(listOf(null, 0L, 0L), api.afterIds)
        assertEquals("/dev/media/files/tok1", presenter.state.value.partner?.iconUrl)

        // 最初のメッセージが届いたら after_id=0 で取得でき、次のポーリングは新 ID を使う
        api.messages.add(
            DmMessageItem(
                messageId = 10,
                roomId = 1,
                senderId = 2,
                isMine = false,
                body = "はじめまして",
                sentAt = "2026-12-17T04:20:00Z",
                isRead = true,
            ),
        )
        presenter.pollNewMessages()
        assertEquals(0L, api.afterIds.last())
        assertEquals(listOf(10L), presenter.state.value.messages.map { it.messageId })
        assertEquals("/dev/media/files/tok1", presenter.state.value.partner?.iconUrl)

        presenter.pollNewMessages()
        assertEquals(10L, api.afterIds.last())
    }

    @Test
    fun sd18_本文も添付も残っていないDM吹き出しには画像読み込み失敗の代替文言を返す() {
        val base = DmMessageItem(
            messageId = 1,
            roomId = 1,
            senderId = 2,
            isMine = false,
            body = null,
            sentAt = "2026-12-17T04:00:00Z",
            isRead = true,
            media = emptyList(),
        )
        assertEquals("画像を読み込めませんでした", dmEmptyBubbleFallbackText(base))
        assertEquals("画像を読み込めませんでした", dmEmptyBubbleFallbackText(base.copy(body = "  ")))
        assertNull(dmEmptyBubbleFallbackText(base.copy(body = "こんにちは")))
        assertNull(
            dmEmptyBubbleFallbackText(
                base.copy(media = listOf(DmMediaItem(1, "photo", "/dev/media/files/ok"))),
            ),
        )
    }
}
