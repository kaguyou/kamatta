package jp.kamatta.app.ui

import jp.kamatta.app.data.ApiException
import jp.kamatta.app.data.BuildingDto
import jp.kamatta.app.data.BuildingInfoResponse
import jp.kamatta.app.data.BuildingsResponse
import jp.kamatta.app.data.CongestionSummaryDto
import jp.kamatta.app.data.CreateEventRequest
import jp.kamatta.app.data.CreateFacilityUsePlanRequest
import jp.kamatta.app.data.CreatePostRequest
import jp.kamatta.app.data.DeleteEventQuestionResponse
import jp.kamatta.app.data.DeleteEventResponse
import jp.kamatta.app.data.DeletePostResponse
import jp.kamatta.app.data.DepartmentItem
import jp.kamatta.app.data.DepartmentsResponse
import jp.kamatta.app.data.DraftItem
import jp.kamatta.app.data.DraftListResponse
import jp.kamatta.app.data.EventAnnouncementDto
import jp.kamatta.app.data.EventApi
import jp.kamatta.app.data.EventCancelParticipationResponse
import jp.kamatta.app.data.EventCountResponse
import jp.kamatta.app.data.EventDetailDto
import jp.kamatta.app.data.EventJoinResponse
import jp.kamatta.app.data.EventLikeToggleResponse
import jp.kamatta.app.data.EventListItemDto
import jp.kamatta.app.data.EventListResponse
import jp.kamatta.app.data.EventQuestionDto
import jp.kamatta.app.data.EventQuestionReplyDto
import jp.kamatta.app.data.EventShareToggleResponse
import jp.kamatta.app.data.EventSortOption
import jp.kamatta.app.data.EventVenueTypeOption
import jp.kamatta.app.data.FacilitiesResponse
import jp.kamatta.app.data.FacilityApi
import jp.kamatta.app.data.FacilityDto
import jp.kamatta.app.data.FacilityUsePlanItemDto
import jp.kamatta.app.data.FloorScheduleResponse
import jp.kamatta.app.data.FloorsResponse
import jp.kamatta.app.data.FollowingTimelineResponse
import jp.kamatta.app.data.IssuedUploadUrl
import jp.kamatta.app.data.LikeToggleResponse
import jp.kamatta.app.data.PollVoteResponse
import jp.kamatta.app.data.PostApi
import jp.kamatta.app.data.PostCountResponse
import jp.kamatta.app.data.PostDetailResponse
import jp.kamatta.app.data.PostFilter
import jp.kamatta.app.data.PostItem
import jp.kamatta.app.data.SaveDraftRequest
import jp.kamatta.app.data.ShareToggleResponse
import jp.kamatta.app.data.TimelineResponse
import jp.kamatta.app.data.UpdateEventRequest
import jp.kamatta.app.data.UploadFileSpec
import jp.kamatta.app.data.UploadUrlsRequest
import jp.kamatta.app.data.UploadUrlsResponse
import jp.kamatta.app.platform.MediaPickResult
import jp.kamatta.app.platform.MediaPicker
import jp.kamatta.app.platform.PickedMedia
import jp.kamatta.app.platform.TokenStorage
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.toUtcMidnightMillis
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.test.runTest

private class FakeEventTokenStorage(initial: String? = "tok") : TokenStorage {
    var value: String? = initial
    override fun load(): String? = value
    override fun save(token: String) {
        value = token
    }
    override fun clear() {
        value = null
    }
}

private fun listItem(
    id: Long,
    title: String = "イベント$id",
    isOrganizer: Boolean = false,
) = EventListItemDto(
    eventId = id,
    organizerId = 7,
    organizerDisplayName = "学生会",
    title = title,
    startsAt = "2026-12-24T08:00:00Z",
    endsAt = "2026-12-24T10:00:00Z",
    venueType = "on_campus",
    facilityId = 11,
    facilityName = "305",
    visibility = "whole_campus",
    isOrganizer = isOrganizer,
)

private fun detail(
    id: Long = 5,
    isOrganizer: Boolean = false,
    status: String = "scheduled",
    participation: String? = null,
    entryClosed: Boolean = false,
    questions: List<EventQuestionDto> = emptyList(),
    unanswered: Long = 0,
) = EventDetailDto(
    eventId = id,
    organizerId = 7,
    organizerDisplayName = "学生会",
    title = "新歓交流会",
    startsAt = "2026-12-24T08:00:00Z",
    endsAt = "2026-12-24T10:00:00Z",
    doorsOpenAt = "2026-12-24T07:30:00Z",
    venueType = "on_campus",
    facilityId = 11,
    facilityName = "305",
    buildingId = 1,
    buildingName = "3号館",
    floorNumber = 3,
    visibility = "selected_departments",
    visibilityDepartmentIds = listOf(2),
    hasCapacity = true,
    capacity = 10,
    entryDeadline = "2026-12-23T14:59:00Z",
    eventStatus = status,
    cancelReason = if (status == "canceled") "雨" else null,
    participantCount = 4,
    remainingCapacity = 6,
    myParticipationStatus = participation,
    isOrganizer = isOrganizer,
    isEntryClosed = entryClosed,
    hasCoverImage = true,
    questions = questions,
    unansweredQuestionCount = unanswered,
)

private class FakeEventApi : EventApi {
    var events: List<EventListItemDto> = listOf(listItem(1), listItem(2, isOrganizer = true))
    var detail: EventDetailDto = detail()
    var lastListArgs: Triple<EventSortOption, Boolean, PostFilter>? = null
    var lastCountArgs: Pair<Boolean, PostFilter>? = null
    var countCalls: Int = 0
    var countProvider: (Boolean, PostFilter) -> Long = { participating, filter ->
        when {
            participating -> 1L
            filter.grade != null -> 2L
            filter.departmentId != null -> 3L
            filter.college != null -> 4L
            else -> 5L
        }
    }
    var failWith: ApiException? = null
    var joinFailure: ApiException? = null
    var createRequest: CreateEventRequest? = null
    var updateRequest: UpdateEventRequest? = null
    var uploaded: MutableList<String> = mutableListOf()
    var deletedEventIds: MutableList<Long> = mutableListOf()
    var calls: MutableList<String> = mutableListOf()

    private fun check() {
        failWith?.let { throw it }
    }

    override suspend fun listEvents(
        token: String,
        sort: EventSortOption,
        participatingOnly: Boolean,
        filter: PostFilter,
        limit: Int,
        offset: Int,
    ): EventListResponse {
        check()
        lastListArgs = Triple(sort, participatingOnly, filter)
        return EventListResponse(if (participatingOnly) emptyList() else events)
    }

    override suspend fun getEventCount(
        token: String,
        participatingOnly: Boolean,
        filter: PostFilter,
    ): EventCountResponse {
        check()
        countCalls += 1
        lastCountArgs = participatingOnly to filter
        return EventCountResponse(countProvider(participatingOnly, filter))
    }

    override suspend fun listOwnEvents(token: String, limit: Int, offset: Int): EventListResponse {
        check()
        return EventListResponse(events)
    }

    override suspend fun listUserEvents(
        token: String,
        userId: Long,
        limit: Int,
        offset: Int,
    ): EventListResponse {
        check()
        return EventListResponse(events)
    }

    override suspend fun getEventDetail(token: String, eventId: Long): EventDetailDto {
        calls += "detail"
        check()
        return detail
    }

    override suspend fun issueCoverUploadUrl(token: String, spec: UploadFileSpec): IssuedUploadUrl {
        calls += "issue:${spec.contentType}:${spec.sizeBytes}"
        return IssuedUploadUrl("/dev/media/upload/x", "events/7/abc.png", "PUT", spec.contentType, 600)
    }

    override suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray) {
        uploaded += uploadUrl
    }

    override suspend fun createEvent(token: String, request: CreateEventRequest): EventDetailDto {
        check()
        createRequest = request
        return detail
    }

    override suspend fun updateEvent(token: String, eventId: Long, request: UpdateEventRequest): EventDetailDto {
        check()
        updateRequest = request
        return detail
    }

    override suspend fun deleteEvent(token: String, eventId: Long): DeleteEventResponse {
        check()
        deletedEventIds += eventId
        return DeleteEventResponse(eventId, "deleted")
    }

    override suspend fun cancelEvent(token: String, eventId: Long, cancelReason: String): EventDetailDto {
        check()
        calls += "cancel:$cancelReason"
        return detail.copy(eventStatus = "canceled", cancelReason = cancelReason)
    }

    override suspend fun toggleLike(token: String, eventId: Long): EventLikeToggleResponse {
        check()
        return EventLikeToggleResponse(eventId, liked = true, likeCount = 1)
    }

    override suspend fun toggleShare(token: String, eventId: Long): EventShareToggleResponse {
        check()
        return EventShareToggleResponse(eventId, shared = true, shareCount = 3)
    }

    override suspend fun joinEvent(token: String, eventId: Long): EventJoinResponse {
        joinFailure?.let { throw it }
        return EventJoinResponse(eventId, joined = true, alreadyJoined = false, participantCount = 5, remainingCapacity = 5)
    }

    override suspend fun cancelParticipation(token: String, eventId: Long): EventCancelParticipationResponse {
        check()
        return EventCancelParticipationResponse(eventId, canceled = true, participantCount = 3, remainingCapacity = 7)
    }

    override suspend fun createAnnouncement(token: String, eventId: Long, body: String): EventAnnouncementDto {
        check()
        calls += "announce:$body"
        return EventAnnouncementDto(99, eventId, 7, "学生会", body, "2026-12-17T05:00:00Z")
    }

    override suspend fun createQuestion(token: String, eventId: Long, body: String): EventQuestionDto {
        check()
        calls += "question:$body"
        return EventQuestionDto(
            questionId = 50,
            eventId = eventId,
            authorId = 9,
            authorDisplayName = "鈴木",
            isMine = true,
            body = body,
            postedAt = "2026-12-17T05:00:00Z",
            canDelete = true,
            canReply = true,
        )
    }

    override suspend fun createQuestionReply(
        token: String,
        eventId: Long,
        questionId: Long,
        body: String,
    ): EventQuestionReplyDto {
        check()
        return EventQuestionReplyDto(
            questionId = 60,
            eventId = eventId,
            replyToId = questionId,
            authorId = 7,
            authorDisplayName = "学生会",
            isOrganizer = true,
            isMine = true,
            body = body,
            postedAt = "2026-12-17T06:00:00Z",
        )
    }

    override suspend fun deleteQuestion(token: String, eventId: Long, questionId: Long): DeleteEventQuestionResponse {
        check()
        return DeleteEventQuestionResponse(questionId, "deleted")
    }
}

private class FakeEventFacilityApi : FacilityApi {
    override suspend fun listBuildings(token: String) =
        BuildingsResponse(listOf(BuildingDto(1, "3号館", "x:1,y:1"), BuildingDto(2, "6号館", "x:2,y:2")))
    override suspend fun getBuildingInfo(token: String, buildingId: Long): BuildingInfoResponse = error("未使用")
    override suspend fun listFloors(token: String, buildingId: Long) =
        FloorsResponse(if (buildingId == 1L) listOf(2, 3) else listOf(1))
    override suspend fun listFloorFacilities(token: String, buildingId: Long, floorNumber: Int) =
        FacilitiesResponse(listOf(FacilityDto(buildingId * 10 + floorNumber, buildingId, floorNumber, "部屋$floorNumber", 1)))
    override suspend fun listOutdoorFacilities(token: String) =
        FacilitiesResponse(listOf(FacilityDto(30, null, null, "中央広場", 1)))
    override suspend fun getFloorSchedules(token: String, buildingId: Long, floorNumber: Int): FloorScheduleResponse =
        error("未使用")
    override suspend fun getOutdoorSchedules(token: String): FloorScheduleResponse = error("未使用")
    override suspend fun selectCongestion(token: String, facilityId: Long, level: Int): CongestionSummaryDto =
        error("未使用")
    override suspend fun createUsePlan(token: String, request: CreateFacilityUsePlanRequest): FacilityUsePlanItemDto =
        error("未使用")
}

private class FakeEventPostApi : PostApi {
    var countCalls = 0
    override suspend fun getDepartments(token: String) = DepartmentsResponse(
        listOf(DepartmentItem(1, "ITカレッジ", "ITスペシャリスト科"), DepartmentItem(2, "ITカレッジ", "AIシステム科")),
    )
    override suspend fun getTimeline(token: String, filter: PostFilter, limit: Int, offset: Int): TimelineResponse = error("未使用")
    override suspend fun getFollowingTimeline(token: String, filter: PostFilter, limit: Int, offset: Int): FollowingTimelineResponse =
        error("未使用")
    override suspend fun getPostCount(token: String, tab: String, filter: PostFilter): PostCountResponse {
        countCalls++
        return PostCountResponse(3)
    }
    override suspend fun getDrafts(token: String): DraftListResponse = error("未使用")
    override suspend fun saveDraft(token: String, request: SaveDraftRequest): DraftItem = error("未使用")
    override suspend fun issueUploadUrls(token: String, request: UploadUrlsRequest): UploadUrlsResponse = error("未使用")
    override suspend fun uploadBinary(uploadUrl: String, contentType: String, bytes: ByteArray) = error("未使用")
    override suspend fun createPost(token: String, request: CreatePostRequest): PostItem = error("未使用")
    override suspend fun getPostDetail(token: String, postId: Long): PostDetailResponse = error("未使用")
    override suspend fun createComment(token: String, postId: Long, body: String): PostItem = error("未使用")
    override suspend fun toggleLike(token: String, postId: Long): LikeToggleResponse = error("未使用")
    override suspend fun toggleShare(token: String, postId: Long): ShareToggleResponse = error("未使用")
    override suspend fun votePoll(token: String, postId: Long, sortOrder: Int): PollVoteResponse = error("未使用")
    override suspend fun deletePost(token: String, postId: Long): DeletePostResponse = error("未使用")
}

private class FakeCoverPicker(var result: MediaPickResult = MediaPickResult.Cancelled) : MediaPicker {
    override suspend fun pickPhotos(maxCount: Int): MediaPickResult = result
    override suspend fun pickVideo(): MediaPickResult = MediaPickResult.Cancelled
}

class EventPresentersTest {
    // ---- sd07 イベント一覧 ----

    @Test
    fun sd07_並び順と参加中と絞り込みを条件に入れて読み直し参加中が無ければその旨を出す() = runTest {
        val api = FakeEventApi()
        val p = EventListPresenter(api, FakeEventTokenStorage())
        p.load()
        assertEquals(2, p.state.value.events.size)
        assertEquals(EventSortOption.SOONEST, api.lastListArgs?.first)

        p.selectSort(EventSortOption.POPULAR)
        assertEquals(EventSortOption.POPULAR, api.lastListArgs?.first)

        val filter = PostFilter(college = "ITカレッジ", grade = 2)
        p.applyFilter(filter)
        assertEquals(filter, api.lastListArgs?.third)
        p.clearFilter()
        assertEquals(PostFilter(), api.lastListArgs?.third)

        // sd07-19〜28: 参加中を押して 1 件も無ければ、その旨を出す
        p.toggleParticipating()
        assertEquals(true, api.lastListArgs?.second)
        assertTrue(p.state.value.showNoParticipatingMessage)
        p.toggleParticipating()
        assertFalse(p.state.value.showNoParticipatingMessage)
    }

    @Test
    fun sd07_いいね共有は件数を更新し範囲外は一覧から外す() = runTest {
        val api = FakeEventApi()
        val p = EventListPresenter(api, FakeEventTokenStorage())
        p.load()
        p.toggleLike(1)
        p.toggleShare(1)
        val first = p.state.value.events.first { it.eventId == 1L }
        assertTrue(first.likedByMe)
        assertEquals(1, first.likeCount)
        assertTrue(first.sharedByMe)
        assertEquals(3, first.shareCount)

        api.failWith = ApiException(404, "見つからない")
        p.toggleLike(2)
        assertNull(p.state.value.events.firstOrNull { it.eventId == 2L })
        assertEquals("このイベントは見つかりませんでした", p.state.value.infoMessage)
    }

    @Test
    fun sd40_一覧から削除すると消えて削除できなければ理由を出す() = runTest {
        val api = FakeEventApi()
        val p = EventListPresenter(api, FakeEventTokenStorage())
        p.load()
        assertTrue(p.deleteEvent(2))
        assertEquals(listOf(2L), api.deletedEventIds)
        assertEquals(listOf(1L), p.state.value.events.map { it.eventId })
        assertEquals("イベントを削除しました", p.state.value.infoMessage)

        api.failWith = ApiException(403, "主催者だけが削除できます")
        assertFalse(p.deleteEvent(1))
        assertTrue(p.state.value.errorMessage!!.contains("主催者だけが削除できます"))
        assertEquals(1, p.state.value.events.size)
    }

    @Test
    fun sd07_401ならトークンを消してログインへ戻しresetで状態を戻す() = runTest {
        val api = FakeEventApi()
        val storage = FakeEventTokenStorage()
        val p = EventListPresenter(api, storage)
        p.selectSort(EventSortOption.POPULAR)
        api.failWith = ApiException(401, "失効")
        p.load()
        assertTrue(p.state.value.sessionExpired)
        assertNull(storage.value)

        p.reset()
        assertFalse(p.state.value.sessionExpired)
        assertEquals(EventSortOption.SOONEST, p.state.value.sort)
        assertTrue(p.state.value.events.isEmpty())
    }

    // ---- sd08 イベント詳細 ----

    @Test
    fun sd08_参加ボタンは中止_参加中_受付終了_未参加で出し分ける() = runTest {
        val api = FakeEventApi()
        val p = EventDetailPresenter(5, api, FakeEventTokenStorage())
        api.detail = detail(status = "canceled", participation = "participating")
        p.load()
        assertEquals(JoinButtonState.HIDDEN, p.state.value.joinButton)
        assertFalse(p.state.value.canInteract)

        api.detail = detail(participation = "participating", entryClosed = true)
        p.load()
        assertEquals(JoinButtonState.CANCEL, p.state.value.joinButton)

        api.detail = detail(participation = "canceled", entryClosed = true)
        p.load()
        assertEquals(JoinButtonState.CLOSED, p.state.value.joinButton)

        api.detail = detail()
        p.load()
        assertEquals(JoinButtonState.JOIN, p.state.value.joinButton)
    }

    @Test
    fun sd08_見つからないイベントはnotFoundにする() = runTest {
        val api = FakeEventApi().apply { failWith = ApiException(404, "見つからない") }
        val p = EventDetailPresenter(5, api, FakeEventTokenStorage())
        p.load()
        assertTrue(p.state.value.notFound)
        assertNull(p.state.value.event)
    }

    @Test
    fun sd08_参加と取り消しで人数とボタンが変わり断られたら理由を出して読み直す() = runTest {
        val api = FakeEventApi()
        val p = EventDetailPresenter(5, api, FakeEventTokenStorage())
        p.load()
        p.join()
        assertEquals(JoinButtonState.CANCEL, p.state.value.joinButton)
        assertEquals(5L, p.state.value.event?.participantCount)
        assertEquals(5L, p.state.value.event?.remainingCapacity)

        p.cancelParticipation()
        assertEquals(JoinButtonState.JOIN, p.state.value.joinButton)
        assertEquals(3L, p.state.value.event?.participantCount)

        // sd08-51: 定員に達している → 理由を出し、詳細を読み直す
        api.joinFailure = ApiException(409, "定員に達しています")
        api.calls.clear()
        p.join()
        assertEquals("定員に達しています", p.state.value.errorMessage)
        assertEquals(listOf("detail"), api.calls)
    }

    @Test
    fun sd08_お知らせと質問と返信は空なら送らず送れたら画面に足す() = runTest {
        val api = FakeEventApi()
        val question = EventQuestionDto(10, 5, 9, "鈴木", "持ち物は？", "2026-12-17T03:00:00Z", canDelete = true, canReply = true)
        api.detail = detail(isOrganizer = true, questions = listOf(question), unanswered = 1)
        val p = EventDetailPresenter(5, api, FakeEventTokenStorage())
        p.load()

        // sd08-85: 本文が空なら送信できない
        assertFalse(p.postAnnouncement())
        assertEquals("本文を入力してください", p.state.value.validationError)
        assertTrue(api.calls.none { it.startsWith("announce") })

        p.updateAnnouncementInput("雨天決行")
        assertTrue(p.postAnnouncement())
        assertEquals("雨天決行", p.state.value.event?.announcements?.first()?.body)
        assertEquals("", p.state.value.announcementInput)

        // sd08-123: 主催者の回答で未回答が減る
        p.updateReplyInput(10, "不要です")
        assertTrue(p.postReply(10))
        val q = p.state.value.event!!.questions.single()
        assertEquals("不要です", q.replies.single().body)
        assertEquals(0L, p.state.value.event?.unansweredQuestionCount)

        // sd08-138: 回答を削除すると画面から消える
        p.deleteQuestion(60)
        assertTrue(p.state.value.event!!.questions.single().replies.isEmpty())

        p.updateQuestionInput("x".repeat(EVENT_TEXT_MAX_LENGTH + 1))
        assertFalse(p.postQuestion())
        p.updateQuestionInput("駐輪場はありますか")
        assertTrue(p.postQuestion())
        assertEquals("駐輪場はありますか", p.state.value.event?.questions?.first()?.body)
    }

    @Test
    fun sd08_中止は理由が要り中止できたら中止表示になり削除できたら閉じる() = runTest {
        val api = FakeEventApi()
        api.detail = detail(isOrganizer = true)
        val p = EventDetailPresenter(5, api, FakeEventTokenStorage())
        p.load()

        assertFalse(p.cancelEvent())
        assertEquals("中止理由を入力してください", p.state.value.validationError)

        p.updateCancelReasonInput("  雨のため  ")
        assertTrue(p.cancelEvent())
        assertTrue(api.calls.contains("cancel:雨のため"))
        assertTrue(p.state.value.event!!.isCanceled)
        assertEquals(JoinButtonState.HIDDEN, p.state.value.joinButton)

        p.deleteEvent()
        assertTrue(p.state.value.eventDeleted)
    }

    // ---- sd09 イベント投稿・編集 ----

    private fun editor(api: FakeEventApi, id: Long? = null, picker: MediaPicker = FakeCoverPicker()) =
        EventEditorPresenter(
            eventId = id,
            eventApi = api,
            facilityApi = FakeEventFacilityApi(),
            postApi = FakeEventPostApi(),
            tokenStorage = FakeEventTokenStorage(),
            mediaPicker = picker,
            today = "2026-12-24",
        )

    @Test
    fun sd09_新規は投稿の見出しで建物と階と施設を順に選べる() = runTest {
        val p = editor(FakeEventApi())
        p.loadInitial()
        val s = p.state.value
        assertEquals("イベント投稿", s.heading)
        assertEquals("投稿する", s.submitLabel)
        assertEquals("whole_campus", s.visibility)
        assertEquals(1L, s.selectedBuildingId)
        assertEquals(2, s.selectedFloor)
        assertEquals(2, s.departments.size)

        p.selectFloor(3)
        p.selectFacility(13)
        assertEquals(13L, p.state.value.selectedFacilityId)
        p.selectPlaceMode(PlaceMode.OUTDOOR)
        assertEquals(listOf("中央広場"), p.state.value.facilities.map { it.facilityName })
    }

    @Test
    fun sd09_必須と日時の条件を満たさなければ欄ごとの理由を出して送らない() = runTest {
        val api = FakeEventApi()
        val p = editor(api)
        p.loadInitial()
        p.updateStartTime("17:00")
        p.updateEndTime("16:00")
        p.updateDoorsOpen("17:30")
        p.updateDeadline("2026-12-25 10:00")
        p.selectVenueType(EventVenueTypeOption.OFF_CAMPUS)
        p.setVisibilitySelectedDepartments()
        p.setHasCapacity(true)
        assertFalse(p.submit())
        val errors = p.state.value.fieldErrors
        assertEquals("イベント名を入力してください", errors[EventField.TITLE])
        assertEquals("終了は開始より後にしてください", errors[EventField.END])
        assertEquals("開始時刻より前の時刻を入れてください", errors[EventField.DOORS_OPEN])
        assertEquals("開始日時より前にしてください", errors[EventField.DEADLINE])
        assertEquals("開催場所または URL を入力してください", errors[EventField.PLACE])
        assertNotNull(errors[EventField.VISIBILITY])
        assertNotNull(errors[EventField.CAPACITY])
        assertNull(api.createRequest)

        // 入力し直した欄の理由は消える
        p.updateTitle("新歓")
        assertNull(p.state.value.fieldErrors[EventField.TITLE])
    }

    @Test
    fun sd09_新規投稿はカバー画像を送ってから日本時間をUTCにして登録する() = runTest {
        val api = FakeEventApi()
        val cover = PickedMedia(byteArrayOf(1, 2, 3), "image/png", "cover.png", isVideo = false)
        val p = editor(api, picker = FakeCoverPicker(MediaPickResult.Success(listOf(cover))))
        p.loadInitial()
        p.pickCover()
        assertTrue(p.state.value.showsCover)
        p.updateTitle(" 新歓交流会 ")
        p.updateStartTime("17:00")
        p.updateEndTime("19:00")
        p.updateDoorsOpen("16:30")
        p.updateDeadline("2026-12-23 23:59")
        p.selectFacility(12)
        p.setHasCapacity(true)
        p.updateCapacity("60")
        p.toggleDepartment(2)

        assertTrue(p.submit())
        assertEquals(listOf("issue:image/png:3"), api.calls.filter { it.startsWith("issue") })
        assertEquals(listOf("/dev/media/upload/x"), api.uploaded)
        val req = assertNotNull(api.createRequest)
        assertEquals("新歓交流会", req.title)
        assertEquals("events/7/abc.png", req.coverImagePath)
        assertEquals("2026-12-24T08:00:00Z", req.startsAt)
        assertEquals("2026-12-24T10:00:00Z", req.endsAt)
        assertEquals("2026-12-24T07:30:00Z", req.doorsOpenAt)
        assertEquals("2026-12-23T14:59:00Z", req.entryDeadline)
        assertEquals(12L, req.facilityId)
        assertNull(req.place)
        assertEquals("selected_departments", req.visibility)
        assertEquals(listOf(2L), req.departmentIds)
        assertEquals(60, req.capacity)
        assertNull(req.organizerDisplayName)
    }

    @Test
    fun sd09_編集は登録済みの内容を出し人数制限は変えられず定員は参加人数を下回れない() = runTest {
        val api = FakeEventApi()
        api.detail = detail(isOrganizer = true)
        val p = editor(api, id = 5)
        p.loadInitial()
        val s = p.state.value
        assertEquals("イベント編集", s.heading)
        assertEquals("更新する", s.submitLabel)
        assertEquals("新歓交流会", s.title)
        assertEquals("2026-12-24", s.dateText)
        assertEquals("17:00", s.startTimeText)
        assertEquals("19:00", s.endTimeText)
        assertEquals("16:30", s.doorsOpenText)
        assertEquals("2026-12-23 23:59", s.deadlineText)
        assertEquals(11L, s.selectedFacilityId)
        assertEquals(3, s.selectedFloor)
        assertEquals(setOf(2L), s.selectedDepartmentIds)
        assertEquals(4L, s.currentParticipantCount)

        p.setHasCapacity(false)
        assertTrue(p.state.value.hasCapacity)

        p.updateCapacity("3")
        assertFalse(p.submit())
        assertEquals("定員は現在の参加人数(4人)より少なくできません", p.state.value.fieldErrors[EventField.CAPACITY])

        // サーバーが定員で断った場合(同時に参加が増えたなど: sd09-66)
        p.updateCapacity("4")
        api.failWith = ApiException(409, "定員は現在の参加人数(5人)より少なくできません")
        assertFalse(p.submit())
        assertEquals("定員は現在の参加人数(5人)より少なくできません", p.state.value.fieldErrors[EventField.CAPACITY])

        api.failWith = null
        p.removeCover()
        assertTrue(p.submit())
        val req = assertNotNull(api.updateRequest)
        assertTrue(req.clearCoverImage)
        assertNull(req.coverImagePath)
        assertEquals(4, req.capacity)
    }

    @Test
    fun sd09_主催者でないか中止したイベントは編集できない() = runTest {
        val api = FakeEventApi()
        api.detail = detail(isOrganizer = false)
        val p = editor(api, id = 5)
        p.loadInitial()
        assertEquals("主催者だけが編集できます", p.state.value.cannotEditMessage)

        api.detail = detail(isOrganizer = true, status = "canceled")
        val p2 = editor(api, id = 5)
        p2.loadInitial()
        assertEquals("中止したイベントは編集できません", p2.state.value.cannotEditMessage)
    }

    // ---- sd10 絞り込み(イベント一覧から) ----

    @Test
    fun sd10_イベント一覧から開いた絞り込みは投稿の件数を数えない() = runTest {
        val postApi = FakeEventPostApi()
        val p = FilterPresenter(postApi, FakeEventTokenStorage(), null, PostFilter())
        p.load()
        p.selectCollege("ITカレッジ")
        assertEquals(0, postApi.countCalls)
        assertNull(p.state.value.matchingCount)
        assertEquals("ITカレッジ", p.state.value.toPostFilter().college)
    }

    @Test
    fun sd10_イベント一覧から開いた絞り込みはイベント件数を数えて条件変更とリセットで更新する() = runTest {
        val postApi = FakeEventPostApi()
        val eventApi = FakeEventApi()
        val p = FilterPresenter(
            api = postApi,
            tokenStorage = FakeEventTokenStorage(),
            tab = null,
            initialFilter = PostFilter(),
            eventApi = eventApi,
            participatingOnly = false,
        )
        p.load()
        assertEquals(0, postApi.countCalls)
        assertEquals(1, eventApi.countCalls)
        assertEquals("イベント", p.state.value.itemLabel)
        assertEquals(5L, p.state.value.matchingCount)
        assertEquals(false to PostFilter(), eventApi.lastCountArgs)

        p.selectCollege("ITカレッジ")
        assertEquals(4L, p.state.value.matchingCount)
        assertEquals("ITカレッジ", eventApi.lastCountArgs?.second?.college)

        p.selectDepartment(1L)
        assertEquals(3L, p.state.value.matchingCount)
        assertEquals(1L, eventApi.lastCountArgs?.second?.departmentId)

        p.selectGrade(2)
        assertEquals(2L, p.state.value.matchingCount)
        assertEquals(2, eventApi.lastCountArgs?.second?.grade)

        p.reset()
        assertEquals(5L, p.state.value.matchingCount)
        assertEquals(PostFilter(), eventApi.lastCountArgs?.second)
        assertEquals(0, postApi.countCalls)

        // 参加中オンのときは participatingOnly=true を件数 API に渡す
        val pPart = FilterPresenter(
            api = postApi,
            tokenStorage = FakeEventTokenStorage(),
            tab = null,
            initialFilter = PostFilter(),
            eventApi = eventApi,
            participatingOnly = true,
        )
        pPart.load()
        assertEquals(1L, pPart.state.value.matchingCount)
        assertEquals(true, eventApi.lastCountArgs?.first)
    }

    @Test
    fun sd08_通報コールバックは主催者以外のイベントと自分以外の質問や回答のIDだけを渡す() = runTest {
        val api = FakeEventApi()
        val otherQuestion = EventQuestionDto(
            questionId = 88L,
            eventId = 55L,
            authorId = 9L,
            authorDisplayName = "鈴木",
            isMine = false,
            body = "他人の質問",
            postedAt = "2026-12-17T03:00:00Z",
            replies = listOf(
                EventQuestionReplyDto(
                    questionId = 89L,
                    eventId = 55L,
                    replyToId = 88L,
                    authorId = 7L,
                    authorDisplayName = "学生会",
                    isOrganizer = true,
                    isMine = false,
                    body = "主催者の回答",
                    postedAt = "2026-12-17T04:00:00Z",
                ),
            ),
        )
        val myQuestion = EventQuestionDto(
            questionId = 90L,
            eventId = 55L,
            authorId = 1L,
            authorDisplayName = "自分",
            isMine = true,
            body = "自分の質問",
            postedAt = "2026-12-17T03:30:00Z",
            canDelete = true,
            replies = listOf(
                EventQuestionReplyDto(
                    questionId = 91L,
                    eventId = 55L,
                    replyToId = 90L,
                    authorId = 1L,
                    authorDisplayName = "自分",
                    isOrganizer = false,
                    isMine = true,
                    body = "自分の返信",
                    postedAt = "2026-12-17T04:30:00Z",
                    canDelete = true,
                ),
            ),
        )
        api.detail = detail(id = 55, isOrganizer = false, questions = listOf(otherQuestion, myQuestion))
        val p = EventDetailPresenter(55, api, FakeEventTokenStorage())
        p.load()

        var reportedEventId: Long? = null
        p.reportEvent { reportedEventId = it }
        assertEquals(55L, reportedEventId)

        // 他人の質問・回答は通報コールバックが呼ばれる
        var reportedQuestionId: Long? = null
        p.reportQuestion(88L) { reportedQuestionId = it }
        assertEquals(88L, reportedQuestionId)

        reportedQuestionId = null
        p.reportQuestion(89L) { reportedQuestionId = it }
        assertEquals(89L, reportedQuestionId)

        // 自分の質問・回答は通報コールバックを呼ばない
        reportedQuestionId = null
        p.reportQuestion(90L) { reportedQuestionId = it }
        assertNull(reportedQuestionId)

        p.reportQuestion(91L) { reportedQuestionId = it }
        assertNull(reportedQuestionId)

        // 主催者自身はイベント通報コールバックを呼ばない
        api.detail = detail(id = 55, isOrganizer = true)
        val host = EventDetailPresenter(55, api, FakeEventTokenStorage())
        host.load()
        var hostReported: Long? = null
        host.reportEvent { hostReported = it }
        assertNull(hostReported)
    }

    @Test
    fun sd09_日時ピッカーで選んだ日付と時刻がJSTとして反映され既存検証とUTC送信が動く() = runTest {
        val api = FakeEventApi()
        val p = editor(api)
        p.loadInitial()
        p.updateTitle("クリスマスLT会")
        p.selectFacility(12)

        // ピッカー経由で 2026-12-25 09:05〜11:30、開場 08:45、申込締切 2026-12-24 18:00 を選ぶ
        p.selectDateMillis(JstDate(2026, 12, 25).toUtcMidnightMillis())
        p.selectStartTime(9, 5)
        p.selectEndTime(8, 30) // 開始より前 → 検証エラーになる
        p.selectDoorsOpenTime(9, 30) // 開始より後 → 検証エラーになる
        p.selectDeadlineDateMillis(JstDate(2026, 12, 25).toUtcMidnightMillis())
        assertEquals("2026-12-25 23:59", p.state.value.deadlineText)
        assertFalse(p.submit())
        assertEquals("終了は開始より後にしてください", p.state.value.fieldErrors[EventField.END])
        assertEquals("開始時刻より前の時刻を入れてください", p.state.value.fieldErrors[EventField.DOORS_OPEN])
        assertEquals("開始日時より前にしてください", p.state.value.fieldErrors[EventField.DEADLINE])

        // ピッカーで正しい値へ直し、クリアも確認する
        p.selectEndTime(11, 30)
        assertNull(p.state.value.fieldErrors[EventField.END])
        p.selectDoorsOpenTime(8, 45)
        assertNull(p.state.value.fieldErrors[EventField.DOORS_OPEN])
        p.selectDeadlineDateMillis(JstDate(2026, 12, 24).toUtcMidnightMillis())
        p.selectDeadlineTime(18, 0)
        assertEquals("2026-12-24 18:00", p.state.value.deadlineText)
        assertEquals("2026-12-24", p.state.value.deadlineDateText)
        assertEquals("18:00", p.state.value.deadlineTimeText)

        assertTrue(p.submit())
        val req = assertNotNull(api.createRequest)
        assertEquals("2026-12-25T00:05:00Z", req.startsAt)
        assertEquals("2026-12-25T02:30:00Z", req.endsAt)
        assertEquals("2026-12-24T23:45:00Z", req.doorsOpenAt)
        assertEquals("2026-12-24T09:00:00Z", req.entryDeadline)

        // クリアで開場時刻・申込締切を未設定に戻せる
        p.clearDoorsOpen()
        p.clearDeadline()
        assertEquals("", p.state.value.doorsOpenText)
        assertEquals("", p.state.value.deadlineText)
        assertEquals("", p.state.value.deadlineDateText)
        assertEquals("", p.state.value.deadlineTimeText)

        // 申込締切の時刻だけ先に選んだ場合は開催日を補って組み立てる
        p.selectDeadlineTime(7, 30)
        assertEquals("2026-12-25 07:30", p.state.value.deadlineText)
    }

    @Test
    fun sd08_sd09_イベントの説明と質問の上限は絵文字をコードポイント単位で数える() = runTest {
        val emoji = "\uD83D\uDE00"
        val api = FakeEventApi()
        val detailPresenter = EventDetailPresenter(5, api, FakeEventTokenStorage())
        detailPresenter.load()

        detailPresenter.updateQuestionInput(emoji.repeat(EVENT_TEXT_MAX_LENGTH + 1))
        assertFalse(detailPresenter.postQuestion())
        detailPresenter.updateQuestionInput(emoji.repeat(EVENT_TEXT_MAX_LENGTH))
        assertTrue(detailPresenter.postQuestion())

        val editorPresenter = editor(api)
        editorPresenter.loadInitial()
        editorPresenter.updateTitle("絵文字テスト")
        editorPresenter.selectStartTime(17, 0)
        editorPresenter.selectEndTime(19, 0)
        editorPresenter.selectFacility(12)
        editorPresenter.updateDescription(emoji.repeat(801))
        assertFalse(editorPresenter.submit())
        assertEquals("説明は 800 文字以内で入力してください", editorPresenter.state.value.fieldErrors[EventField.DESCRIPTION])

        editorPresenter.updateDescription(emoji.repeat(800))
        assertTrue(editorPresenter.submit())
        assertEquals(emoji.repeat(800), api.createRequest?.description)
    }
}
