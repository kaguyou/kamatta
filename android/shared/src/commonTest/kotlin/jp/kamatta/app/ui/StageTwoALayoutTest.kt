package jp.kamatta.app.ui

import jp.kamatta.app.data.NotificationActor
import jp.kamatta.app.data.NotificationItem
import jp.kamatta.app.data.PostAuthor
import jp.kamatta.app.data.PostItem
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** 第 2 段 A(投稿・認証・設定・通報・通知)で画面から出した表示の決め方のテスト。 */
class StageTwoALayoutTest {
    // 2026-12-20T03:00:00Z = 日本時間 2026-12-20 12:00
    private val now = 1_797_735_600L

    // --- activity_restore.xml ---

    @Test
    fun 復元の説明は削除日を日本時間の月日で出す() {
        // UTC では 11/19 だが日本時間では 11/20
        assertEquals(
            "このGoogleアカウントは11月20日に削除されています。どちらで始めるか選んでください。",
            restoreIntroText("2026-11-19T16:00:00Z"),
        )
        // 削除日が無い・読めないときは日付を省く
        assertEquals("このGoogleアカウントは削除されています。どちらで始めるか選んでください。", restoreIntroText(null))
        assertEquals("このGoogleアカウントは削除されています。どちらで始めるか選んでください。", restoreIntroText("不明"))
    }

    @Test
    fun 復元の期限の札は日本時間の暦日で残りの日数を数える() {
        assertEquals("1月8日まで復元できます（あと19日）", restoreDeadlineLabel("2027-01-08T14:59:00Z", now))
        // 日本時間で翌日の 0:00 は「あと1日」
        assertEquals("12月21日まで復元できます（あと1日）", restoreDeadlineLabel("2026-12-20T15:00:00Z", now))
        // 期限が今日なら 0 日。過ぎていても負にしない
        assertEquals("12月20日まで復元できます（あと0日）", restoreDeadlineLabel("2026-12-20T14:00:00Z", now))
        assertEquals("12月19日まで復元できます（あと0日）", restoreDeadlineLabel("2026-12-19T00:00:00Z", now))
        // 期限が無い・読めないときは札を出さない
        assertNull(restoreDeadlineLabel(null, now))
        assertNull(restoreDeadlineLabel("不明", now))
    }

    @Test
    fun 復元の確定ボタンは選んだほうの文字にする() {
        assertEquals("復元して始める", restoreSubmitLabel(restore = true))
        assertEquals("1から始める", restoreSubmitLabel(restore = false))
    }

    // --- fragment_notifications.xml ---

    private fun notification(
        kind: Int,
        detail: String,
        actor: String? = "山田 花子",
        eventTitle: String? = null,
        preview: String? = null,
        reply: String? = null,
    ) = NotificationItem(
        notificationId = 1,
        notificationKind = kind,
        detail = detail,
        createdAt = "2026-12-20T02:50:00Z",
        actor = actor?.let { NotificationActor(userId = 2, displayName = it, userType = "student") },
        targetPostPreview = preview,
        replyBody = reply,
        eventTitle = eventTitle,
    )

    @Test
    fun いいね共有フォローは名前さんがでつなぐ() {
        val like = notificationText(notification(1, "あなたの投稿にいいねしました", preview = "中庭の紅葉がきれいでした。"))
        assertEquals(NotificationText("山田 花子", "さんが", "あなたの投稿にいいねしました", null), like)
        val follow = notificationText(notification(4, "あなたをフォローしました"))
        assertEquals("さんが", follow.joiner)
        assertEquals("あなたをフォローしました", follow.message)
    }

    @Test
    fun 返信の見出しは本文を含めず返信しましたにする() {
        val text = notificationText(notification(3, "コメント: 助かります。今から行きます。", reply = "助かります。今から行きます。"))
        assertEquals("あなたの投稿に返信しました", text.message)
        assertNull(text.quote)
    }

    @Test
    fun 中止の通知は理由を箱の2行目に出す() {
        // events.rs の中止: notification_preview(format!("「{}」は中止しました: ", 題), 理由)
        val text = notificationText(
            notification(10, "「おすすめの本トーク会」は中止しました: 会場の都合により開催できなくなりました。", actor = null, eventTitle = "おすすめの本トーク会"),
        )
        assertNull(text.actorName)
        assertEquals("参加中のイベントが中止になりました", text.message)
        assertEquals("理由：会場の都合により開催できなくなりました。", text.quote)
        // 理由が空なら 2 行目を出さない
        assertNull(notificationText(notification(10, "「会」は中止しました: ", actor = null, eventTitle = "会")).quote)
    }

    @Test
    fun 接頭と中身の形は中身が題や引用と同じなら箱に重ねて出さない() {
        // 中身がイベントの題と同じ → 題の箱だけ
        val join = notificationText(notification(6, "イベントに参加希望がありました: テニスサークル体験会", eventTitle = "テニスサークル体験会"))
        assertEquals("さん: ", join.joiner)
        assertEquals("イベントに参加希望がありました", join.message)
        assertNull(join.quote)
        // 中身が違う(質問の本文) → 題の下に出す
        val question = notificationText(
            notification(7, "イベントへの質問: 持ち物は必要ですか？", eventTitle = "学園祭 実行委員説明会"),
        )
        assertEquals("イベントへの質問", question.message)
        assertEquals("持ち物は必要ですか？", question.quote)
        // 新しい投稿: 中身は引用の箱(target_post_preview)と同じ
        val post = notificationText(notification(5, "新しい投稿: 学食のAランチ売り切れ間近です。", preview = "学食のAランチ売り切れ間近です。"))
        assertNull(post.quote)
        // 「: 」の無い本文はそのまま
        assertEquals("お知らせです", notificationText(notification(9, "お知らせです", actor = null)).message)
    }

    @Test
    fun 質問の本文が題で始まっても2行目を消さない() {
        // events.rs の質問: notification_preview("イベントへの質問: ", 本文)。題「テニス」に「テニスラケットは…」と質問された
        val text = notificationText(notification(7, "イベントへの質問: テニスラケットは借りられますか？", eventTitle = "テニス"))
        assertEquals("イベントへの質問", text.message)
        assertEquals("テニスラケットは借りられますか？", text.quote)
    }

    @Test
    fun 削除による中止の通知は本文の接頭を見出しに出す() {
        // events.rs の削除: notification_preview("イベントは削除(中止)されました: ", 題)
        val text = notificationText(
            notification(10, "イベントは削除(中止)されました: おすすめの本トーク会", eventTitle = "おすすめの本トーク会"),
        )
        assertEquals("山田 花子", text.actorName)
        assertEquals("イベントは削除(中止)されました", text.message)
        // 題は箱の 1 行目に出るので重ねない
        assertNull(text.quote)
        // 管理者が削除したとき(actor なし)・題が取れないときは中身(題)を箱に出す
        val byAdmin = notificationText(notification(10, "イベントは削除(中止)されました: おすすめの本トーク会", actor = null))
        assertNull(byAdmin.actorName)
        assertEquals("おすすめの本トーク会", byAdmin.quote)
    }

    @Test
    fun 主催者の退会による中止の通知は本文をそのまま見出しに出す() {
        // infra/pg_account_lifecycle.rs: format!("「{}」が主催者の退会により中止になりました", 題)
        val text = notificationText(
            notification(10, "「おすすめの本トーク会」が主催者の退会により中止になりました", eventTitle = "おすすめの本トーク会"),
        )
        assertEquals("「おすすめの本トーク会」が主催者の退会により中止になりました", text.message)
        assertNull(text.quote)
    }

    // --- activity_restore.xml の戻る ---

    @Test
    fun 復元の画面のキャンセルと戻るは送っている間は何もしない() {
        var dismissed = 0
        cancelRestoreChoice(isLoading = false) { dismissed++ }
        assertEquals(1, dismissed)
        cancelRestoreChoice(isLoading = true) { dismissed++ }
        assertEquals(1, dismissed)
    }

    // --- fragment_settings_off.xml ---

    @Test
    fun 全体がオフの間は種類ごとのスイッチをオフに見せる() {
        assertTrue(kindSwitchChecked(notifyOn = true, kindEnabled = true))
        assertFalse(kindSwitchChecked(notifyOn = true, kindEnabled = false))
        // 保存している設定がオンでも、全体がオフならオフの見た目
        assertFalse(kindSwitchChecked(notifyOn = false, kindEnabled = true))
        assertFalse(kindSwitchChecked(notifyOn = false, kindEnabled = false))
    }

    // --- fragment_post_detail.xml(コメントのカード)・fragment_timeline.xml ---

    private fun post(
        userType: String = "student",
        visibility: String = "whole_campus",
        isEdited: Boolean = false,
    ) = PostItem(
        postId = 1,
        author = PostAuthor(userId = 2, displayName = "佐藤 健", userType = userType, departmentName = "AIシステム科", grade = 2),
        body = "助かります。",
        visibility = visibility,
        postedAt = "2026-12-20T02:52:00Z",
        isEdited = isEdited,
    )

    @Test
    fun 名前の下の行は所属と学科限定と編集済みをつなぐ() {
        assertEquals("AIシステム科 2年", postSubtitle(post()))
        assertEquals("AIシステム科 2年 · 学科限定 · 編集済み", postSubtitle(post(visibility = "selected_departments", isEdited = true)))
        // 教職員は名前の横のバッジで出すので、所属の「教職員」は重ねない
        assertEquals("", postSubtitle(post(userType = "staff")))
        assertEquals("編集済み", postSubtitle(post(userType = "staff", isEdited = true)))
    }

    // --- fragment_post_new_d.xml / _e.xml ---

    @Test
    fun 写真と動画のボタンは数と押せるかを出す() {
        assertEquals(ComposerMediaPickers("写真 0/4", true, "動画 0/1", true), composerMediaPickers(0, hasPhotos = false, hasVideo = false))
        // 写真があれば動画は選べない。4 枚で写真も止める
        assertEquals(ComposerMediaPickers("写真 2/4", true, "動画 0/1", false), composerMediaPickers(2, hasPhotos = true, hasVideo = false))
        assertEquals(ComposerMediaPickers("写真 4/4", false, "動画 0/1", false), composerMediaPickers(4, hasPhotos = true, hasVideo = false))
        // 動画があれば写真は選べない。動画は選び直せる(第 1 段までと同じ)
        assertEquals(ComposerMediaPickers("写真 0/4", false, "動画 1/1", true), composerMediaPickers(1, hasPhotos = false, hasVideo = true))
    }
}
