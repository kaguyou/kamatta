package jp.kamatta.app.util

/**
 * サーバーから返るメディア閲覧 URL を、画像ローダー(Coil 3)が取得できる絶対 URL に解決する(ADR-0069・ADR-0095)。
 * - 開発用ローカルストレージ(`LocalDiskMediaStorage`)は `/dev/media/files/{token}` の相対パスを返すため、`apiBaseUrl` と結合する。
 * - 本番 Supabase Storage は `https://...` の絶対 URL を返すため、そのまま返す。
 * - 空文字・空白のみ・http(s) 以外のスキーム(`javascript:` 等)やプロトコル相対 URL(`//...`)は `null` を返す。
 */
fun resolveMediaUrl(apiBaseUrl: String, rawUrl: String?): String? {
    val trimmed = rawUrl?.trim()?.takeIf { it.isNotEmpty() } ?: return null
    val lower = trimmed.lowercase()
    if (lower.startsWith("http://") || lower.startsWith("https://")) {
        return trimmed
    }
    if (trimmed.startsWith("//") || hasUriScheme(trimmed)) {
        return null
    }
    val base = apiBaseUrl.trim().trimEnd('/')
    if (base.isEmpty()) {
        return trimmed
    }
    return if (trimmed.startsWith("/")) {
        "$base$trimmed"
    } else {
        "$base/$trimmed"
    }
}

private fun hasUriScheme(value: String): Boolean {
    val colon = value.indexOf(':')
    if (colon <= 0) return false
    val slash = value.indexOf('/')
    if (slash in 0 until colon) return false
    if (!value[0].isLetter()) return false
    for (i in 1 until colon) {
        val c = value[i]
        if (!c.isLetterOrDigit() && c != '+' && c != '-' && c != '.') return false
    }
    return true
}
