package jp.kamatta.app.ui

// 学生アプリの共通部品(docs/references/android-layout/ のレイアウト XML に合わせる。1px = 1dp/1sp、ADR-0104)。
// 画面ファイルではここの部品と KamattaColors / KamattaTextSize を使い、色の直書きや文字によるアイコン代替をしない。
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_add
import jp.kamatta.app.generated.resources.ic_add_18
import jp.kamatta.app.generated.resources.ic_alert
import jp.kamatta.app.generated.resources.ic_back
import jp.kamatta.app.generated.resources.ic_bell
import jp.kamatta.app.generated.resources.ic_close
import jp.kamatta.app.generated.resources.ic_close_12_2
import jp.kamatta.app.generated.resources.ic_search
import jp.kamatta.app.generated.resources.ic_shape_7fb9b
import jp.kamatta.app.generated.resources.ic_shape_e2b66
import jp.kamatta.app.generated.resources.ic_shape_ea6f8
import org.jetbrains.compose.resources.DrawableResource
import org.jetbrains.compose.resources.painterResource

// ---------------------------------------------------------------------------
// 画面をまたぐ導線(App.kt が渡す)。トップバーの丸いプロフィールボタンと通知ベルが使う
// ---------------------------------------------------------------------------

/** 左上の丸いプロフィールボタン(fragment_timeline.xml btn1 ほか)を押したとき。null ならボタンを出さない。 */
val LocalOpenProfile = compositionLocalOf<(() -> Unit)?> { null }

/** 右上の通知ベル(fragment_timeline.xml btn2 ほか)を押したとき。null ならベルを出さない。 */
val LocalOpenNotifications = compositionLocalOf<(() -> Unit)?> { null }

// ---------------------------------------------------------------------------
// アイコン
// ---------------------------------------------------------------------------

/** デザイナー提供のベクターアイコン(composeResources/drawable/ic_*.xml)を色を付けて描く。 */
@Composable
fun KamattaIcon(
    icon: DrawableResource,
    contentDescription: String?,
    size: Dp,
    tint: Color,
    modifier: Modifier = Modifier,
) {
    Icon(
        painter = painterResource(icon),
        contentDescription = contentDescription,
        tint = tint,
        modifier = modifier.size(size),
    )
}

/** 押せるものの見た目(リップル)と役割をまとめて付ける。 */
private fun Modifier.kamattaClickable(
    enabled: Boolean = true,
    role: Role = Role.Button,
    onClick: () -> Unit,
): Modifier = clickable(enabled = enabled, role = role, onClick = onClick)

/** 1dp の下線(bg_white_edge_b など、layer-list で下だけ線を引く背景)。 */
fun Modifier.bottomBorder(color: Color, width: Dp = 1.dp): Modifier = drawBehind {
    val stroke = width.toPx()
    drawRect(color = color, topLeft = Offset(0f, size.height - stroke), size = size.copy(height = stroke))
}

/** 1dp の上線(bg_white_edge_t・bg_bottom_nav)。 */
fun Modifier.topBorder(color: Color, width: Dp = 1.dp): Modifier = drawBehind {
    drawRect(color = color, size = size.copy(height = width.toPx()))
}

// ---------------------------------------------------------------------------
// トップバー
// ---------------------------------------------------------------------------

/** トップバーの四角いアイコンボタンの見た目。 */
enum class TopBarButtonStyle {
    /** 44×44・角丸 12・primary_container の地・on_primary_container の色(戻る・通知・カレンダー)。 */
    Filled,

    /** 地なし・text_primary の色・左に -8dp 寄せる(プロフィール・設定・イベント詳細の戻る)。 */
    Plain,
}

/** トップバー右上などの 44×44 のアイコンボタン(bg_r12_primary_container + 22dp アイコン)。 */
@Composable
fun TopBarIconButton(
    icon: DrawableResource,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    style: TopBarButtonStyle = TopBarButtonStyle.Filled,
    tint: Color = if (style == TopBarButtonStyle.Filled) KamattaColors.OnPrimaryContainer else KamattaColors.TextPrimary,
    iconSize: Dp = 22.dp,
) {
    Box(
        modifier = modifier
            // 見た目は 44dp のまま、押せる範囲は 48dp 以上にする
            .minimumInteractiveComponentSize()
            .size(44.dp)
            .clip(RoundedCornerShape(12.dp))
            .then(
                if (style == TopBarButtonStyle.Filled) Modifier.background(KamattaColors.PrimaryContainer) else Modifier,
            )
            .kamattaClickable(onClick = onClick)
            .semantics { this.contentDescription = contentDescription },
        contentAlignment = Alignment.Center,
    ) {
        KamattaIcon(icon = icon, contentDescription = null, size = iconSize, tint = tint)
    }
}

/** 左上の丸いプロフィールボタン(bg_oval_avatar + ic_shape_e2b66)。 */
@Composable
fun ProfileCircleButton(onClick: () -> Unit, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .minimumInteractiveComponentSize()
            .size(44.dp)
            .clip(CircleShape)
            .background(KamattaColors.Avatar)
            .kamattaClickable(onClick = onClick)
            .semantics { contentDescription = "プロフィール" },
        contentAlignment = Alignment.Center,
    ) {
        KamattaIcon(Res.drawable.ic_shape_e2b66, null, 22.dp, KamattaColors.OnPrimaryContainer)
    }
}

/** 右上の通知ベル(LocalOpenNotifications があるときだけ出す)。 */
@Composable
fun NotificationBellButton(modifier: Modifier = Modifier) {
    val open = LocalOpenNotifications.current ?: return
    TopBarIconButton(Res.drawable.ic_bell, "通知", open, modifier)
}

/**
 * トップバーの土台(白地・下に border の 1dp 線・左右 16dp・上 14dp・下 15dp)。
 * 編集画面の小さいバー(fragment_post_new_d.xml)は [contentPadding] を 12,10,12,11 にする。
 */
@Composable
fun KamattaTopBarContainer(
    modifier: Modifier = Modifier,
    contentPadding: PaddingValues = PaddingValues(start = 16.dp, top = 14.dp, end = 16.dp, bottom = 15.dp),
    content: @Composable RowScope.() -> Unit,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .background(KamattaColors.Surface)
            .bottomBorder(KamattaColors.Border)
            .padding(contentPadding),
        verticalAlignment = Alignment.CenterVertically,
        content = content,
    )
}

@Composable
private fun TopBarTitle(text: String, modifier: Modifier = Modifier, fontSize: TextUnit = KamattaTextSize.T18) {
    Text(
        text = text,
        fontSize = fontSize,
        fontWeight = FontWeight.Bold,
        color = KamattaColors.TextPrimary,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier = modifier,
    )
}

/**
 * 下部タブの画面のトップバー(fragment_timeline.xml / fragment_events.xml / fragment_dm.xml など)。
 * 左に丸いプロフィールボタンと題名、右に [actions](既定は通知ベル)。
 */
@Composable
fun MainTopBar(
    title: String,
    modifier: Modifier = Modifier,
    actions: @Composable RowScope.() -> Unit = { NotificationBellButton() },
) {
    KamattaTopBarContainer(modifier) {
        LocalOpenProfile.current?.let { open ->
            ProfileCircleButton(onClick = open)
            Spacer(Modifier.width(12.dp))
        }
        TopBarTitle(title, Modifier.weight(1f))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            actions()
        }
    }
}

/**
 * 戻る・閉じるのあるトップバー(fragment_post_detail.xml・fragment_settings.xml・fragment_calendar_new.xml など)。
 * [backStyle] は Filled(角丸の黄色い地)と Plain(地なし・左へ -8dp)。[close] が true なら ✕(ic_close)にする。
 * [showBell] が true なら右端に通知ベル(デザインで通知ベルがある画面だけ)。
 */
@Composable
fun BackTopBar(
    title: String,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    backStyle: TopBarButtonStyle = TopBarButtonStyle.Filled,
    close: Boolean = false,
    showBell: Boolean = false,
    actions: @Composable RowScope.() -> Unit = {},
) {
    KamattaTopBarContainer(modifier) {
        TopBarIconButton(
            icon = if (close) Res.drawable.ic_close else Res.drawable.ic_back,
            contentDescription = if (close) "閉じる" else "戻る",
            onClick = onBack,
            style = backStyle,
            modifier = if (backStyle == TopBarButtonStyle.Plain) Modifier.offset(x = (-8).dp) else Modifier,
        )
        Spacer(Modifier.width(if (backStyle == TopBarButtonStyle.Plain) 4.dp else 12.dp))
        TopBarTitle(title, Modifier.weight(1f))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            actions()
            if (showBell) NotificationBellButton()
        }
    }
}

// ---------------------------------------------------------------------------
// 下部ナビゲーション(menu_bottom_nav.xml・color/bottom_nav_item.xml)
// ---------------------------------------------------------------------------

/**
 * 下部ナビゲーション。白地・上に border の 1dp 線・アイコン 24dp + ラベル 10sp。
 * 選択中は on_primary_container、他は text_secondary。DM に未読があれば赤い丸(Material の小さいバッジ 6dp・error)。
 * [selected] が null の画面(プロフィール・設定・通知など)はどれも選択しない。
 */
@Composable
fun KamattaBottomNav(
    selected: HomeTab?,
    hasUnreadDm: Boolean,
    onSelect: (HomeTab) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(80.dp)
            .background(KamattaColors.Surface)
            .topBorder(KamattaColors.Border)
            .selectableGroup(),
    ) {
        bottomNavItems(selected, hasUnreadDm).forEach { item ->
            val color = if (item.selected) KamattaColors.OnPrimaryContainer else KamattaColors.TextSecondary
            Column(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxSize()
                    // 選択中を TalkBack に伝える(「選択済み」と読む)
                    .selectable(selected = item.selected, role = Role.Tab) { onSelect(item.tab) }
                    .semantics {
                        contentDescription = if (item.showBadge) "${item.tab.label}(未読あり)" else item.tab.label
                    }
                    .padding(top = 16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Box {
                    KamattaIcon(item.tab.icon, null, 24.dp, color)
                    if (item.showBadge) {
                        // sd03-9: 未読の DM がある場合は DM タブに目印を付ける
                        Box(
                            modifier = Modifier
                                .align(Alignment.TopEnd)
                                .offset(x = 2.dp, y = (-1).dp)
                                .size(6.dp)
                                .clip(CircleShape)
                                .background(KamattaColors.Error),
                        )
                    }
                }
                Spacer(Modifier.height(8.dp))
                Text(
                    text = item.tab.label,
                    fontSize = KamattaTextSize.T10,
                    color = color,
                    fontWeight = if (item.selected) FontWeight.Bold else FontWeight.Normal,
                    maxLines = 1,
                )
            }
        }
    }
}

// ---------------------------------------------------------------------------
// FAB
// ---------------------------------------------------------------------------

/** 丸い ＋ ボタン(fragment_timeline.xml btn33: 56dp・primary・影 4dp・右 20dp 下 12dp(ナビの上))。 */
@Composable
fun KamattaFab(
    onClick: () -> Unit,
    contentDescription: String,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .padding(end = 20.dp, bottom = 12.dp)
            .size(56.dp)
            .shadow(4.dp, CircleShape)
            .clip(CircleShape)
            .background(KamattaColors.Primary)
            .kamattaClickable(onClick = onClick)
            .semantics { this.contentDescription = contentDescription },
        contentAlignment = Alignment.Center,
    ) {
        KamattaIcon(Res.drawable.ic_add, null, 22.dp, KamattaColors.TextPrimary)
    }
}

/** 文字つきの FAB(fragment_events.xml btn24「イベントを投稿」: 角丸 26・高さ 52・左右 18)。 */
@Composable
fun KamattaExtendedFab(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: DrawableResource = Res.drawable.ic_add_18,
) {
    Row(
        modifier = modifier
            .padding(end = 20.dp, bottom = 12.dp)
            .heightIn(min = 52.dp)
            .shadow(4.dp, RoundedCornerShape(26.dp))
            .clip(RoundedCornerShape(26.dp))
            .background(KamattaColors.Primary)
            .kamattaClickable(onClick = onClick)
            .padding(horizontal = 18.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KamattaIcon(icon, null, 18.dp, KamattaColors.TextPrimary)
        Spacer(Modifier.width(6.dp))
        Text(text, fontSize = KamattaTextSize.T14, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
    }
}

// ---------------------------------------------------------------------------
// タブ
// ---------------------------------------------------------------------------

/**
 * 2〜5 択の切り替え(fragment_timeline.xml の「タイムライン / フォロー中」、fragment_follow.xml、bottom_sheet_filter.xml の学年)。
 * c_e9ecf3 の角丸 12 の地に、選択中だけ白の角丸 12。文字 13sp 太字・高さ 44。
 */
@Composable
fun SegmentedTabs(
    labels: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(KamattaColors.CE9ECF3)
            .selectableGroup(),
    ) {
        labels.forEachIndexed { index, label ->
            val selected = index == selectedIndex
            Box(
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 44.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .then(if (selected) Modifier.background(KamattaColors.White) else Modifier)
                    .selectable(selected = selected, role = Role.Tab) { onSelect(index) }
                    .padding(horizontal = 8.dp, vertical = 3.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = label,
                    fontSize = KamattaTextSize.T13,
                    fontWeight = FontWeight.Bold,
                    color = if (selected) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
                    maxLines = 1,
                )
            }
        }
    }
}

/**
 * 内側に余白のある切り替え(fragment_calendar.xml の「月 / 週」: segment_bg の地・内側 3dp・選択中は白の角丸 10 + 影 1dp・14sp・高さ 36)。
 */
@Composable
fun InsetSegmentedTabs(
    labels: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(KamattaColors.SegmentBackground)
            .padding(3.dp)
            .selectableGroup(),
    ) {
        labels.forEachIndexed { index, label ->
            val selected = index == selectedIndex
            Box(
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 36.dp)
                    .then(
                        if (selected) {
                            Modifier.shadow(1.dp, RoundedCornerShape(10.dp)).background(KamattaColors.White, RoundedCornerShape(10.dp))
                        } else {
                            Modifier
                        },
                    )
                    .clip(RoundedCornerShape(10.dp))
                    .selectable(selected = selected, role = Role.Tab) { onSelect(index) }
                    .padding(horizontal = 6.dp, vertical = 1.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = label,
                    fontSize = KamattaTextSize.T14,
                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
                    color = if (selected) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
                    maxLines = 1,
                )
            }
        }
    }
}

/**
 * 下線のタブ(fragment_notifications.xml・fragment_profile.xml: 白地・左右 8dp・選択中は primary の 3dp 下線・14sp 太字・高さ 46)。
 */
@Composable
fun UnderlineTabs(
    labels: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .background(KamattaColors.Surface)
            .bottomBorder(KamattaColors.Border)
            .padding(start = 8.dp, end = 8.dp, bottom = 1.dp)
            .selectableGroup(),
    ) {
        labels.forEachIndexed { index, label ->
            val selected = index == selectedIndex
            Box(
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 46.dp)
                    .then(if (selected) Modifier.bottomBorder(KamattaColors.Primary, 3.dp) else Modifier)
                    .selectable(selected = selected, role = Role.Tab) { onSelect(index) }
                    .padding(bottom = 3.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = label,
                    fontSize = KamattaTextSize.T14,
                    fontWeight = FontWeight.Bold,
                    color = if (selected) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
                    maxLines = 1,
                )
            }
        }
    }
}

// ---------------------------------------------------------------------------
// チップ・バッジ
// ---------------------------------------------------------------------------

/** 外せる絞り込みチップ(fragment_events.xml btn4: primary_container・角丸 8・高さ 30・12sp 太字 + ✕ 12dp)。 */
@Composable
fun RemovableChip(label: String, onRemove: () -> Unit, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier
            .minimumInteractiveComponentSize()
            .heightIn(min = 30.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(KamattaColors.PrimaryContainer)
            .kamattaClickable(onClick = onRemove)
            .semantics { contentDescription = "${label}の絞り込みを外す" }
            .padding(start = 10.dp, end = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, fontSize = KamattaTextSize.T12, fontWeight = FontWeight.Bold, color = KamattaColors.OnPrimaryContainer, maxLines = 1)
        Spacer(Modifier.width(6.dp))
        KamattaIcon(Res.drawable.ic_close_12_2, null, 12.dp, KamattaColors.OnPrimaryContainer)
    }
}

/**
 * 並び替えなどの丸いチップ(fragment_events.xml btn7〜9・fragment_calendar.xml のカテゴリ)。
 * 選択中は text_primary の地に白の太字、未選択は白地に border_strong の線・text_secondary。角丸 18・高さ 36・左右 15。
 */
@Composable
fun PillChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    fontSize: TextUnit = KamattaTextSize.T12,
    enabled: Boolean = true,
    leading: (@Composable () -> Unit)? = null,
) {
    val shape = RoundedCornerShape(18.dp)
    Row(
        modifier = modifier
            .heightIn(min = 36.dp)
            .clip(shape)
            .background(if (selected) KamattaColors.TextPrimary else KamattaColors.White)
            .border(1.dp, if (selected) KamattaColors.TextPrimary else KamattaColors.BorderStrong, shape)
            .kamattaClickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 15.dp, vertical = 1.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (leading != null) {
            leading()
            Spacer(Modifier.width(6.dp))
        }
        Text(
            text = label,
            fontSize = fontSize,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
            color = when {
                selected -> KamattaColors.White
                enabled -> KamattaColors.TextSecondary
                else -> KamattaColors.TextHint
            },
            maxLines = 1,
        )
    }
}

/**
 * 選択肢のチップ(bottom_sheet_filter.xml btn2〜: 選択中は primary_container の地に primary の線・c_5a3a00 の太字、
 * 未選択は白地に border の線・text_primary。角丸 12・高さ 40・13sp)。
 */
@Composable
fun OptionChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val shape = RoundedCornerShape(12.dp)
    Box(
        modifier = modifier
            .heightIn(min = 40.dp)
            .clip(shape)
            .background(if (selected) KamattaColors.PrimaryContainer else KamattaColors.White)
            .border(1.dp, if (selected) KamattaColors.Primary else KamattaColors.Border, shape)
            .kamattaClickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 15.dp, vertical = 1.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            fontSize = KamattaTextSize.T13,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
            color = when {
                selected -> KamattaColors.C5A3A00
                enabled -> KamattaColors.TextPrimary
                else -> KamattaColors.TextHint
            },
            maxLines = 1,
        )
    }
}

/** 検索候補などの小さいチップ(fragment_search_discover.xml btn4〜: 白地・border の線・角丸 16・高さ 32・12sp)。 */
@Composable
fun SuggestionChip(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: DrawableResource? = null,
) {
    val shape = RoundedCornerShape(16.dp)
    Row(
        modifier = modifier
            .heightIn(min = 32.dp)
            .clip(shape)
            .background(KamattaColors.White)
            .border(1.dp, KamattaColors.Border, shape)
            .kamattaClickable(onClick = onClick)
            .padding(horizontal = 13.dp, vertical = 1.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            KamattaIcon(icon, null, 14.dp, KamattaColors.TextSecondary)
            Spacer(Modifier.width(4.dp))
        }
        Text(label, fontSize = KamattaTextSize.T12, color = KamattaColors.TextSecondary, maxLines = 1)
    }
}

/** 札(fragment_events.xml の「中止」「あと2日」「自分のイベント」: 角丸 10(中止は 9)・左右 8 上下 2・11sp 太字)。 */
@Composable
fun StatusBadge(
    label: String,
    background: Color,
    foreground: Color,
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 10.dp,
) {
    Text(
        text = label,
        fontSize = KamattaTextSize.T11,
        fontWeight = FontWeight.Bold,
        color = foreground,
        maxLines = 1,
        modifier = modifier
            .clip(RoundedCornerShape(cornerRadius))
            .background(background)
            .padding(horizontal = 8.dp, vertical = 2.dp),
    )
}

/**
 * 検索欄の右端の検索ボタン(虫めがね 20dp・40dp・角丸 12・primary_container の地)。
 * キーボードの検索キーと同じ検索を実行する(キーボードに検索キーが無い・閉じたときにも押せるように)。押せる範囲は 48dp 以上。
 */
@Composable
fun SearchSubmitButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    contentDescription: String = "検索",
) {
    Box(
        modifier = modifier
            .minimumInteractiveComponentSize()
            .size(40.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(KamattaColors.PrimaryContainer)
            .kamattaClickable(onClick = onClick)
            .semantics { this.contentDescription = contentDescription },
        contentAlignment = Alignment.Center,
    ) {
        KamattaIcon(Res.drawable.ic_search, null, 20.dp, KamattaColors.OnPrimaryContainer)
    }
}

/** 絞り込みボタン(fragment_events.xml btn6: 40dp・ic_shape_ea6f8 20dp。絞り込み中は右上に primary の丸 12dp + 白線 2dp)。 */
@Composable
fun FilterIconButton(
    active: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    contentDescription: String = "絞り込む",
) {
    Box(
        modifier = modifier
            .minimumInteractiveComponentSize()
            .size(40.dp)
            .clip(RoundedCornerShape(12.dp))
            .kamattaClickable(onClick = onClick)
            .semantics { this.contentDescription = if (active) "$contentDescription(絞り込み中)" else contentDescription },
        contentAlignment = Alignment.Center,
    ) {
        KamattaIcon(Res.drawable.ic_shape_ea6f8, null, 20.dp, KamattaColors.TextPrimary)
        if (active) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(top = 8.dp, end = 8.dp)
                    .size(12.dp)
                    .clip(CircleShape)
                    .background(KamattaColors.White)
                    .padding(2.dp)
                    .clip(CircleShape)
                    .background(KamattaColors.Primary),
            )
        }
    }
}

// ---------------------------------------------------------------------------
// ボタン
// ---------------------------------------------------------------------------

/** ボタンの色の種類。 */
enum class KamattaButtonStyle {
    /** primary の地・text_primary の太字(「投稿する」「参加希望」)。 */
    Primary,

    /** primary_container の地・on_primary_container の太字(「アカウント新規登録」「屋外」)。 */
    Secondary,

    /** 白地・border_strong の線・text_primary の太字(「Googleでログイン」「キャンセル」)。 */
    Outlined,

    /** surface_variant の地・text_primary の太字(ダイアログの「戻る」)。 */
    Neutral,

    /** error の地・白の太字(「削除する」「ログアウトする」)。 */
    Danger,
}

/** ボタンの大きさ。 */
enum class KamattaButtonSize(val minHeight: Dp, val corner: Dp, val fontSize: TextUnit, val horizontalPadding: Dp) {
    /** 画面下の主ボタン: 高さ 48・角丸 12・15sp。 */
    Large(48.dp, 12.dp, 15.sp, 16.dp),

    /** シートの確定ボタン: 高さ 52・角丸 14・15sp(bottom_sheet_filter.xml btn20・設定の確認シート)。 */
    Sheet(52.dp, 14.dp, 15.sp, 16.dp),

    /** トップバー右の「投稿」: 高さ 40・角丸 10・14sp(fragment_post_new_d.xml btn3)。 */
    Medium(40.dp, 10.dp, 14.sp, 16.dp),

    /** 行の中の「フォローする」: 高さ 36・角丸 10・12sp(fragment_follow.xml)。 */
    Small(36.dp, 10.dp, 12.sp, 12.dp),
}

/**
 * 共通のボタン。押せないとき(enabled = false)は border の地に text_secondary(fragment_report_form.xml の「通報する」)。
 */
@Composable
fun KamattaButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    style: KamattaButtonStyle = KamattaButtonStyle.Primary,
    size: KamattaButtonSize = KamattaButtonSize.Large,
    enabled: Boolean = true,
    icon: DrawableResource? = null,
) {
    val shape = RoundedCornerShape(size.corner)
    val (bg, fg) = when {
        !enabled -> KamattaColors.Border to KamattaColors.TextSecondary
        style == KamattaButtonStyle.Primary -> KamattaColors.Primary to KamattaColors.TextPrimary
        style == KamattaButtonStyle.Secondary -> KamattaColors.PrimaryContainer to KamattaColors.OnPrimaryContainer
        style == KamattaButtonStyle.Outlined -> KamattaColors.White to KamattaColors.TextPrimary
        style == KamattaButtonStyle.Neutral -> KamattaColors.SurfaceVariant to KamattaColors.TextPrimary
        else -> KamattaColors.Error to KamattaColors.White
    }
    Row(
        modifier = modifier
            .heightIn(min = size.minHeight)
            .clip(shape)
            .background(bg)
            .then(
                if (style == KamattaButtonStyle.Outlined && enabled) {
                    Modifier.border(1.dp, KamattaColors.BorderStrong, shape)
                } else {
                    Modifier
                },
            )
            .kamattaClickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = size.horizontalPadding),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            KamattaIcon(icon, null, 20.dp, fg)
            Spacer(Modifier.width(8.dp))
        }
        Text(
            text = text,
            fontSize = size.fontSize,
            fontWeight = FontWeight.Bold,
            color = fg,
            textAlign = TextAlign.Center,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** 文字だけのボタン(bottom_sheet_filter.xml btn1「リセット」・「すべて見る」: on_primary_container・13sp 太字・高さ 40)。 */
@Composable
fun KamattaTextButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    color: Color = KamattaColors.OnPrimaryContainer,
    enabled: Boolean = true,
    fontSize: TextUnit = KamattaTextSize.T13,
) {
    Box(
        modifier = modifier
            .heightIn(min = 40.dp)
            .clip(RoundedCornerShape(8.dp))
            .kamattaClickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 4.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            fontSize = fontSize,
            fontWeight = FontWeight.Bold,
            color = if (enabled) color else KamattaColors.TextHint,
            maxLines = 1,
        )
    }
}

/** アイコンと数のボタン(fragment_events.xml btn12 いいね: 18dp アイコン + 13sp 数・高さ 36)。 */
@Composable
fun IconCountButton(
    icon: DrawableResource,
    text: String,
    onClick: () -> Unit,
    contentDescription: String,
    modifier: Modifier = Modifier,
    tint: Color = KamattaColors.TextSecondary,
    iconSize: Dp = 18.dp,
    fontSize: TextUnit = KamattaTextSize.T13,
    minHeight: Dp = 36.dp,
) {
    Row(
        modifier = modifier
            .minimumInteractiveComponentSize()
            .heightIn(min = minHeight)
            .clip(RoundedCornerShape(8.dp))
            .kamattaClickable(onClick = onClick)
            .semantics { this.contentDescription = contentDescription }
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        KamattaIcon(icon, null, iconSize, tint)
        if (text.isNotEmpty()) {
            Spacer(Modifier.width(5.dp))
            Text(text, fontSize = fontSize, color = tint, maxLines = 1)
        }
    }
}

// ---------------------------------------------------------------------------
// 入力欄
// ---------------------------------------------------------------------------

/** 入力欄の上の見出し(13sp 太字・text_primary)。 */
@Composable
fun FieldLabel(text: String, modifier: Modifier = Modifier, required: Boolean = false) {
    Row(modifier = modifier, verticalAlignment = Alignment.CenterVertically) {
        Text(text, fontSize = KamattaTextSize.T13, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
        if (required) {
            Spacer(Modifier.width(6.dp))
            StatusBadge("必須", KamattaColors.ErrorContainer, KamattaColors.Error, cornerRadius = 9.dp)
        }
    }
}

/** 入力欄の下のエラー(ic_alert 14dp + 12sp 太字・error)。 */
@Composable
fun FieldError(text: String, modifier: Modifier = Modifier) {
    Row(modifier = modifier.padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        KamattaIcon(Res.drawable.ic_alert, null, 14.dp, KamattaColors.Error)
        Spacer(Modifier.width(4.dp))
        Text(text, fontSize = KamattaTextSize.T12, fontWeight = FontWeight.Bold, color = KamattaColors.Error)
    }
}

/** 入力欄の下の補足(11sp・text_secondary)。 */
@Composable
fun FieldHelper(text: String, modifier: Modifier = Modifier) {
    Text(text, fontSize = KamattaTextSize.T11, color = KamattaColors.TextSecondary, modifier = modifier.padding(top = 6.dp))
}

/**
 * 入力欄(bg_r12_white_line_border_strong: 白地・border_strong の線・角丸 12・高さ 48・左右 15・15sp)。
 * エラーのときは error_field の地に error の線(bg_r12_error_field_line_error)。
 * 複数行([singleLine] = false)は上詰めで上下 13、高さは [minHeight](例: 説明欄 110)。
 */
@Composable
fun KamattaTextField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String? = null,
    isError: Boolean = false,
    enabled: Boolean = true,
    singleLine: Boolean = true,
    minHeight: Dp = 48.dp,
    maxLines: Int = if (singleLine) 1 else Int.MAX_VALUE,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    contentDescription: String? = null,
    trailing: (@Composable () -> Unit)? = null,
) {
    val shape = RoundedCornerShape(12.dp)
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        enabled = enabled,
        singleLine = singleLine,
        maxLines = maxLines,
        keyboardOptions = keyboardOptions,
        keyboardActions = keyboardActions,
        visualTransformation = visualTransformation,
        textStyle = LocalTextStyle.current.copy(
            fontSize = KamattaTextSize.T15,
            color = if (enabled) KamattaColors.TextPrimary else KamattaColors.TextSecondary,
        ),
        cursorBrush = SolidColor(KamattaColors.OnPrimaryContainer),
        modifier = modifier
            .fillMaxWidth()
            .then(if (contentDescription != null) Modifier.semantics { this.contentDescription = contentDescription } else Modifier),
        decorationBox = { inner ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = minHeight)
                    .clip(shape)
                    .background(if (isError) KamattaColors.ErrorField else KamattaColors.White)
                    .border(1.dp, if (isError) KamattaColors.Error else KamattaColors.BorderStrong, shape)
                    .padding(
                        start = 15.dp,
                        end = if (trailing != null) 8.dp else 15.dp,
                        top = if (singleLine) 1.dp else 13.dp,
                        bottom = if (singleLine) 1.dp else 13.dp,
                    ),
                verticalAlignment = if (singleLine) Alignment.CenterVertically else Alignment.Top,
            ) {
                Box(Modifier.weight(1f)) {
                    if (value.isEmpty() && placeholder != null) {
                        Text(placeholder, fontSize = KamattaTextSize.T15, color = KamattaColors.TextHint, maxLines = maxLines)
                    }
                    inner()
                }
                if (trailing != null) {
                    Spacer(Modifier.width(8.dp))
                    trailing()
                }
            }
        },
    )
}

/**
 * 検索欄(fragment_search_discover.xml: 白地・border の線・角丸 12・高さ 48・虫めがね 20dp・14sp)。
 * [trailing] に絞り込みボタンなどを置ける。
 */
@Composable
fun KamattaSearchField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
    trailing: (@Composable () -> Unit)? = null,
) {
    val shape = RoundedCornerShape(12.dp)
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        singleLine = true,
        keyboardOptions = keyboardOptions,
        keyboardActions = keyboardActions,
        textStyle = LocalTextStyle.current.copy(fontSize = KamattaTextSize.T14, color = KamattaColors.TextPrimary),
        cursorBrush = SolidColor(KamattaColors.OnPrimaryContainer),
        modifier = modifier.fillMaxWidth().semantics { contentDescription = placeholder },
        decorationBox = { inner ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .clip(shape)
                    .background(KamattaColors.White)
                    .border(1.dp, KamattaColors.Border, shape)
                    .padding(start = 15.dp, end = if (trailing != null) 3.dp else 15.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                KamattaIcon(Res.drawable.ic_search, null, 20.dp, KamattaColors.TextSecondary)
                Spacer(Modifier.width(10.dp))
                Box(Modifier.weight(1f)) {
                    if (value.isEmpty()) {
                        Text(placeholder, fontSize = KamattaTextSize.T14, color = KamattaColors.TextHint, maxLines = 1)
                    }
                    inner()
                }
                if (trailing != null) trailing()
            }
        },
    )
}

// ---------------------------------------------------------------------------
// ダイアログ・ボトムシート
// ---------------------------------------------------------------------------

/**
 * 中央のダイアログ(fragment_event_host_delete.xml・fragment_event_host_cancel.xml)。
 * 白・角丸 20・左右 20 の余白・内側 20/22/20/18。丸い 48dp のアイコン、題名 18sp、本文 14sp text_body、
 * 下に「戻る」(surface_variant)と確定ボタン([confirmColor])を横に並べる。暗幕は text_primary の 50%。
 */
@Composable
fun KamattaDialog(
    title: String,
    onDismiss: () -> Unit,
    confirmText: String,
    onConfirm: () -> Unit,
    modifier: Modifier = Modifier,
    message: String? = null,
    icon: DrawableResource? = null,
    iconBackground: Color = KamattaColors.ErrorContainer,
    iconTint: Color = KamattaColors.Error,
    confirmColor: Color = KamattaColors.Error,
    confirmTextColor: Color = KamattaColors.White,
    confirmEnabled: Boolean = true,
    dismissText: String = "戻る",
    content: (@Composable ColumnScope.() -> Unit)? = null,
) {
    Dialog(onDismissRequest = onDismiss, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Column(
            modifier = modifier
                .padding(horizontal = 20.dp)
                .fillMaxWidth()
                .shadow(8.dp, RoundedCornerShape(20.dp))
                .clip(RoundedCornerShape(20.dp))
                .background(KamattaColors.White)
                .padding(start = 20.dp, top = 22.dp, end = 20.dp, bottom = 18.dp),
        ) {
            if (icon != null) {
                Box(
                    modifier = Modifier.size(48.dp).clip(CircleShape).background(iconBackground),
                    contentAlignment = Alignment.Center,
                ) {
                    KamattaIcon(icon, null, 24.dp, iconTint)
                }
                Spacer(Modifier.height(12.dp))
            }
            Text(title, fontSize = KamattaTextSize.T18, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
            if (message != null) {
                Spacer(Modifier.height(12.dp))
                Text(message, fontSize = KamattaTextSize.T14, color = KamattaColors.TextBody, lineHeight = 24.sp)
            }
            if (content != null) {
                Spacer(Modifier.height(12.dp))
                content()
            }
            Spacer(Modifier.height(16.dp))
            Row(Modifier.fillMaxWidth()) {
                KamattaButton(
                    text = dismissText,
                    onClick = onDismiss,
                    style = KamattaButtonStyle.Neutral,
                    modifier = Modifier.weight(1f),
                )
                Spacer(Modifier.width(10.dp))
                val shape = RoundedCornerShape(12.dp)
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .heightIn(min = 48.dp)
                        .clip(shape)
                        .background(if (confirmEnabled) confirmColor else KamattaColors.Border)
                        .kamattaClickable(enabled = confirmEnabled, onClick = onConfirm),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        confirmText,
                        fontSize = KamattaTextSize.T15,
                        fontWeight = FontWeight.Bold,
                        color = if (confirmEnabled) confirmTextColor else KamattaColors.TextSecondary,
                    )
                }
            }
        }
    }
}

/** シート上端のつまみ(bg_r2_border_strong: 40×5・角丸 2.5)。 */
@Composable
fun SheetHandle(modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .padding(top = 8.dp)
            .size(width = 40.dp, height = 5.dp)
            .clip(RoundedCornerShape(2.5.dp))
            .background(KamattaColors.BorderStrong),
    )
}

/**
 * 下から出るシート(bottom_sheet_filter.xml・fragment_settings_logout.xml: 白・上の角丸 24・左右 16・つまみ 40×5)。
 * 暗幕は text_primary の 55%(bg_text_primary_a8c)。
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun KamattaBottomSheet(
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val state = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = state,
        shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
        containerColor = KamattaColors.White,
        contentColor = KamattaColors.TextPrimary,
        scrimColor = KamattaColors.TextPrimaryA8C,
        tonalElevation = 0.dp,
        dragHandle = { SheetHandle() },
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 28.dp),
            content = content,
        )
    }
}

/**
 * 確認のシート(fragment_settings_logout.xml / fragment_settings_delete.xml)。
 * 丸い 56dp のアイコン(error_container の地)・題名 19sp・[content]・危険ボタン(error・高さ 52・角丸 14)と「キャンセル」(白・線)。
 */
@Composable
fun KamattaConfirmSheet(
    title: String,
    icon: DrawableResource,
    confirmText: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
    confirmEnabled: Boolean = true,
    content: @Composable ColumnScope.() -> Unit = {},
) {
    KamattaBottomSheet(onDismiss = onDismiss) {
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            Spacer(Modifier.height(12.dp))
            Box(
                modifier = Modifier.size(56.dp).clip(CircleShape).background(KamattaColors.ErrorContainer),
                contentAlignment = Alignment.Center,
            ) {
                KamattaIcon(icon, null, 26.dp, KamattaColors.ErrorDark)
            }
            Spacer(Modifier.height(14.dp))
            Text(title, fontSize = KamattaTextSize.T19, fontWeight = FontWeight.Bold, color = KamattaColors.TextPrimary)
        }
        content()
        Spacer(Modifier.height(14.dp))
        KamattaButton(
            text = confirmText,
            onClick = onConfirm,
            style = KamattaButtonStyle.Danger,
            size = KamattaButtonSize.Sheet,
            enabled = confirmEnabled,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        KamattaButton(
            text = "キャンセル",
            onClick = onDismiss,
            style = KamattaButtonStyle.Outlined,
            size = KamattaButtonSize.Sheet,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

/**
 * ⋯ から開くメニュー(fragment_profile_menu.xml: 白・border の線・角丸 14・影 8・幅 186)。
 * 中身は [KamattaMenuItem] を並べる。
 */
@Composable
fun KamattaDropdownMenu(
    expanded: Boolean,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    DropdownMenu(
        expanded = expanded,
        onDismissRequest = onDismiss,
        shape = RoundedCornerShape(14.dp),
        containerColor = KamattaColors.White,
        tonalElevation = 0.dp,
        shadowElevation = 8.dp,
        border = BorderStroke(1.dp, KamattaColors.Border),
        modifier = modifier.width(186.dp),
        content = content,
    )
}

/** メニューの 1 行(アイコン 18dp + 14sp・高さ 48・左右 16。削除などは error_dark)。 */
@Composable
fun KamattaMenuItem(
    label: String,
    onClick: () -> Unit,
    icon: DrawableResource? = null,
    danger: Boolean = false,
) {
    val color = if (danger) KamattaColors.ErrorDark else KamattaColors.TextPrimary
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .kamattaClickable(onClick = onClick)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            KamattaIcon(icon, null, 18.dp, color)
            Spacer(Modifier.width(10.dp))
        }
        Text(label, fontSize = KamattaTextSize.T14, color = color)
    }
}

// ---------------------------------------------------------------------------
// 空・エラー・読み込み中・お知らせ
// ---------------------------------------------------------------------------

/** 空の表示(fragment_event_detail_host_empty.xml「まだ質問はありません」: 白地・border_strong の線・角丸 14・内側 25・13sp)。 */
@Composable
fun EmptyStateBox(
    text: String,
    modifier: Modifier = Modifier,
    action: (@Composable () -> Unit)? = null,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(KamattaColors.White)
            .border(1.dp, KamattaColors.BorderStrong, RoundedCornerShape(14.dp))
            .padding(25.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(text, fontSize = KamattaTextSize.T13, color = KamattaColors.TextSecondary, textAlign = TextAlign.Center)
        if (action != null) {
            Spacer(Modifier.height(8.dp))
            action()
        }
    }
}

/**
 * エラーのお知らせ(fragment_notifications.xml の中止理由の枠: error_container の地・c_f5c2bc の線・角丸 12)。
 * ic_alert と 13sp の c_7a1c12 の文、[onRetry] があれば「再読み込み」。
 */
@Composable
fun ErrorBanner(
    message: String,
    modifier: Modifier = Modifier,
    onRetry: (() -> Unit)? = null,
    retryText: String = "再読み込み",
) {
    val shape = RoundedCornerShape(12.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(shape)
            .background(KamattaColors.ErrorContainer)
            .border(1.dp, KamattaColors.CF5C2BC, shape)
            .padding(start = 13.dp, end = if (onRetry != null) 6.dp else 13.dp, top = 9.dp, bottom = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KamattaIcon(Res.drawable.ic_alert, null, 18.dp, KamattaColors.Error)
        Spacer(Modifier.width(8.dp))
        Text(message, fontSize = KamattaTextSize.T13, color = KamattaColors.C7A1C12, modifier = Modifier.weight(1f))
        if (onRetry != null) {
            KamattaTextButton(retryText, onRetry, color = KamattaColors.ErrorDark)
        }
    }
}

/** 案内のお知らせ(primary_container の地・角丸 12・13sp on_primary_container)。 */
@Composable
fun InfoBanner(message: String, modifier: Modifier = Modifier) {
    Text(
        text = message,
        fontSize = KamattaTextSize.T13,
        color = KamattaColors.OnPrimaryContainer,
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(KamattaColors.PrimaryContainer)
            .padding(horizontal = 13.dp, vertical = 9.dp),
    )
}

/** 読み込み中(画面の中央に primary のくるくる)。 */
@Composable
fun LoadingBox(modifier: Modifier = Modifier) {
    Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        CircularProgressIndicator(color = KamattaColors.Primary)
    }
}

/** 完了のトースト(fragment_report_done.xml: text_primary の地・角丸 12・影 7・チェック 20dp + 白の 14sp 太字)。 */
@Composable
fun KamattaToast(message: String, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier
            .padding(horizontal = 16.dp)
            .fillMaxWidth()
            .shadow(7.dp, RoundedCornerShape(12.dp))
            .clip(RoundedCornerShape(12.dp))
            .background(KamattaColors.TextPrimary)
            .padding(16.dp, 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        KamattaIcon(Res.drawable.ic_shape_7fb9b, null, 20.dp, KamattaColors.Primary)
        Spacer(Modifier.width(10.dp))
        Text(message, fontSize = KamattaTextSize.T14, fontWeight = FontWeight.Bold, color = KamattaColors.White)
    }
}

/** 白いカード(bg_r16_white_line_border: 白地・border の線・角丸 16)。 */
@Composable
fun KamattaCard(
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 16.dp,
    background: Color = KamattaColors.White,
    borderColor: Color = KamattaColors.Border,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape: Shape = RoundedCornerShape(cornerRadius)
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = shape,
        color = background,
        border = BorderStroke(1.dp, borderColor),
    ) {
        Column(
            modifier = if (onClick != null) Modifier.kamattaClickable(onClick = onClick) else Modifier,
            content = content,
        )
    }
}

/** 設定などの見出し(fragment_settings.xml「通知」: 12sp 太字・text_secondary)。 */
@Composable
fun SectionLabel(text: String, modifier: Modifier = Modifier) {
    Text(text, fontSize = KamattaTextSize.T12, fontWeight = FontWeight.Bold, color = KamattaColors.TextSecondary, modifier = modifier)
}

/** 参加者の顔の重なり(fragment_events.xml: 26dp・白線 2dp・-6dp 重ね)。最大 [max] 個。 */
@Composable
fun AvatarStack(count: Int, modifier: Modifier = Modifier, max: Int = 3) {
    val shown = count.coerceIn(0, max)
    if (shown == 0) return
    Box(modifier = modifier.size(width = (26 + 20 * (shown - 1)).dp, height = 26.dp)) {
        repeat(shown) { index ->
            Box(
                modifier = Modifier
                    .offset(x = (20 * index).dp)
                    .size(26.dp)
                    .clip(CircleShape)
                    .background(KamattaColors.White)
                    .padding(2.dp)
                    .clip(CircleShape)
                    .background(KamattaColors.Avatar),
            )
        }
    }
}

/** 一覧の下に足す余白(丸い FAB と重ならないように。fragment_events.xml の下 84dp)。 */
val FabBottomPadding: Dp = 84.dp

/** LocalOpenProfile / LocalOpenNotifications をまとめて渡す。 */
@Composable
fun ProvideTopBarActions(
    onOpenProfile: (() -> Unit)?,
    onOpenNotifications: (() -> Unit)?,
    content: @Composable () -> Unit,
) {
    CompositionLocalProvider(
        LocalOpenProfile provides onOpenProfile,
        LocalOpenNotifications provides onOpenNotifications,
        content = content,
    )
}
