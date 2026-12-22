package jp.kamatta.app.platform

/**
 * 写真・動画の上限(product-specs/投稿とDM.md)。backend の `domain/media.rs` と同じ値にする。
 * Supabase 無料枠のファイル置き場(1 GB)に収めるため、写真はアプリで縮小してから送る。
 */
object MediaLimits {
    /** 写真 1 枚の上限(2 MB)。縮小した後でも超えるときは断る */
    const val MAX_PHOTO_BYTES: Long = 2L * 1024 * 1024

    /** 動画 1 本の上限(10 MB) */
    const val MAX_VIDEO_BYTES: Long = 10L * 1024 * 1024

    /** 動画の長さの上限(15 秒)。backend は長さを見られないので、アプリで確かめる(ADR-0109) */
    const val MAX_VIDEO_MILLIS: Long = 15_000

    /** 縮小した写真の長い辺(ピクセル)。断る判定ではなく縮める設定なので、名前に MAX を付けない */
    const val PHOTO_SHRINK_LONG_SIDE_PX: Int = 1080

    /** 縮小した写真の JPEG の画質(0〜100) */
    const val PHOTO_JPEG_QUALITY: Int = 85

    /**
     * 選んだファイルが上限に収まるかを見る。収まれば null、超えていれば利用者に見せる文を返す。
     * [videoMillis] は動画の長さ(分からなければ null。長さは見ずに大きさだけ見る)。
     */
    fun violation(media: PickedMedia, videoMillis: Long? = null): String? = when {
        media.isVideo && media.bytes.size > MAX_VIDEO_BYTES -> videoTooLarge(media.fileName)
        media.isVideo && videoMillis != null && videoMillis > MAX_VIDEO_MILLIS -> videoTooLong(media.fileName)
        !media.isVideo && media.bytes.size > MAX_PHOTO_BYTES ->
            "写真は 1 枚 2 MB までです(${media.fileName})"
        else -> null
    }

    /** 動画が大きすぎるときの文(読み込む前に断るときも同じ文にする) */
    fun videoTooLarge(fileName: String): String = "動画は 10 MB までです($fileName)"

    /** 動画が長すぎるときの文 */
    fun videoTooLong(fileName: String): String = "動画は 15 秒までです($fileName)"

    /**
     * 縮小した後の大きさ(幅・高さ)。長い辺が [PHOTO_SHRINK_LONG_SIDE_PX] を超えるときだけ、縦横の比を保って縮める。
     */
    fun scaledSize(width: Int, height: Int): Pair<Int, Int> {
        val longSide = maxOf(width, height)
        if (longSide <= PHOTO_SHRINK_LONG_SIDE_PX || longSide <= 0) return width to height
        val ratio = PHOTO_SHRINK_LONG_SIDE_PX.toDouble() / longSide
        return maxOf(1, (width * ratio).toInt()) to maxOf(1, (height * ratio).toInt())
    }
}
