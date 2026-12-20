package jp.kamatta.app.util

/**
 * サーバーから返るメディア閲覧 URL を、画像ローダー(Coil 3)が取得できる絶対 URL に解決する(ADR-0069・ADR-0095)。
 * - 開発用ローカルストレージ(`LocalDiskMediaStorage`)は `/dev/media/files/{token}` の相対パスを返すため、`apiBaseUrl` と結合する。
 * - 本番 Supabase Storage は `https://...` の絶対 URL を返すため、そのまま返す。
 * - 空文字・空白のみ・http(s) 以外のスキーム(`javascript:` 等)やプロトコル相対 URL(`//...`)は `null` を返す。
 */
fun resolveMediaUrl(apiBaseUrl: String, rawUrl: String?): String? {
    val trimmed = rawUrl?.trim()?.takeIf { it.isNotEmpty() } ?: return null
    if (isHttpUrl(trimmed)) {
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

/**
 * Coil 3 の `memoryCacheKey` に渡すキャッシュキーを返す(ADR-0095)。
 * - 本番 Supabase Storage などの絶対 URL(`http://`・`https://`)は署名トークンのクエリ(`?token=...`)が応答ごとに変わるため、
 *   クエリ(`?` 以降)とフラグメント(`#` 以降)を外した URL をキーにして、画面更新後も同一画像のメモリキャッシュを再利用する。
 * - 開発用ローカルストレージが返す相対 URL(`/dev/media/files/{token}` など)は解決後の URL をそのままキーにする。
 * - 無効な URL や空文字は `null` を返す。
 */
fun mediaMemoryCacheKey(apiBaseUrl: String, rawUrl: String?): String? {
    val resolved = resolveMediaUrl(apiBaseUrl, rawUrl) ?: return null
    val trimmed = rawUrl?.trim() ?: return null
    return if (isHttpUrl(trimmed)) {
        resolved.substringBefore('?').substringBefore('#')
    } else {
        resolved
    }
}

private fun isHttpUrl(value: String): Boolean {
    val lower = value.lowercase()
    return lower.startsWith("http://") || lower.startsWith("https://")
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
