package jp.kamatta.app.platform

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

class MediaLimitsTest {
    private fun media(size: Long, isVideo: Boolean) = PickedMedia(
        bytes = ByteArray(size.toInt()),
        contentType = if (isVideo) "video/mp4" else "image/jpeg",
        fileName = if (isVideo) "v.mp4" else "p.jpg",
        isVideo = isVideo,
    )

    @Test
    fun 写真は2MBちょうどまで通し1バイト超えたら断る() {
        assertNull(MediaLimits.violation(media(MediaLimits.MAX_PHOTO_BYTES, isVideo = false)))
        assertNotNull(MediaLimits.violation(media(MediaLimits.MAX_PHOTO_BYTES + 1, isVideo = false)))
    }

    @Test
    fun 動画は10MBと15秒ちょうどまで通し超えたら断る() {
        val ok = media(MediaLimits.MAX_VIDEO_BYTES, isVideo = true)
        assertNull(MediaLimits.violation(ok, videoMillis = MediaLimits.MAX_VIDEO_MILLIS))
        assertNotNull(MediaLimits.violation(ok, videoMillis = MediaLimits.MAX_VIDEO_MILLIS + 1))
        assertNotNull(MediaLimits.violation(media(MediaLimits.MAX_VIDEO_BYTES + 1, isVideo = true)))
        // 長さが分からないときは、大きさだけを見る
        assertNull(MediaLimits.violation(ok, videoMillis = null))
    }

    @Test
    fun 長い辺が1080を超える写真だけ縦横の比を保って縮める() {
        assertEquals(1080 to 810, MediaLimits.scaledSize(4000, 3000))
        assertEquals(810 to 1080, MediaLimits.scaledSize(3000, 4000))
        assertEquals(800 to 600, MediaLimits.scaledSize(800, 600))
        assertEquals(1080 to 1080, MediaLimits.scaledSize(1080, 1080))
    }
}
