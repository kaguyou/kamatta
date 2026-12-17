package jp.kamatta.app.util

/**
 * 文字数を backend と同じくコードポイントで数える(Rust の `chars().count()` と同じ)。
 * Kotlin の `String.length` は UTF-16 の単位なので、絵文字などのサロゲートペアを 2 文字と数えてしまう。
 */
fun String.codePointLength(): Int {
    var count = 0
    var i = 0
    while (i < length) {
        val pair = this[i].isHighSurrogate() && i + 1 < length && this[i + 1].isLowSurrogate()
        i += if (pair) 2 else 1
        count++
    }
    return count
}
