package jp.kamatta.app.ui

// sd21 フォロー一覧画面(フォロー中/フォロワー切替・名前検索・所属絞り込み・未フォロー/相互フォロー分け・フォロー切替・ユーザープロフィール遷移)。
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import jp.kamatta.app.data.FollowUserItem
import jp.kamatta.app.data.PostFilter
import kotlinx.coroutines.launch

@Composable
fun FollowListScreen(
    presenter: FollowListPresenter,
    onBack: () -> Unit,
    onOpenUserProfile: (Long) -> Unit,
    onSessionExpired: () -> Unit,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()
    var showFilterDialog by remember { mutableStateOf(false) }

    LaunchedEffect(presenter) {
        presenter.load()
    }
    LaunchedEffect(ui.sessionExpired) {
        if (ui.sessionExpired) onSessionExpired()
    }

    if (showFilterDialog) {
        var selectedCollege by remember(ui.filter) { mutableStateOf(ui.filter.college) }
        var selectedGrade by remember(ui.filter) { mutableStateOf(ui.filter.grade) }
        val colleges = remember(ui.departments) { ui.departments.map { it.college }.distinct() }
        AlertDialog(
            onDismissRequest = { showFilterDialog = false },
            title = { Text("所属・学年で絞り込む", fontWeight = FontWeight.Bold) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("カレッジ", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        FilterChipPill(
                            label = "指定なし",
                            selected = selectedCollege == null,
                            onClick = { selectedCollege = null },
                        )
                        colleges.take(3).forEach { col ->
                            FilterChipPill(
                                label = col,
                                selected = selectedCollege == col,
                                onClick = { selectedCollege = col },
                            )
                        }
                    }
                    Text("学年", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        FilterChipPill(
                            label = "すべて",
                            selected = selectedGrade == null,
                            onClick = { selectedGrade = null },
                        )
                        listOf(1, 2, 3, 4).forEach { g ->
                            FilterChipPill(
                                label = "${g}年",
                                selected = selectedGrade == g,
                                onClick = { selectedGrade = g },
                            )
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showFilterDialog = false
                        scope.launch {
                            presenter.applyFilter(
                                PostFilter(college = selectedCollege, grade = selectedGrade),
                            )
                        }
                    },
                ) {
                    Text("適用", fontWeight = FontWeight.Bold, color = KamattaColors.OnPrimaryContainer)
                }
            },
            dismissButton = {
                TextButton(onClick = { showFilterDialog = false }) {
                    Text("閉じる")
                }
            },
        )
    }

    Scaffold(
        containerColor = KamattaColors.Background,
        topBar = {
            Column(modifier = Modifier.background(KamattaColors.Surface)) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(onClick = onBack) {
                        Text("戻る", color = KamattaColors.OnPrimaryContainer, fontWeight = FontWeight.Bold)
                    }
                    Text(
                        text = ui.targetDisplayName.ifEmpty { "フォロー一覧" },
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        },
    ) { innerPadding ->
        Column(modifier = Modifier.fillMaxSize().padding(innerPadding)) {
            // フォロー中 / フォロワー タブ(fragment_follow.xml)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(KamattaColors.SurfaceVariant)
                    .padding(3.dp),
            ) {
                FollowListTab.entries.forEach { tab ->
                    val selected = ui.selectedTab == tab
                    val count = if (tab == FollowListTab.FOLLOWING) ui.followingCount else ui.followerCount
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(10.dp))
                            .background(
                                if (selected) KamattaColors.Surface else KamattaColors.SurfaceVariant,
                            )
                            .clickable { scope.launch { presenter.selectTab(tab) } }
                            .padding(vertical = 10.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = "${tab.label} $count",
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                            color = if (selected) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
                        )
                    }
                }
            }

            // 名前検索 + 絞り込みボタン(sd21-22〜29)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedTextField(
                    value = ui.searchQuery,
                    onValueChange = { presenter.updateSearchQuery(it) },
                    modifier = Modifier.weight(1f),
                    singleLine = true,
                    placeholder = { Text("名前で探す") },
                )
                Button(
                    onClick = { scope.launch { presenter.submitSearch() } },
                    shape = RoundedCornerShape(10.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = KamattaColors.Primary,
                        contentColor = KamattaColors.TextPrimary,
                    ),
                ) {
                    Text("検索", fontWeight = FontWeight.Bold)
                }
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = if (ui.filter.isActive) KamattaColors.PrimaryContainer else KamattaColors.Surface,
                    border = BorderStroke(1.dp, KamattaColors.Border),
                    modifier = Modifier.clickable { showFilterDialog = true },
                ) {
                    Text(
                        text = if (ui.filter.isActive) "絞込中" else "絞込",
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.OnPrimaryContainer,
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 14.dp),
                    )
                }
            }

            if (ui.filter.isActive) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 6.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(KamattaColors.PrimaryContainer)
                        .padding(horizontal = 10.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = "絞り込み: ${ui.filter.summaryLabel()}",
                        fontSize = 12.sp,
                        color = KamattaColors.OnPrimaryContainer,
                        fontWeight = FontWeight.Bold,
                    )
                    TextButton(onClick = { scope.launch { presenter.clearFilter() } }) {
                        Text("解除", fontSize = 12.sp, color = KamattaColors.OnPrimaryContainer)
                    }
                }
            }

            if (ui.errorMessage != null) {
                Surface(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp),
                    shape = RoundedCornerShape(10.dp),
                    color = KamattaColors.ErrorContainer,
                ) {
                    Text(
                        text = ui.errorMessage.orEmpty(),
                        fontSize = 12.sp,
                        color = KamattaColors.ErrorDark,
                        modifier = Modifier.padding(10.dp),
                    )
                }
            }

            when {
                ui.isLoading -> {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        CircularProgressIndicator()
                    }
                }
                ui.notFound -> {
                    Box(modifier = Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
                        Text("ユーザーが見つかりません", color = KamattaColors.TextSecondary)
                    }
                }
                ui.users.isEmpty() -> {
                    Box(modifier = Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
                        Text("該当するユーザーはいません", color = KamattaColors.TextSecondary)
                    }
                }
                ui.selectedTab == FollowListTab.FOLLOWERS -> {
                    // sd21-12: まだフォローしていない人と相互フォローを分けて表示する
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        if (ui.notFollowingUsers.isNotEmpty()) {
                            item {
                                Text(
                                    text = "まだフォローしていない人 (${ui.notFollowingUsers.size}人)",
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.TextSecondary,
                                )
                            }
                            items(ui.notFollowingUsers, key = { "nf-${it.userId}" }) { user ->
                                FollowUserRow(
                                    user = user,
                                    highlighted = true,
                                    onClickUser = { onOpenUserProfile(user.userId) },
                                    onToggleFollow = { scope.launch { presenter.toggleFollow(user.userId) } },
                                )
                            }
                        }
                        if (ui.mutualUsers.isNotEmpty()) {
                            item {
                                Spacer(modifier = Modifier.height(4.dp))
                                Text(
                                    text = "相互フォロー (${ui.mutualUsers.size}人)",
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.TextSecondary,
                                )
                            }
                            items(ui.mutualUsers, key = { "m-${it.userId}" }) { user ->
                                FollowUserRow(
                                    user = user,
                                    highlighted = false,
                                    onClickUser = { onOpenUserProfile(user.userId) },
                                    onToggleFollow = { scope.launch { presenter.toggleFollow(user.userId) } },
                                )
                            }
                        }
                        if (ui.otherUsers.isNotEmpty()) {
                            item {
                                Spacer(modifier = Modifier.height(4.dp))
                                Text(
                                    text = "その他 (${ui.otherUsers.size}人)",
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = KamattaColors.TextSecondary,
                                )
                            }
                            items(ui.otherUsers, key = { "o-${it.userId}" }) { user ->
                                FollowUserRow(
                                    user = user,
                                    highlighted = false,
                                    onClickUser = { onOpenUserProfile(user.userId) },
                                    onToggleFollow = { scope.launch { presenter.toggleFollow(user.userId) } },
                                )
                            }
                        }
                    }
                }
                else -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(ui.users, key = { "fl-${it.userId}" }) { user ->
                            FollowUserRow(
                                user = user,
                                highlighted = false,
                                onClickUser = { onOpenUserProfile(user.userId) },
                                onToggleFollow = { scope.launch { presenter.toggleFollow(user.userId) } },
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun FollowUserRow(
    user: FollowUserItem,
    highlighted: Boolean,
    onClickUser: () -> Unit,
    onToggleFollow: () -> Unit,
) {
    Surface(
        modifier = Modifier.fillMaxWidth().clickable(onClick = onClickUser),
        shape = RoundedCornerShape(14.dp),
        color = if (highlighted) KamattaColors.PrimaryContainer else KamattaColors.Surface,
        border = BorderStroke(1.dp, if (highlighted) KamattaColors.Avatar else KamattaColors.Border),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(42.dp)
                    .clip(CircleShape)
                    .background(KamattaColors.Avatar),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = user.displayName.take(1).ifEmpty { "?" },
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                    color = KamattaColors.OnPrimaryContainer,
                )
            }
            Spacer(modifier = Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = user.displayName,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    if (user.isStaff) {
                        Surface(
                            shape = RoundedCornerShape(6.dp),
                            color = KamattaColors.PrimaryContainer,
                        ) {
                            Text(
                                text = "教職員",
                                fontSize = 10.sp,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.OnPrimaryContainer,
                                modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                            )
                        }
                    }
                    if (user.isMutual) {
                        Surface(
                            shape = RoundedCornerShape(6.dp),
                            color = KamattaColors.SurfaceVariant,
                        ) {
                            Text(
                                text = "相互",
                                fontSize = 10.sp,
                                fontWeight = FontWeight.Bold,
                                color = KamattaColors.TextSecondary,
                                modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                            )
                        }
                    }
                }
                if (!user.isStaff) {
                    user.affiliationLabel()?.let { aff ->
                        Text(
                            text = aff,
                            fontSize = 12.sp,
                            color = KamattaColors.TextSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
            if (!user.isSelf) {
                Spacer(modifier = Modifier.width(8.dp))
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = if (user.isFollowing) KamattaColors.Surface else KamattaColors.Primary,
                    border = if (user.isFollowing) BorderStroke(1.dp, KamattaColors.BorderStrong) else null,
                    modifier = Modifier.clickable(onClick = onToggleFollow),
                ) {
                    Text(
                        text = if (user.isFollowing) "フォロー中" else "フォローする",
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                        color = if (user.isFollowing) KamattaColors.TextSecondary else KamattaColors.TextPrimary,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun FilterChipPill(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Surface(
        shape = RoundedCornerShape(8.dp),
        color = if (selected) KamattaColors.PrimaryContainer else KamattaColors.Surface,
        border = BorderStroke(1.dp, if (selected) KamattaColors.Primary else KamattaColors.Border),
        modifier = Modifier.clickable(onClick = onClick),
    ) {
        Text(
            text = label,
            fontSize = 11.sp,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
            color = KamattaColors.TextPrimary,
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 6.dp),
        )
    }
}
