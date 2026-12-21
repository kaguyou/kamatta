package jp.kamatta.app.ui

// sd13 学内マップ画面
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.BuildingDto
import jp.kamatta.app.data.CongestionLevelOption
import jp.kamatta.app.data.FacilityUsePlanItemDto
import jp.kamatta.app.data.FloorEventItemDto
import jp.kamatta.app.data.SharedFacilityWithCongestionDto
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_close_22
import jp.kamatta.app.generated.resources.ic_delete_20
import jp.kamatta.app.generated.resources.ic_edit_20
import jp.kamatta.app.util.formatJstMonthDayTime
import kotlinx.coroutines.launch

/**
 * sd13 学内マップ画面。
 * マップ画像素材は未配置のため、建物・階・施設のリスト構造として表示する。
 */
@Composable
fun CampusMapScreen(
    presenter: CampusMapPresenter,
    onOpenPostScreen: (outdoor: Boolean, buildingId: Long?, floorNumber: Int?) -> Unit,
    onSessionExpired: () -> Unit,
    onOpenEventDetail: (Long) -> Unit = {},
    onEditEvent: (Long) -> Unit = {},
    onDeleteEvent: (Long) -> Unit = {},
) {
    val state by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()
    // sd13-40〜41: 長押しした自分のイベント(編集・削除のメニューを出す)
    var menuEvent by remember { mutableStateOf<FloorEventItemDto?>(null) }
    var confirmDeleteEvent by remember { mutableStateOf<FloorEventItemDto?>(null) }

    menuEvent?.let { ev ->
        // fragment_map_event_delete.xml: 白・角丸 14 のメニューにアイコン付きの 2 行
        KamattaBottomSheet(onDismiss = { menuEvent = null }) {
            Text(
                text = ev.eventTitle,
                fontSize = KamattaTextSize.T16,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
                modifier = Modifier.padding(top = 8.dp, bottom = 8.dp),
            )
            // sd13-42〜43: このイベントを編集を押す
            KamattaMenuItem(
                label = "このイベントを編集",
                icon = Res.drawable.ic_edit_20,
                onClick = {
                    menuEvent = null
                    onEditEvent(ev.eventId)
                },
            )
            // sd13 ref イベントの削除(sd40)
            KamattaMenuItem(
                label = "このイベントを削除",
                icon = Res.drawable.ic_delete_20,
                danger = true,
                onClick = {
                    menuEvent = null
                    confirmDeleteEvent = ev
                },
            )
        }
    }
    confirmDeleteEvent?.let { ev ->
        EventDeleteConfirmDialog(
            title = ev.eventTitle,
            onConfirm = {
                confirmDeleteEvent = null
                onDeleteEvent(ev.eventId)
            },
            onDismiss = { confirmDeleteEvent = null },
        )
    }

    LaunchedEffect(presenter) {
        if (state.buildings.isEmpty()) {
            presenter.loadBuildings()
        }
    }

    LaunchedEffect(state.sessionExpired) {
        if (state.sessionExpired) {
            onSessionExpired()
        }
    }

    Box(modifier = Modifier.fillMaxSize().background(KamattaColors.Background)) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(start = 16.dp, top = 16.dp, end = 16.dp, bottom = FabBottomPadding),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // sd13-6: 主要施設のボタン一覧(横スクロール) + 屋外ボタン(product-specs/施設.md)
            if (state.isLoadingBuildings) {
                LoadingBox(modifier = Modifier.height(72.dp))
            } else {
                BuildingChipBar(
                    buildings = state.buildings,
                    selection = state.selection,
                    onSelectBuilding = { id -> scope.launch { presenter.selectBuilding(id) } },
                    onSelectOutdoor = { scope.launch { presenter.selectOutdoor() } },
                )
            }

            state.errorMessage?.let { msg -> ErrorBanner(msg) }

            state.infoMessage?.let { msg -> InfoBanner(msg) }

            when (val sel = state.selection) {
                MapSelection.None -> {
                    DefaultCampusOverviewCard(
                        buildings = state.buildings,
                        onSelectBuilding = { id -> scope.launch { presenter.selectBuilding(id) } },
                        onSelectOutdoor = { scope.launch { presenter.selectOutdoor() } },
                    )
                }
                is MapSelection.Building -> {
                    BuildingDetailSheetCard(
                        state = state,
                        buildingId = sel.buildingId,
                        onClose = { presenter.closeSheet() },
                        onSelectTab = { tab -> scope.launch { presenter.selectTab(tab) } },
                        onSelectCongestion = { fid, level ->
                            scope.launch { presenter.selectCongestion(fid, level) }
                        },
                        onSelectFloor = { floor ->
                            scope.launch { presenter.selectFloor(sel.buildingId, floor) }
                        },
                        // sd13-38〜39: イベントを押す
                        onEventTap = { ev -> onOpenEventDetail(ev.eventId) },
                        onEventLongPress = { ev -> menuEvent = ev },
                        onPostFloorClick = { floor ->
                            onOpenPostScreen(false, sel.buildingId, floor)
                        },
                    )
                }
                MapSelection.Outdoor -> {
                    OutdoorSheetCard(
                        state = state,
                        onClose = { presenter.closeSheet() },
                        onEventTap = { ev -> onOpenEventDetail(ev.eventId) },
                        onEventLongPress = { ev -> menuEvent = ev },
                        onPostOutdoorClick = { onOpenPostScreen(true, null, null) },
                    )
                }
            }
        }
        // sd13-44, 46: 建物選択前の「投稿する」ボタン(fragment_map_default.xml btn10: 右下の丸い投稿ボタン)
        if (state.selection == MapSelection.None) {
            KamattaExtendedFab(
                text = "投稿する",
                onClick = { onOpenPostScreen(false, null, null) },
                modifier = Modifier.align(Alignment.BottomEnd),
            )
        }
    }
}

@Composable
private fun BuildingChipBar(
    buildings: List<BuildingDto>,
    selection: MapSelection,
    onSelectBuilding: (Long) -> Unit,
    onSelectOutdoor: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        buildings.forEach { b ->
            val selected = (selection as? MapSelection.Building)?.buildingId == b.buildingId
            PlaceChipButton(
                label = b.buildingName,
                selected = selected,
                onClick = { onSelectBuilding(b.buildingId) },
            )
        }
        PlaceChipButton(
            label = "屋外",
            selected = selection == MapSelection.Outdoor,
            onClick = onSelectOutdoor,
        )
    }
}

/** 建物のチップ(fragment_map.xml btn3〜: 高さ 32・角丸 16・13sp 太字・影 2。選択中は primary、他は白地に border の線)。 */
@Composable
private fun PlaceChipButton(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(16.dp)
    Box(
        modifier = Modifier
            .padding(vertical = 2.dp)
            .heightIn(min = 32.dp)
            .shadow(2.dp, shape)
            .clip(shape)
            .background(if (selected) KamattaColors.Primary else KamattaColors.White)
            .then(if (selected) Modifier else Modifier.border(1.dp, KamattaColors.Border, shape))
            .clickable(onClick = onClick)
            .padding(horizontal = 15.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            fontSize = KamattaTextSize.T13,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
        )
    }
}

@Composable
private fun DefaultCampusOverviewCard(
    buildings: List<BuildingDto>,
    onSelectBuilding: (Long) -> Unit,
    onSelectOutdoor: () -> Unit,
) {
    // マップの地(bg_r16_c_fff0bf_line_avatar)
    KamattaCard(background = KamattaColors.CFFF0BF, borderColor = KamattaColors.Avatar) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = "学内マップ（建物一覧）",
                fontSize = KamattaTextSize.T15,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
            )
            Text(
                text = "建物を選ぶと、共有施設の混雑状況や階ごとの利用予定が表示されます。",
                fontSize = KamattaTextSize.T13,
                color = KamattaColors.TextSecondary,
            )
            if (buildings.isEmpty()) {
                EmptyStateBox("登録されている建物がありません。")
            } else {
                buildings.forEach { b ->
                    KamattaCard(cornerRadius = 12.dp, onClick = { onSelectBuilding(b.buildingId) }) {
                        Row(
                            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = 15.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                b.buildingName,
                                fontSize = KamattaTextSize.T14,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.TextPrimary,
                            )
                            Text(b.mapPosition, fontSize = KamattaTextSize.T12, color = KamattaColors.TextSecondary)
                        }
                    }
                }
            }
            KamattaButton(
                text = "屋外のイベント・利用予定を見る",
                onClick = onSelectOutdoor,
                style = KamattaButtonStyle.Outlined,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun BuildingDetailSheetCard(
    state: CampusMapUiState,
    buildingId: Long,
    onClose: () -> Unit,
    onSelectTab: (BuildingSheetTab) -> Unit,
    onSelectCongestion: (Long, CongestionLevelOption) -> Unit,
    onSelectFloor: (Int) -> Unit,
    onEventTap: (FloorEventItemDto) -> Unit,
    onEventLongPress: (FloorEventItemDto) -> Unit,
    onPostFloorClick: (Int) -> Unit,
) {
    KamattaCard(cornerRadius = 20.dp) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = state.buildingInfo?.building?.buildingName ?: "建物 #$buildingId",
                    fontSize = KamattaTextSize.T16,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                )
                TopBarIconButton(Res.drawable.ic_close_22, "閉じる", onClose)
            }

            // タブ: 共有施設 / 階を選ぶ(fragment_map_shared.xml btn11・btn12)
            UnderlineTabs(
                labels = listOf("共有施設", "階を選ぶ"),
                selectedIndex = if (state.activeTab == BuildingSheetTab.SHARED) 0 else 1,
                onSelect = { index -> onSelectTab(if (index == 0) BuildingSheetTab.SHARED else BuildingSheetTab.FLOORS) },
            )

            if (state.isLoadingDetail) {
                LoadingBox(modifier = Modifier.height(72.dp))
            } else {
                val info = state.buildingInfo
                if (info == null) {
                    EmptyStateBox("建物の情報を取得できませんでした。")
                } else if (state.activeTab == BuildingSheetTab.SHARED) {
                    Text(
                        text = "${info.building.buildingName}の共有施設（タップで今の混雑を投稿）",
                        fontSize = KamattaTextSize.T13,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    if (info.sharedFacilities.isEmpty()) {
                        EmptyStateBox("この建物には共有施設が登録されていません。")
                    } else {
                        info.sharedFacilities.forEach { sf ->
                            SharedFacilityCongestionCard(
                                facility = sf,
                                isSubmitting = state.submittingFacilityId == sf.facilityId,
                                onSelectLevel = { level -> onSelectCongestion(sf.facilityId, level) },
                            )
                        }
                    }
                } else {
                    // 階を選ぶタブ(sd13-28〜37)
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        info.floors.forEach { floor ->
                            val selected = state.selectedFloor == floor
                            // fragment_map_event_delete.xml btn14〜17: 高さ 48・角丸 12・15sp 太字
                            Box(
                                modifier = Modifier
                                    .heightIn(min = 48.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(if (selected) KamattaColors.Primary else KamattaColors.PrimaryContainer)
                                    .clickable { onSelectFloor(floor) }
                                    .padding(horizontal = 18.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = "${floor}F",
                                    fontSize = KamattaTextSize.T15,
                                    fontWeight = FontWeight.Bold,
                                    color = if (selected) KamattaColors.TextPrimary else KamattaColors.OnPrimaryContainer,
                                )
                            }
                        }
                    }

                    val floor = state.selectedFloor
                    if (floor != null) {
                        Text(
                            text = "${floor}Fの利用予定・イベント",
                            fontSize = KamattaTextSize.T13,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                        )
                        ScheduleListSection(
                            isLoading = state.isLoadingSchedules,
                            events = state.schedules?.events.orEmpty(),
                            usePlans = state.schedules?.usePlans.orEmpty(),
                            onEventTap = onEventTap,
                            onEventLongPress = onEventLongPress,
                        )
                        KamattaButton(
                            text = "${floor}Fの利用を投稿",
                            onClick = { onPostFloorClick(floor) },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun OutdoorSheetCard(
    state: CampusMapUiState,
    onClose: () -> Unit,
    onEventTap: (FloorEventItemDto) -> Unit,
    onEventLongPress: (FloorEventItemDto) -> Unit,
    onPostOutdoorClick: () -> Unit,
) {
    KamattaCard(cornerRadius = 20.dp) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "屋外のイベント・利用予定",
                    fontSize = KamattaTextSize.T16,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                )
                TopBarIconButton(Res.drawable.ic_close_22, "閉じる", onClose)
            }
            ScheduleListSection(
                isLoading = state.isLoadingSchedules,
                events = state.schedules?.events.orEmpty(),
                usePlans = state.schedules?.usePlans.orEmpty(),
                onEventTap = onEventTap,
                onEventLongPress = onEventLongPress,
            )
            KamattaButton(
                text = "屋外の利用を投稿",
                onClick = onPostOutdoorClick,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun SharedFacilityCongestionCard(
    facility: SharedFacilityWithCongestionDto,
    isSubmitting: Boolean,
    onSelectLevel: (CongestionLevelOption) -> Unit,
) {
    val bgColor = when (facility.congestion.currentLevel) {
        1 -> KamattaColors.CBFE6CD
        2 -> KamattaColors.CFFE98A
        3 -> KamattaColors.CFBBDB5
        else -> KamattaColors.SurfaceVariant
    }
    Surface(
        color = bgColor,
        shape = RoundedCornerShape(14.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = facility.facilityName,
                        fontSize = KamattaTextSize.T14,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    facility.floorNumber?.let { fl ->
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = "${fl}F",
                            fontSize = KamattaTextSize.T12,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
                // 今の混雑(bg_r10_white_2: 空いている=success・やや混雑=c_7a5200・混雑=error_dark)
                val badge = facility.congestion.currentLevelLabel?.let {
                    "$it (${facility.congestion.totalVotes}件)"
                } ?: "未集計"
                val badgeColor = when (facility.congestion.currentLevel) {
                    1 -> KamattaColors.Success
                    2 -> KamattaColors.C7A5200
                    3 -> KamattaColors.ErrorDark
                    else -> KamattaColors.TextPrimary
                }
                Text(
                    text = badge,
                    fontSize = KamattaTextSize.T12,
                    fontWeight = FontWeight.Bold,
                    color = badgeColor,
                    modifier = Modifier
                        .clip(RoundedCornerShape(10.dp))
                        .background(KamattaColors.White)
                        .padding(horizontal = 10.dp, vertical = 2.dp),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                CongestionLevelOption.entries.forEach { opt ->
                    val isMine = facility.congestion.myLevel == opt.code
                    // fragment_map_shared.xml btn13〜15: 白地・角丸 12・高さ 48・14sp 太字(自分の投票は primary)
                    val shape = RoundedCornerShape(12.dp)
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .heightIn(min = 48.dp)
                            .clip(shape)
                            .background(if (isMine) KamattaColors.Primary else KamattaColors.White)
                            .then(if (isMine) Modifier.border(1.5.dp, KamattaColors.OnPrimaryContainer, shape) else Modifier)
                            .clickable { if (!isSubmitting) onSelectLevel(opt) },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = opt.label,
                            fontSize = KamattaTextSize.T14,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.TextPrimary,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ScheduleListSection(
    isLoading: Boolean,
    events: List<FloorEventItemDto>,
    usePlans: List<FacilityUsePlanItemDto>,
    onEventTap: (FloorEventItemDto) -> Unit,
    onEventLongPress: (FloorEventItemDto) -> Unit,
) {
    if (isLoading) {
        LoadingBox(modifier = Modifier.height(64.dp))
        return
    }
    if (events.isEmpty() && usePlans.isEmpty()) {
        EmptyStateBox("イベント・利用予定はまだありません。")
        return
    }

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        events.forEach { ev ->
            Surface(
                color = KamattaColors.Background,
                shape = RoundedCornerShape(10.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .combinedClickable(
                        onClick = { onEventTap(ev) },
                        // sd13-40: 自分のイベントを長押しする
                        onLongClick = if (ev.isMine) ({ onEventLongPress(ev) }) else null,
                    ),
            ) {
                Row(
                    modifier = Modifier.padding(10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = ev.facilityName,
                        fontSize = KamattaTextSize.T13,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.OnPrimaryContainer,
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(
                                text = ev.eventTitle,
                                fontSize = KamattaTextSize.T14,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.TextPrimary,
                            )
                            if (ev.isMine) {
                                StatusBadge("自分", KamattaColors.PrimaryContainer, KamattaColors.OnPrimaryContainer)
                            }
                            if (ev.eventStatus == 2) {
                                StatusBadge("中止", KamattaColors.ErrorContainer, KamattaColors.ErrorDark)
                            }
                        }
                        Text(
                            text = "${formatJstMonthDayTime(ev.startsAt)}〜${formatJstMonthDayTime(ev.endsAt)} / イベント",
                            fontSize = KamattaTextSize.T12,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
            }
        }

        usePlans.forEach { plan ->
            Surface(
                color = KamattaColors.Background,
                shape = RoundedCornerShape(10.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    modifier = Modifier.padding(10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = plan.facilityName,
                        fontSize = KamattaTextSize.T13,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.OnPrimaryContainer,
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(
                                text = plan.comment,
                                fontSize = KamattaTextSize.T14,
                                color = KamattaColors.TextPrimary,
                            )
                            if (plan.isMine) {
                                StatusBadge("自分", KamattaColors.PrimaryContainer, KamattaColors.OnPrimaryContainer)
                            }
                        }
                        Text(
                            text = "${formatJstMonthDayTime(plan.startsAt)}〜${formatJstMonthDayTime(plan.endsAt)} / ${plan.authorDisplayName ?: "学生"}",
                            fontSize = KamattaTextSize.T12,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
            }
        }
    }
}
