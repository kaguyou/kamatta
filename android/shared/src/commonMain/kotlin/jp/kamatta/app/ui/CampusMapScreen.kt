package jp.kamatta.app.ui

// sd13 学内マップ画面
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.BuildingDto
import jp.kamatta.app.data.CongestionLevelOption
import jp.kamatta.app.data.FacilityUsePlanItemDto
import jp.kamatta.app.data.FloorEventItemDto
import jp.kamatta.app.data.SharedFacilityWithCongestionDto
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
        AlertDialog(
            onDismissRequest = { menuEvent = null },
            title = { Text(ev.eventTitle) },
            confirmButton = {
                // sd13-42〜43: このイベントを編集を押す
                TextButton(onClick = {
                    menuEvent = null
                    onEditEvent(ev.eventId)
                }) { Text("このイベントを編集") }
            },
            dismissButton = {
                // sd13 ref イベントの削除(sd40)
                TextButton(onClick = {
                    menuEvent = null
                    confirmDeleteEvent = ev
                }) { Text("このイベントを削除", color = KamattaColors.Error) }
            },
        )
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

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(KamattaColors.Background)
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // sd13-6: 主要施設のボタン一覧(横スクロール) + 屋外ボタン(product-specs/施設.md)
        if (state.isLoadingBuildings) {
            Box(modifier = Modifier.fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
        } else {
            BuildingChipBar(
                buildings = state.buildings,
                selection = state.selection,
                onSelectBuilding = { id -> scope.launch { presenter.selectBuilding(id) } },
                onSelectOutdoor = { scope.launch { presenter.selectOutdoor() } },
            )
        }

        state.errorMessage?.let { msg ->
            Surface(
                color = KamattaColors.ErrorContainer,
                shape = RoundedCornerShape(12.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = msg,
                    color = KamattaColors.ErrorDark,
                    fontSize = 13.sp,
                    modifier = Modifier.padding(12.dp),
                )
            }
        }

        state.infoMessage?.let { msg ->
            Surface(
                color = KamattaColors.PrimaryContainer,
                shape = RoundedCornerShape(12.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = msg,
                    color = KamattaColors.OnPrimaryContainer,
                    fontSize = 13.sp,
                    modifier = Modifier.padding(12.dp),
                )
            }
        }

        when (val sel = state.selection) {
            MapSelection.None -> {
                DefaultCampusOverviewCard(
                    buildings = state.buildings,
                    onSelectBuilding = { id -> scope.launch { presenter.selectBuilding(id) } },
                    onSelectOutdoor = { scope.launch { presenter.selectOutdoor() } },
                    onPostClick = { onOpenPostScreen(false, null, null) },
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

@Composable
private fun PlaceChipButton(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(16.dp),
        color = if (selected) KamattaColors.Primary else KamattaColors.Surface,
        border = if (selected) null else BorderStroke(1.dp, KamattaColors.Border),
    ) {
        Text(
            text = label,
            fontSize = 13.sp,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
        )
    }
}

@Composable
private fun DefaultCampusOverviewCard(
    buildings: List<BuildingDto>,
    onSelectBuilding: (Long) -> Unit,
    onSelectOutdoor: () -> Unit,
    onPostClick: () -> Unit,
) {
    Surface(
        color = KamattaColors.PrimaryContainer,
        shape = RoundedCornerShape(16.dp),
        border = BorderStroke(1.dp, KamattaColors.Avatar),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = "学内マップ（建物一覧）",
                fontSize = 15.sp,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
            )
            Text(
                text = "建物を選ぶと、共有施設の混雑状況や階ごとの利用予定が表示されます。",
                fontSize = 13.sp,
                color = KamattaColors.TextSecondary,
            )
            if (buildings.isEmpty()) {
                Text(
                    text = "登録されている建物がありません。",
                    fontSize = 13.sp,
                    color = KamattaColors.TextSecondary,
                )
            } else {
                buildings.forEach { b ->
                    OutlinedButton(
                        onClick = { onSelectBuilding(b.buildingId) },
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(12.dp),
                        colors = ButtonDefaults.outlinedButtonColors(
                            containerColor = KamattaColors.Surface,
                            contentColor = KamattaColors.TextPrimary,
                        ),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(b.buildingName, fontWeight = FontWeight.Bold)
                            Text(b.mapPosition, fontSize = 12.sp, color = KamattaColors.TextSecondary)
                        }
                    }
                }
            }
            OutlinedButton(
                onClick = onSelectOutdoor,
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(12.dp),
                colors = ButtonDefaults.outlinedButtonColors(
                    containerColor = KamattaColors.Surface,
                    contentColor = KamattaColors.TextPrimary,
                ),
            ) {
                Text("屋外のイベント・利用予定を見る", fontWeight = FontWeight.Bold)
            }
        }
    }

    // sd13-44, 46: 建物選択前の「投稿する」ボタン
    Button(
        onClick = onPostClick,
        modifier = Modifier.fillMaxWidth().height(48.dp),
        shape = RoundedCornerShape(12.dp),
        colors = ButtonDefaults.buttonColors(
            containerColor = KamattaColors.Primary,
            contentColor = KamattaColors.TextPrimary,
        ),
    ) {
        Text("利用予定を投稿する", fontWeight = FontWeight.Bold, fontSize = 15.sp)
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
    Surface(
        color = KamattaColors.Surface,
        shape = RoundedCornerShape(20.dp),
        border = BorderStroke(1.dp, KamattaColors.Border),
        modifier = Modifier.fillMaxWidth(),
    ) {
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
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                )
                TextButton(onClick = onClose) {
                    Text("閉じる", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                }
            }

            // タブ: 共有施設 / 階を選ぶ
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SheetTabButton(
                    label = "共有施設",
                    selected = state.activeTab == BuildingSheetTab.SHARED,
                    onClick = { onSelectTab(BuildingSheetTab.SHARED) },
                    modifier = Modifier.weight(1f),
                )
                SheetTabButton(
                    label = "階を選ぶ",
                    selected = state.activeTab == BuildingSheetTab.FLOORS,
                    onClick = { onSelectTab(BuildingSheetTab.FLOORS) },
                    modifier = Modifier.weight(1f),
                )
            }
            HorizontalDivider(color = KamattaColors.Divider)

            if (state.isLoadingDetail) {
                Box(modifier = Modifier.fillMaxWidth().padding(20.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator()
                }
            } else {
                val info = state.buildingInfo
                if (info == null) {
                    Text("建物の情報を取得できませんでした。", color = KamattaColors.TextSecondary, fontSize = 13.sp)
                } else if (state.activeTab == BuildingSheetTab.SHARED) {
                    Text(
                        text = "${info.building.buildingName}の共有施設（タップで今の混雑を投稿）",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    if (info.sharedFacilities.isEmpty()) {
                        Text(
                            text = "この建物には共有施設が登録されていません。",
                            fontSize = 13.sp,
                            color = KamattaColors.TextSecondary,
                        )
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
                            Surface(
                                onClick = { onSelectFloor(floor) },
                                shape = RoundedCornerShape(12.dp),
                                color = if (selected) KamattaColors.Primary else KamattaColors.PrimaryContainer,
                            ) {
                                Text(
                                    text = "${floor}F",
                                    fontSize = 14.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = if (selected) KamattaColors.TextPrimary else KamattaColors.OnPrimaryContainer,
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                                )
                            }
                        }
                    }

                    val floor = state.selectedFloor
                    if (floor != null) {
                        Text(
                            text = "${floor}Fの利用予定・イベント",
                            fontSize = 13.sp,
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
                        Button(
                            onClick = { onPostFloorClick(floor) },
                            modifier = Modifier.fillMaxWidth().height(48.dp),
                            shape = RoundedCornerShape(12.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = KamattaColors.Primary,
                                contentColor = KamattaColors.TextPrimary,
                            ),
                        ) {
                            Text("${floor}Fの利用を投稿", fontWeight = FontWeight.Bold, fontSize = 15.sp)
                        }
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
    Surface(
        color = KamattaColors.Surface,
        shape = RoundedCornerShape(20.dp),
        border = BorderStroke(1.dp, KamattaColors.Border),
        modifier = Modifier.fillMaxWidth(),
    ) {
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
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                )
                TextButton(onClick = onClose) {
                    Text("閉じる", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                }
            }
            HorizontalDivider(color = KamattaColors.Divider)
            ScheduleListSection(
                isLoading = state.isLoadingSchedules,
                events = state.schedules?.events.orEmpty(),
                usePlans = state.schedules?.usePlans.orEmpty(),
                onEventTap = onEventTap,
                onEventLongPress = onEventLongPress,
            )
            Button(
                onClick = onPostOutdoorClick,
                modifier = Modifier.fillMaxWidth().height(48.dp),
                shape = RoundedCornerShape(12.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = KamattaColors.Primary,
                    contentColor = KamattaColors.TextPrimary,
                ),
            ) {
                Text("屋外の利用を投稿", fontWeight = FontWeight.Bold, fontSize = 15.sp)
            }
        }
    }
}

@Composable
private fun SheetTabButton(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(
        onClick = onClick,
        modifier = modifier,
        shape = RoundedCornerShape(10.dp),
        color = if (selected) KamattaColors.PrimaryContainer else KamattaColors.SurfaceVariant,
    ) {
        Box(
            modifier = Modifier.padding(vertical = 10.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = label,
                fontSize = 14.sp,
                fontWeight = FontWeight.Bold,
                color = if (selected) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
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
        1 -> Color(0xFFBFE6CD)
        2 -> Color(0xFFFFE98A)
        3 -> Color(0xFFFBBDB5)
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
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    facility.floorNumber?.let { fl ->
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = "${fl}F",
                            fontSize = 12.sp,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
                Surface(
                    color = KamattaColors.Surface,
                    shape = RoundedCornerShape(10.dp),
                ) {
                    val badge = facility.congestion.currentLevelLabel?.let {
                        "$it (${facility.congestion.totalVotes}件)"
                    } ?: "未集計"
                    Text(
                        text = badge,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 2.dp),
                    )
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                CongestionLevelOption.entries.forEach { opt ->
                    val isMine = facility.congestion.myLevel == opt.code
                    Surface(
                        onClick = { if (!isSubmitting) onSelectLevel(opt) },
                        modifier = Modifier.weight(1f),
                        shape = RoundedCornerShape(12.dp),
                        color = if (isMine) KamattaColors.Primary else KamattaColors.Surface,
                        border = if (isMine) BorderStroke(1.5.dp, KamattaColors.OnPrimaryContainer) else null,
                    ) {
                        Box(
                            modifier = Modifier.padding(vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = opt.label,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.TextPrimary,
                            )
                        }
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
        Box(modifier = Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
            CircularProgressIndicator()
        }
        return
    }
    if (events.isEmpty() && usePlans.isEmpty()) {
        Text(
            text = "イベント・利用予定はまだありません。",
            fontSize = 13.sp,
            color = KamattaColors.TextSecondary,
        )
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
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.OnPrimaryContainer,
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(
                                text = ev.eventTitle,
                                fontSize = 14.sp,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.TextPrimary,
                            )
                            if (ev.isMine) {
                                SmallBadge("自分", KamattaColors.PrimaryContainer, KamattaColors.OnPrimaryContainer)
                            }
                            if (ev.eventStatus == 2) {
                                SmallBadge("中止", KamattaColors.ErrorContainer, KamattaColors.ErrorDark)
                            }
                        }
                        Text(
                            text = "${formatJstMonthDayTime(ev.startsAt)}〜${formatJstMonthDayTime(ev.endsAt)} / イベント",
                            fontSize = 12.sp,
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
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.OnPrimaryContainer,
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(
                                text = plan.comment,
                                fontSize = 14.sp,
                                color = KamattaColors.TextPrimary,
                            )
                            if (plan.isMine) {
                                SmallBadge("自分", KamattaColors.PrimaryContainer, KamattaColors.OnPrimaryContainer)
                            }
                        }
                        Text(
                            text = "${formatJstMonthDayTime(plan.startsAt)}〜${formatJstMonthDayTime(plan.endsAt)} / ${plan.authorDisplayName ?: "学生"}",
                            fontSize = 12.sp,
                            color = KamattaColors.TextSecondary,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun SmallBadge(text: String, background: Color, contentColor: Color) {
    Surface(color = background, shape = RoundedCornerShape(6.dp)) {
        Text(
            text = text,
            fontSize = 11.sp,
            fontWeight = FontWeight.Bold,
            color = contentColor,
            modifier = Modifier.padding(horizontal = 6.dp, vertical = 1.dp),
        )
    }
}

