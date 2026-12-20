package jp.kamatta.app.ui

// 学生アプリ共通の画像・アバター・添付写真グリッド・動画プレースホルダ UI(ADR-0095)。
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_shape_cd5d5
import jp.kamatta.app.generated.resources.ic_shape_e2b66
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
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.painter.ColorPainter
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import coil3.compose.AsyncImagePainter
import coil3.compose.LocalPlatformContext
import coil3.request.ImageRequest
import jp.kamatta.app.util.mediaMemoryCacheKey
import jp.kamatta.app.util.resolveMediaUrl

/** 相対メディア URL(`/dev/media/files/...`)を解決するための API ベース URL。App.kt で提供する。 */
val LocalApiBaseUrl = compositionLocalOf { "" }

/**
 * URL またはローカルバイト列から Coil 3 の `ImageRequest` を組み立てる(ADR-0095)。
 * 本番 Supabase の署名付き絶対 URL はクエリ文字列を外した値を `memoryCacheKey` にして再取得を抑える。
 */
@Composable
private fun rememberMediaImageRequest(
    rawUrl: String?,
    localBytes: ByteArray? = null,
): ImageRequest? {
    val apiBaseUrl = LocalApiBaseUrl.current
    val context = LocalPlatformContext.current
    if (localBytes != null) {
        return remember(context, localBytes) {
            ImageRequest.Builder(context)
                .data(localBytes)
                .build()
        }
    }
    val resolvedUrl = resolveMediaUrl(apiBaseUrl, rawUrl) ?: return null
    val cacheKey = mediaMemoryCacheKey(apiBaseUrl, rawUrl)
    return remember(context, resolvedUrl, cacheKey) {
        ImageRequest.Builder(context)
            .data(resolvedUrl)
            .memoryCacheKey(cacheKey)
            .build()
    }
}

/**
 * ユーザーの丸アイコン。
 * `localBytes` または `iconUrl` があれば実画像を表示し、未設定・読み込み中・取得失敗時はデザインの丸(bg_oval_avatar)に
 * 人のアイコン(ic_shape_e2b66。fragment_settings.xml の 52dp に 24dp と同じ割合)を出す。`fallbackInitial`・`fontSize` は互換のために残す。
 * 一覧の行では名前の隣と読み上げが重複するため `contentDescription` は既定 `null` とし、プロフィール画面の大きいアイコンのみ指定する。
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
    contentDescription: String? = null,
) {
    val request = rememberMediaImageRequest(rawUrl = iconUrl, localBytes = localBytes)
    var loaded by remember { mutableStateOf(false) }

    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(KamattaColors.Avatar),
        contentAlignment = Alignment.Center,
    ) {
        if (request == null || !loaded) {
            KamattaIcon(
                icon = Res.drawable.ic_shape_e2b66,
                contentDescription = null,
                size = size * 0.46f,
                tint = KamattaColors.OnPrimaryContainer,
            )
        }
        if (request != null) {
            AsyncImage(
                model = request,
                contentDescription = contentDescription,
                contentScale = ContentScale.Crop,
                onState = { state -> loaded = state is AsyncImagePainter.State.Success },
                modifier = Modifier.fillMaxSize(),
            )
        }
    }
}

/**
 * 読み込み中・失敗時のフォールバックを備えた共通画像表示。
 * `rawUrl`(未解決の署名 URL / 相対パス)または `localBytes`(端末から選択直後のバイト列)を渡す。
 */
@Composable
fun KamattaAsyncImage(
    rawUrl: String? = null,
    localBytes: ByteArray? = null,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    contentScale: ContentScale = ContentScale.Crop,
    fallbackText: String? = "画像を読み込めませんでした",
) {
    val request = rememberMediaImageRequest(rawUrl = rawUrl, localBytes = localBytes)
    val placeholderPainter = remember { ColorPainter(KamattaColors.SurfaceVariant) }
    var isError by remember { mutableStateOf(false) }

    Box(
        modifier = modifier.background(KamattaColors.SurfaceVariant),
        contentAlignment = Alignment.Center,
    ) {
        if (request != null) {
            AsyncImage(
                model = request,
                contentDescription = contentDescription,
                placeholder = placeholderPainter,
                error = placeholderPainter,
                fallback = placeholderPainter,
                onLoading = { isError = false },
                onSuccess = { isError = false },
                onError = { isError = true },
                contentScale = contentScale,
                modifier = Modifier.fillMaxSize(),
            )
        }
        if ((request == null || isError) && fallbackText != null) {
            Text(
                text = fallbackText,
                fontSize = 12.sp,
                color = KamattaColors.TextSecondary,
                modifier = Modifier.padding(8.dp),
            )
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
    val request = rememberMediaImageRequest(rawUrl = headerUrl, localBytes = localBytes)
    val containerPainter = remember { ColorPainter(KamattaColors.PrimaryContainer) }

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(height)
            .background(KamattaColors.PrimaryContainer),
    ) {
        if (request != null) {
            AsyncImage(
                model = request,
                contentDescription = "ヘッダー画像",
                placeholder = containerPainter,
                error = containerPainter,
                fallback = containerPainter,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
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
    val validUrls = photoUrls.filter { resolveMediaUrl(apiBaseUrl, it) != null }
    if (validUrls.isEmpty()) return

    val shape = RoundedCornerShape(cornerRadius)
    when (validUrls.size) {
        1 -> {
            KamattaAsyncImage(
                rawUrl = validUrls[0],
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
                validUrls.forEachIndexed { idx, url ->
                    KamattaAsyncImage(
                        rawUrl = url,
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
                validUrls.chunked(2).forEachIndexed { rowIdx, rowUrls ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        rowUrls.forEachIndexed { colIdx, url ->
                            val index = rowIdx * 2 + colIdx + 1
                            KamattaAsyncImage(
                                rawUrl = url,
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
        color = KamattaColors.VideoBackground,
        border = BorderStroke(1.dp, KamattaColors.Border),
    ) {
        Column(
            modifier = Modifier.fillMaxSize(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            // 再生の印(fragment_post_new_d.xml の ic_shape_cd5d5)を半透明の丸に載せる
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .background(KamattaColors.TextPrimaryA73),
                contentAlignment = Alignment.Center,
            ) {
                KamattaIcon(Res.drawable.ic_shape_cd5d5, "動画", 20.dp, KamattaColors.White)
            }
            Spacer(modifier = Modifier.height(6.dp))
            Text(
                text = "動画",
                fontSize = KamattaTextSize.T12,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.White,
            )
        }
    }
}
