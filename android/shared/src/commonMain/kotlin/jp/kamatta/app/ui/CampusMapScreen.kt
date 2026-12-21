package jp.kamatta.app.ui

// sd13 学内マップ画面
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.BuildingDto
import jp.kamatta.app.data.CongestionLevelOption
import jp.kamatta.app.data.FloorEventItemDto
import jp.kamatta.app.data.SharedFacilityWithCongestionDto
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_close_22
import jp.kamatta.app.generated.resources.ic_delete_20
import jp.kamatta.app.generated.resources.ic_edit_20
import jp.kamatta.app.platform.SystemBackHandler
import jp.kamatta.app.util.JstDate
import jp.kamatta.app.util.todayJstDate
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.DrawableResource

/** 建物のシートを開いたときの地図の高さ(fragment_map.xml: 上の 340dp からトップバー 74dp を引いた分。共有施設タブは 236dp から)。 */
private val MAP_HEIGHT_FLOORS = 266.dp
private val MAP_HEIGHT_SHARED = 162.dp

/** シートを地図に重ねる高さ(fragment_map.xml の marginTop=-20dp)。 */
private val SHEET_OVERLAP = 20.dp

/** 長押しで浮かせた行と、その下のメニューの高さの見込み(「長押しで選択中」25 + 行 52 + 間 10 + メニュー 105)。 */
private val FLOATING_MENU_HEIGHT = 192.dp

/**
 * sd13 学内マップ画面(fragment_map_default.xml・fragment_map.xml・fragment_map_shared.xml・fragment_map_event_delete.xml)。
 * 地図の画像と建物のピンの素材が無いので(#151・#152)、地図の地の上のチップで建物・屋外を選ぶ。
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
    val today = remember { todayJstDate() }
    // sd13-40〜41: 長押しした自分のイベントと、その行の上端(画面の中の位置。px)
    var menuEvent by remember { mutableStateOf<FloorEventItemDto?>(null) }
    var menuAnchorY by remember { mutableFloatStateOf(0f) }
    var rootY by remember { mutableFloatStateOf(0f) }
    var confirmDeleteEvent by remember { mutableStateOf<FloorEventItemDto?>(null) }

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

    // 端末の戻るで、長押しのメニュー → シートの順に閉じる(Activity を終わらせない)
    val backAction = mapBackAction(menuOpen = menuEvent != null, selection = state.selection)
    SystemBackHandler(enabled = backAction != MapBackAction.None) {
        when (backAction) {
            MapBackAction.CloseMenu -> menuEvent = null
            MapBackAction.CloseSheet -> presenter.closeSheet()
            MapBackAction.None -> Unit
        }
    }

    val onEventLongPress: (FloorEventItemDto, Float) -> Unit = { ev, rowTopInRoot ->
        menuAnchorY = rowTopInRoot - rootY
        menuEvent = ev
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(KamattaColors.Background)
            .onGloballyPositioned { rootY = it.positionInRoot().y },
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            val selection = state.selection
            val mapModifier = when {
                selection == MapSelection.None -> Modifier.weight(1f)
                selection is MapSelection.Building && state.activeTab == BuildingSheetTab.SHARED ->
                    Modifier.height(MAP_HEIGHT_SHARED)
                else -> Modifier.height(MAP_HEIGHT_FLOORS)
            }
            MapArea(
                state = state,
                onSelectBuilding = { id -> scope.launch { presenter.selectBuilding(id) } },
                onSelectOutdoor = { scope.launch { presenter.selectOutdoor() } },
                modifier = mapModifier.fillMaxWidth(),
            )

            if (selection != MapSelection.None) {
                MapSheet(
                    title = when (selection) {
                        is MapSelection.Building ->
                            state.buildingInfo?.building?.buildingName
                                ?: state.buildings.firstOrNull { it.buildingId == selection.buildingId }?.buildingName
                                ?: "建物 #${selection.buildingId}"
                        else -> "屋外"
                    },
                    // sd13-47〜48: 閉じるボタンを押す
                    onClose = { presenter.closeSheet() },
                    errorMessage = state.errorMessage,
                    infoMessage = state.infoMessage,
                    modifier = Modifier.weight(1f).overlapTop(SHEET_OVERLAP),
                ) {
                    when (selection) {
                        is MapSelection.Building -> BuildingSheetContent(
                            state = state,
                            today = today,
                            onSelectTab = { tab -> scope.launch { presenter.selectTab(tab) } },
                            onSelectCongestion = { fid, level -> scope.launch { presenter.selectCongestion(fid, level) } },
                            onSelectFloor = { floor -> scope.launch { presenter.selectFloor(selection.buildingId, floor) } },
                            // sd13-38〜39: イベントを押す
                            onEventTap = { ev -> onOpenEventDetail(ev.eventId) },
                            onEventLongPress = onEventLongPress,
                            // sd13-44〜45: ◯Fの利用を投稿を押す
                            onPostFloorClick = { floor -> onOpenPostScreen(false, selection.buildingId, floor) },
                        )
                        else -> {
                            ScheduleList(
                                state = state,
                                today = today,
                                onEventTap = { ev -> onOpenEventDetail(ev.eventId) },
                                onEventLongPress = onEventLongPress,
                                modifier = Modifier.weight(1f).padding(top = 10.dp),
                            )
                            KamattaButton(
                                text = "屋外の利用を投稿",
                                onClick = { onOpenPostScreen(true, null, null) },
                                modifier = Modifier.fillMaxWidth().padding(top = 10.dp),
                            )
                        }
                    }
                }
            }
        }

        // sd13-44, 46: 建物選択前の「投稿する」ボタン(fragment_map_default.xml btn10: 右下・幅 116・角丸 26・高さ 52)
        if (state.selection == MapSelection.None) {
            KamattaExtendedFab(
                text = "投稿する",
                onClick = { onOpenPostScreen(false, null, null) },
                modifier = Modifier.align(Alignment.BottomEnd),
            )
        }

        // sd13-41: イベントを浮き出させ、編集・削除のメニューを表示する(fragment_map_event_delete.xml)
        menuEvent?.let { ev ->
            FloatingEventMenu(
                event = ev,
                today = today,
                anchorY = menuAnchorY,
                onDismiss = { menuEvent = null },
                // sd13-42〜43: このイベントを編集を押す
                onEdit = {
                    menuEvent = null
                    onEditEvent(ev.eventId)
                },
                // sd13 ref イベントの削除(sd40)
                onDelete = {
                    menuEvent = null
                    confirmDeleteEvent = ev
                },
            )
        }
    }
}

/** 下の部品を上に [overlap] だけ伸ばして重ねる(XML の負の marginTop)。 */
private fun Modifier.overlapTop(overlap: Dp): Modifier = layout { measurable, constraints ->
    val extra = overlap.roundToPx()
    val placeable = measurable.measure(
        constraints.copy(
            minHeight = constraints.minHeight + extra,
            maxHeight = if (constraints.hasBoundedHeight) constraints.maxHeight + extra else constraints.maxHeight,
        ),
    )
    layout(placeable.width, placeable.height - extra) { placeable.place(0, -extra) }
}

/**
 * 地図の枠(外側 16・bg_r16_c_fff0bf_line_avatar)。上に建物・屋外のチップ(上 13・左右 12)、
 * 何も選んでいないときは下に案内(fragment_map_default.xml)。地図の画像とピンは素材待ち(#151)。
 */
@Composable
private fun MapArea(
    state: CampusMapUiState,
    onSelectBuilding: (Long) -> Unit,
    onSelectOutdoor: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(16.dp)
    Box(modifier = modifier.padding(16.dp)) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .clip(shape)
                .background(KamattaColors.CFFF0BF)
                .border(1.dp, KamattaColors.Avatar, shape),
        ) {
            Column(modifier = Modifier.fillMaxWidth().padding(top = 13.dp)) {
                // sd13-6: 主要施設のボタン一覧(横スクロール) + 屋外ボタン(product-specs/施設.md)
                if (state.isLoadingBuildings) {
                    LoadingBox(modifier = Modifier.fillMaxWidth().height(36.dp))
                } else {
                    BuildingChipBar(
                        buildings = state.buildings,
                        selection = state.selection,
                        onSelectBuilding = onSelectBuilding,
                        onSelectOutdoor = onSelectOutdoor,
                    )
                }
                // シートを開いている間のお知らせはシートの中に出す(地図の枠が低いため)
                if (state.selection == MapSelection.None) {
                    state.errorMessage?.let { msg -> ErrorBanner(msg, modifier = Modifier.padding(start = 12.dp, top = 10.dp, end = 12.dp)) }
                    state.infoMessage?.let { msg -> InfoBanner(msg, modifier = Modifier.padding(start = 12.dp, top = 10.dp, end = 12.dp)) }
                }
            }
            if (state.selection == MapSelection.None && !state.isLoadingBuildings) {
                // 案内(bg_r18_white_line_border_2・13sp text_secondary・左右 17 上下 9・影 2・下 105)
                val pillShape = RoundedCornerShape(18.dp)
                Text(
                    text = if (state.buildings.isEmpty()) "登録されている建物がありません" else "建物を選ぶと、階と利用予定が表示されます",
                    fontSize = KamattaTextSize.T13,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .padding(start = 12.dp, end = 12.dp, bottom = 105.dp)
                        .shadow(2.dp, pillShape)
                        .clip(pillShape)
                        .background(KamattaColors.White)
                        .border(1.dp, KamattaColors.Border, pillShape)
                        .padding(horizontal = 17.dp, vertical = 9.dp),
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
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        buildings.forEach { b ->
            PlaceChipButton(
                label = b.buildingName,
                selected = (selection as? MapSelection.Building)?.buildingId == b.buildingId,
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
            .heightIn(min = 32.dp)
            .shadow(2.dp, shape)
            .clip(shape)
            .background(if (selected) KamattaColors.Primary else KamattaColors.White)
            .then(if (selected) Modifier else Modifier.border(1.dp, KamattaColors.Border, shape))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 15.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            fontSize = KamattaTextSize.T13,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.TextPrimary,
            maxLines = 1,
        )
    }
}

/**
 * 地図の下に重ねるシート(fragment_map.xml: 白・上の角丸 20・影 5・内側 16/8/16/12・つまみ border_strong の 40×4、
 * 題名 16sp 太字と閉じる(44dp・角丸 12・primary_container・ic_close_22))。
 */
@Composable
private fun MapSheet(
    title: String,
    onClose: () -> Unit,
    errorMessage: String?,
    infoMessage: String?,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp)
    Column(
        modifier = modifier
            .fillMaxWidth()
            .shadow(5.dp, shape)
            .clip(shape)
            .background(KamattaColors.White)
            .padding(start = 16.dp, top = 8.dp, end = 16.dp, bottom = 12.dp),
    ) {
        Box(
            modifier = Modifier
                .align(Alignment.CenterHorizontally)
                .size(width = 40.dp, height = 4.dp)
                .clip(RoundedCornerShape(2.dp))
                .background(KamattaColors.BorderStrong),
        )
        Row(modifier = Modifier.fillMaxWidth().padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = title,
                fontSize = KamattaTextSize.T16,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            TopBarIconButton(Res.drawable.ic_close_22, "閉じる", onClose)
        }
        errorMessage?.let { ErrorBanner(it, modifier = Modifier.padding(top = 8.dp)) }
        infoMessage?.let { InfoBanner(it, modifier = Modifier.padding(top = 8.dp)) }
        content()
    }
}

@Composable
private fun ColumnScope.BuildingSheetContent(
    state: CampusMapUiState,
    today: JstDate,
    onSelectTab: (BuildingSheetTab) -> Unit,
    onSelectCongestion: (Long, CongestionLevelOption) -> Unit,
    onSelectFloor: (Int) -> Unit,
    onEventTap: (FloorEventItemDto) -> Unit,
    onEventLongPress: (FloorEventItemDto, Float) -> Unit,
    onPostFloorClick: (Int) -> Unit,
) {
    // タブ: 共有施設 / 階を選ぶ(fragment_map_shared.xml btn11・btn12。上 10)
    UnderlineTabs(
        labels = listOf("共有施設", "階を選ぶ"),
        selectedIndex = if (state.activeTab == BuildingSheetTab.SHARED) 0 else 1,
        onSelect = { index -> onSelectTab(if (index == 0) BuildingSheetTab.SHARED else BuildingSheetTab.FLOORS) },
        modifier = Modifier.padding(top = 10.dp),
    )

    val info = state.buildingInfo
    when {
        state.isLoadingDetail -> LoadingBox(modifier = Modifier.weight(1f))
        info == null -> EmptyStateBox("建物の情報を取得できませんでした。", modifier = Modifier.padding(top = 10.dp))
        state.activeTab == BuildingSheetTab.SHARED -> {
            // 共有施設(上 10 から縦に動かす・下 12)
            Column(
                modifier = Modifier
                    .weight(1f)
                    .padding(top = 10.dp)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = 12.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = buildAnnotatedString {
                        append("${info.building.buildingName}の共有施設")
                        withStyle(SpanStyle(color = KamattaColors.TextSecondary)) { append("　タップで今の混雑を投稿") }
                    },
                    fontSize = KamattaTextSize.T13,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                    modifier = Modifier.padding(top = 4.dp),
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
            }
        }
        else -> {
            // 階を選ぶタブ(sd13-28〜37)。階は 5 つずつ同じ幅で並べる(btn13〜17: 高さ 48・角丸 12・15sp 太字・間 8)
            Column(modifier = Modifier.padding(top = 10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                info.floors.chunked(FLOORS_PER_ROW).forEach { rowFloors ->
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        rowFloors.forEach { floor ->
                            SegmentChoiceButton(
                                label = "${floor}F",
                                selected = state.selectedFloor == floor,
                                onClick = { onSelectFloor(floor) },
                                fontSize = KamattaTextSize.T15,
                                modifier = Modifier.weight(1f),
                            )
                        }
                        repeat(FLOORS_PER_ROW - rowFloors.size) { Spacer(Modifier.weight(1f)) }
                    }
                }
            }
            val floor = state.selectedFloor
            if (floor != null) {
                Text(
                    text = "${floor}Fの利用予定",
                    fontSize = KamattaTextSize.T13,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.TextPrimary,
                    modifier = Modifier.padding(top = 10.dp),
                )
                ScheduleList(
                    state = state,
                    today = today,
                    onEventTap = onEventTap,
                    onEventLongPress = onEventLongPress,
                    modifier = Modifier.weight(1f).padding(top = 10.dp),
                )
                KamattaButton(
                    text = "${floor}Fの利用を投稿",
                    onClick = { onPostFloorClick(floor) },
                    modifier = Modifier.fillMaxWidth().padding(top = 10.dp),
                )
            } else {
                Spacer(Modifier.weight(1f))
            }
        }
    }
}

/** 階のボタンを 1 行に並べる数(fragment_map.xml の 1F〜5F)。 */
private const val FLOORS_PER_ROW = 5

/**
 * 共有施設の混雑(fragment_map_shared.xml: 混雑の段階ごとの地(c_bfe6cd / c_ffe98a / c_fbbdb5)・角丸 14・内側 12、
 * 名前 14sp 太字 + 階 12sp、右に今の混雑の札(白・角丸 10)、下に 3 択(白・角丸 12・高さ 48・14sp 太字。自分の選択は primary))。
 */
@Composable
private fun SharedFacilityCongestionCard(
    facility: SharedFacilityWithCongestionDto,
    isSubmitting: Boolean,
    onSelectLevel: (CongestionLevelOption) -> Unit,
) {
    val level = facility.congestion.currentLevel
    val bgColor = when (level) {
        1 -> KamattaColors.CBFE6CD
        2 -> KamattaColors.CFFE98A
        3 -> KamattaColors.CFBBDB5
        else -> KamattaColors.SurfaceVariant
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(bgColor)
            .padding(12.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = facility.facilityName,
                fontSize = KamattaTextSize.T14,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            facility.floorNumber?.let { fl ->
                Text(
                    text = "${fl}F",
                    fontSize = KamattaTextSize.T12,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.padding(start = 8.dp),
                )
            }
            Spacer(Modifier.weight(1f))
            // 今の混雑(bg_r10_white_2: 空いている=success・やや混雑=c_7a5200・混雑=error_dark)
            Text(
                text = congestionBadgeLabel(facility.congestion.currentLevelLabel),
                fontSize = KamattaTextSize.T12,
                fontWeight = FontWeight.Bold,
                color = when (level) {
                    1 -> KamattaColors.Success
                    2 -> KamattaColors.C7A5200
                    3 -> KamattaColors.ErrorDark
                    else -> KamattaColors.TextSecondary
                },
                modifier = Modifier
                    .padding(start = 8.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(KamattaColors.White)
                    .padding(horizontal = 10.dp, vertical = 2.dp),
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth().padding(top = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            CongestionLevelOption.entries.forEach { opt ->
                val isMine = facility.congestion.myLevel == opt.code
                val shape = RoundedCornerShape(12.dp)
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .heightIn(min = 48.dp)
                        .clip(shape)
                        .background(if (isMine) KamattaColors.Primary else KamattaColors.White)
                        .then(if (isMine) Modifier.border(1.5.dp, KamattaColors.OnPrimaryContainer, shape) else Modifier)
                        .clickable(enabled = !isSubmitting, role = Role.RadioButton) { onSelectLevel(opt) },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = opt.label,
                        fontSize = KamattaTextSize.T14,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}

/** 利用予定の一覧(sd13-37: 部屋・時間つき)。縦に動かす。読み込み中・空はそれぞれの表示。 */
@Composable
private fun ScheduleList(
    state: CampusMapUiState,
    today: JstDate,
    onEventTap: (FloorEventItemDto) -> Unit,
    onEventLongPress: (FloorEventItemDto, Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val events = state.schedules?.events.orEmpty()
    val usePlans = state.schedules?.usePlans.orEmpty()
    Column(modifier = modifier.verticalScroll(rememberScrollState())) {
        when {
            state.isLoadingSchedules -> LoadingBox(modifier = Modifier.fillMaxWidth().height(64.dp))
            events.isEmpty() && usePlans.isEmpty() -> EmptyStateBox("イベント・利用予定はまだありません。")
            else -> {
                events.forEach { ev ->
                    EventScheduleRow(
                        event = ev,
                        today = today,
                        onTap = { onEventTap(ev) },
                        onLongPress = { top -> onEventLongPress(ev, top) },
                    )
                }
                usePlans.forEach { plan ->
                    MapScheduleRow(
                        room = plan.facilityName,
                        title = plan.comment,
                        time = mapEntryTimeLabel(plan.startsAt, today),
                        isMine = plan.isMine,
                        canceled = false,
                    )
                }
            }
        }
    }
}

/** イベントの行。押すと詳細へ、自分のイベントは長押しでメニュー(sd13-38・sd13-40)。 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun EventScheduleRow(
    event: FloorEventItemDto,
    today: JstDate,
    onTap: () -> Unit,
    onLongPress: (rowTopInRoot: Float) -> Unit,
) {
    var rowTop by remember { mutableFloatStateOf(0f) }
    MapScheduleRow(
        room = event.facilityName,
        title = event.eventTitle,
        time = mapEntryTimeLabel(event.startsAt, today),
        isMine = event.isMine,
        canceled = event.eventStatus == 2,
        modifier = Modifier
            .onGloballyPositioned { rowTop = it.positionInRoot().y }
            .combinedClickable(
                role = Role.Button,
                onClick = onTap,
                onLongClick = if (event.isMine) ({ onLongPress(rowTop) }) else null,
                onLongClickLabel = if (event.isMine) "編集・削除のメニュー" else null,
            ),
    )
}

/**
 * 利用予定の 1 行(fragment_map.xml btn18〜: 高さ 44 以上・下に divider の線、部屋 14sp 太字 on_primary_container、
 * 題名 14sp、時刻 12sp text_secondary)。自分のものは「自分」の札(bg_r9_primary_container)、中止は「中止」。
 */
@Composable
private fun MapScheduleRow(
    room: String,
    title: String,
    time: String,
    isMine: Boolean,
    canceled: Boolean,
    modifier: Modifier = Modifier,
    floating: Boolean = false,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = if (floating) 52.dp else 44.dp)
            .then(if (floating) Modifier.padding(horizontal = 12.dp) else Modifier.bottomBorder(KamattaColors.Divider).padding(bottom = 1.dp)),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = room,
            fontSize = KamattaTextSize.T14,
            fontWeight = FontWeight.Bold,
            color = KamattaColors.OnPrimaryContainer,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.widthIn(min = if (floating) 41.dp else 40.dp, max = 112.dp),
        )
        Text(
            text = title,
            fontSize = KamattaTextSize.T14,
            fontWeight = if (floating) FontWeight.Bold else FontWeight.Normal,
            color = KamattaColors.TextPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).padding(start = 12.dp),
        )
        if (canceled) {
            StatusBadge("中止", KamattaColors.ErrorContainer, KamattaColors.ErrorDark, modifier = Modifier.padding(start = 12.dp))
        }
        if (isMine) {
            Text(
                text = "自分",
                fontSize = KamattaTextSize.T11,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.OnPrimaryContainer,
                modifier = Modifier
                    .padding(start = 12.dp)
                    .clip(RoundedCornerShape(9.dp))
                    .background(KamattaColors.PrimaryContainer)
                    .padding(horizontal = 8.dp, vertical = 1.dp),
            )
        }
        Text(
            text = time,
            fontSize = KamattaTextSize.T12,
            color = KamattaColors.TextSecondary,
            maxLines = 1,
            modifier = Modifier.padding(start = 12.dp),
        )
    }
}

/**
 * 長押しした自分のイベントを暗幕(text_primary の 45%)の上に浮かせ、下に編集・削除のメニューを出す(fragment_map_event_delete.xml)。
 * 浮かせた行は元の行の位置に重ね(白・角丸 14・影 8・高さ 52・左右に 4 はみ出す)、上に白の「長押しで選択中」。
 * メニューは白・角丸 14・影 8 に高さ 52 の 2 行(ic_edit_20 と text_primary、ic_delete_20 と error・15sp 太字)。暗幕を押すと閉じる。
 */
@Composable
private fun FloatingEventMenu(
    event: FloorEventItemDto,
    today: JstDate,
    anchorY: Float,
    onDismiss: () -> Unit,
    onEdit: () -> Unit,
    onDelete: () -> Unit,
) {
    val density = LocalDensity.current
    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .background(KamattaColors.TextPrimaryA73)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onDismiss,
            )
            .semantics { contentDescription = "メニューを閉じる" },
    ) {
        // 浮かせた行の上端 = 元の行の上端 - (「長押しで選択中」の 17 + 間 8) - (52 - 44) / 2
        val anchor = with(density) { anchorY.toDp() } - 29.dp
        val top = anchor.coerceIn(0.dp, (maxHeight - FLOATING_MENU_HEIGHT).coerceAtLeast(0.dp))
        val cardShape = RoundedCornerShape(14.dp)
        Column(
            modifier = Modifier
                .offset(y = top)
                .padding(horizontal = 12.dp)
                .fillMaxWidth(),
        ) {
            Text(
                text = "長押しで選択中",
                fontSize = KamattaTextSize.T12,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.White,
                modifier = Modifier.align(Alignment.CenterHorizontally).padding(bottom = 8.dp),
            )
            MapScheduleRow(
                room = event.facilityName,
                title = event.eventTitle,
                time = mapEntryTimeLabel(event.startsAt, today),
                isMine = true,
                canceled = event.eventStatus == 2,
                floating = true,
                modifier = Modifier.shadow(8.dp, cardShape).clip(cardShape).background(KamattaColors.White),
            )
            Column(
                modifier = Modifier
                    .padding(top = 10.dp)
                    .fillMaxWidth()
                    .shadow(8.dp, cardShape)
                    .clip(cardShape)
                    .background(KamattaColors.White),
            ) {
                FloatingMenuItem(Res.drawable.ic_edit_20, "このイベントを編集", KamattaColors.TextPrimary, onEdit, divider = true)
                FloatingMenuItem(Res.drawable.ic_delete_20, "このイベントを削除", KamattaColors.Error, onDelete, divider = false)
            }
        }
    }
}

@Composable
private fun FloatingMenuItem(
    icon: DrawableResource,
    label: String,
    color: Color,
    onClick: () -> Unit,
    divider: Boolean,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .then(if (divider) Modifier.bottomBorder(KamattaColors.Divider) else Modifier)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KamattaIcon(icon, null, 20.dp, color)
        Spacer(Modifier.width(10.dp))
        Text(label, fontSize = KamattaTextSize.T15, fontWeight = FontWeight.Bold, color = color)
    }
}
