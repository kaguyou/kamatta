package jp.kamatta.app.ui

// 学生アプリ共通の画像・アバター・添付写真グリッド・動画プレースホルダ UI(ADR-0095)。
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImagePainter
import coil3.compose.SubcomposeAsyncImage
import coil3.compose.SubcomposeAsyncImageContent
import jp.kamatta.app.util.resolveMediaUrl

/** 相対メディア URL(`/dev/media/files/...`)を解決するための API ベース URL。App.kt で提供する。 */
val LocalApiBaseUrl = compositionLocalOf { "" }

/**
 * ユーザーの丸アイコン。
 * `localBytes` または `iconUrl` があれば実画像を表示し、未設定・読み込み中・取得失敗時は既存の頭文字丸表示を維持する。
 */
@Composable
fun UserAvatar(
    iconUrl: String?,
    displayName: String,
    size: Dp,
    modifier: Modifier = Modifier,
    fallbackInitial: String = displayName.take(1).ifEmpty { "?" },
    fontSize: TextUnit = (size.value * 0.38f).sp,
    localBytes: ByteArray? = null,
) {
    val apiBaseUrl = LocalApiBaseUrl.current
    val model: Any? = localBytes ?: resolveMediaUrl(apiBaseUrl, iconUrl)

    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(KamattaColors.Avatar),
        contentAlignment = Alignment.Center,
    ) {
        if (model == null) {
            Text(
                text = fallbackInitial,
                fontSize = fontSize,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.OnPrimaryContainer,
            )
        } else {
            SubcomposeAsyncImage(
                model = model,
                contentDescription = "${displayName.ifEmpty { "ユーザー" }}のアイコン",
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            ) {
                val state by painter.state.collectAsState()
                if (state is AsyncImagePainter.State.Success) {
                    SubcomposeAsyncImageContent()
                } else {
                    Box(
                        modifier = Modifier.fillMaxSize(),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = fallbackInitial,
                            fontSize = fontSize,
                            fontWeight = FontWeight.Bold,
                            color = KamattaColors.OnPrimaryContainer,
                        )
                    }
                }
            }
        }
    }
}

/**
 * 読み込み中・失敗時のフォールバックを備えた共通画像表示。
 * `model` には解決済み URL 文字列またはローカル `ByteArray` を渡す。
 */
@Composable
fun KamattaAsyncImage(
    model: Any?,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    contentScale: ContentScale = ContentScale.Crop,
    fallbackText: String? = "画像を読み込めませんでした",
) {
    if (model == null) {
        Box(
            modifier = modifier.background(KamattaColors.SurfaceVariant),
            contentAlignment = Alignment.Center,
        ) {
            if (fallbackText != null) {
                Text(
                    text = fallbackText,
                    fontSize = 12.sp,
                    color = KamattaColors.TextSecondary,
                    modifier = Modifier.padding(8.dp),
                )
            }
        }
        return
    }
    SubcomposeAsyncImage(
        model = model,
        contentDescription = contentDescription,
        contentScale = contentScale,
        modifier = modifier.background(KamattaColors.SurfaceVariant),
    ) {
        val state by painter.state.collectAsState()
        when (state) {
            is AsyncImagePainter.State.Success -> SubcomposeAsyncImageContent()
            is AsyncImagePainter.State.Loading -> {
                Box(modifier = Modifier.fillMaxSize().background(KamattaColors.SurfaceVariant))
            }
            else -> {
                Box(
                    modifier = Modifier.fillMaxSize().background(KamattaColors.SurfaceVariant),
                    contentAlignment = Alignment.Center,
                ) {
                    if (fallbackText != null) {
                        Text(
                            text = fallbackText,
                            fontSize = 12.sp,
                            color = KamattaColors.TextSecondary,
                            modifier = Modifier.padding(8.dp),
                        )
                    }
                }
            }
        }
    }
}

/**
 * プロフィール上部ヘッダー画像帯(sd19・sd20・sd22)。
 * 未設定・読み込み中・取得失敗時は `KamattaColors.PrimaryContainer` の帯を表示する。
 */
@Composable
fun ProfileHeaderBanner(
    headerUrl: String?,
    modifier: Modifier = Modifier,
    height: Dp = 112.dp,
    localBytes: ByteArray? = null,
) {
    val apiBaseUrl = LocalApiBaseUrl.current
    val model: Any? = localBytes ?: resolveMediaUrl(apiBaseUrl, headerUrl)

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(height)
            .background(KamattaColors.PrimaryContainer),
    ) {
        if (model != null) {
            SubcomposeAsyncImage(
                model = model,
                contentDescription = "ヘッダー画像",
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            ) {
                val state by painter.state.collectAsState()
                if (state is AsyncImagePainter.State.Success) {
                    SubcomposeAsyncImageContent()
                }
            }
        }
    }
}

/**
 * 写真(最大 4 枚)のグリッド表示(投稿カード・DM トーク共通)。
 * シーケンス図に写真のタップ拡大操作は定義されていないため、タップ拡大は行わない。
 */
@Composable
fun PhotoGrid(
    photoUrls: List<String>,
    modifier: Modifier = Modifier,
    singleHeight: Dp = 200.dp,
    twoUpHeight: Dp = 150.dp,
    gridHeight: Dp = 130.dp,
    cornerRadius: Dp = 10.dp,
) {
    val apiBaseUrl = LocalApiBaseUrl.current
    val resolved = photoUrls.mapNotNull { resolveMediaUrl(apiBaseUrl, it) }
    if (resolved.isEmpty()) return

    val shape = RoundedCornerShape(cornerRadius)
    when (resolved.size) {
        1 -> {
            KamattaAsyncImage(
                model = resolved[0],
                contentDescription = "添付写真",
                modifier = modifier
                    .fillMaxWidth()
                    .height(singleHeight)
                    .clip(shape),
            )
        }
        2 -> {
            Row(
                modifier = modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                resolved.forEachIndexed { idx, url ->
                    KamattaAsyncImage(
                        model = url,
                        contentDescription = "添付写真 ${idx + 1}",
                        modifier = Modifier
                            .weight(1f)
                            .height(twoUpHeight)
                            .clip(shape),
                    )
                }
            }
        }
        else -> {
            Column(
                modifier = modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                resolved.chunked(2).forEachIndexed { rowIdx, rowUrls ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        rowUrls.forEachIndexed { colIdx, url ->
                            val index = rowIdx * 2 + colIdx + 1
                            KamattaAsyncImage(
                                model = url,
                                contentDescription = "添付写真 $index",
                                modifier = Modifier
                                    .weight(1f)
                                    .height(gridHeight)
                                    .clip(shape),
                            )
                        }
                    }
                }
            }
        }
    }
}

/**
 * 添付動画のプレースホルダ表示(sd03・sd05・sd18)。
 * 図に動画再生操作の定義がなく再生機能自体は #152 の残りのため、タップしても何も開かない明確な枠として表示する。
 */
@Composable
fun VideoPlaceholderBox(
    modifier: Modifier = Modifier,
    height: Dp = 150.dp,
    cornerRadius: Dp = 10.dp,
) {
    Surface(
        modifier = modifier
            .fillMaxWidth()
            .height(height),
        shape = RoundedCornerShape(cornerRadius),
        color = Color(0xFF1F242D),
        border = BorderStroke(1.dp, KamattaColors.Border),
    ) {
        Column(
            modifier = Modifier.fillMaxSize(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .background(Color(0x55FFFFFF)),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "▶",
                    fontSize = 18.sp,
                    color = Color.White,
                    fontWeight = FontWeight.Bold,
                )
            }
            Spacer(modifier = Modifier.height(6.dp))
            Text(
                text = "動画",
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                color = Color.White,
            )
        }
    }
}
