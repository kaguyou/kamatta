# 管理 Web とデザインの対応表

デザインツールの Page 3「管理者」から書き出した `P2-Admin-*.dc.html`(1280×800)と、管理 Web(`admin-web/`)の画面・状態の対応。
デザインのファイルはリポジトリの外にある(写しは `docs/references/` に入れない)。見た目の決まりは ADR-0108。

- 合わせた: 構造・文言・色・大きさ・角丸・アイコン・状態をデザインどおりにした(データが違うだけ)
- 一部: 合わせたが、下の「違うところ」に書いた理由でデザインと違うところがある

| デザイン | 画面(sd)・ハッシュ | 状態 | 結果 | 違うところ(Issue) |
|---|---|---|---|---|
| P2-Admin-Login | sd24 `AdminLoginPage`(ログイン前) | 初期表示 | 一部 | ボタンはデザインの白いボタンでなく、Google の公式ボタン(GIS の `renderButton`、outline・large・「Google でログイン」・幅 376px)をそのまま出す。Google のブランドの決まり(見える公式ボタンを押させる)と、キーボードの焦点が見えること・押せない帯が無いことのため(ADR-0108 の追記)。高さは公式の 40px(デザインは 52px)。GIS を読み込めないときは「Google ログインを読み込めませんでした。…」を出す。開発用ログインのカードは `import.meta.env.DEV` のときだけ下に出る(本番ビルドには出ない) |
| (書き出し無し: Main「通報対象閲覧」) | sd25 `ReportsPage` `#/reports` | 一覧 | 一部 | デザインのファイルが書き出されていない。共通の部品(統計のカード・タブ・表・バッジ)で組んだ(#151) |
| P2-Admin-Report-Detail | sd26 `ReportDetailPage` `#/reports/{id}` | 未対応の投稿の通報 | 合わせた | 停止理由はデザインに無いので、「アカウントを停止」で停止申請と同じ形のダイアログを開く |
| P2-Admin-Search | sd27 `AdminSearchPage` `#/search` | ユーザー検索の結果 | 一部 | 「アカウント」列はメールアドレス(デザインの「user_14」に当たる値が無い) |
| P2-Admin-Timeline | sd28 `AdminTimelinePage` `#/timeline` | 一覧 | 合わせた | ページ送りの行は 2 ページ以上のときだけ出る(デザインは 1 ページ分) |
| P2-Admin-Logs | sd29 `LogsPage` `#/logs` | ユーザーログ | 合わせた | 「対象」は backend が操作内容から読み取った種類と ID を「投稿 #1042」の形で出す。操作の詳しい内容はデザインに無いが、対象の下に薄い字で出す(title だけだとキーボード・タッチ・読み上げで読めない。セルの title にも残す)。「ユーザー」はデザインの「佐藤 健（user_14）」に当たる値が無いので「名前（メールアドレス）」、名前が無いときはメールアドレスだけ。2 行目に薄い字で「ID 21」。件数とページ送りは #149 |
| P2-Admin-Logs-Admin | sd29 `LogsPage` `#/logs` | 管理者ログ | 合わせた | 「対象」は「権限申請 #1」の形。操作の詳しい内容は対象の下に薄い字で出す(セルの title にも残す) |
| P2-Admin-List | sd30 `AdminListPage` `#/admins` | 一覧 | 一部 | 「権限」列は出さない(ADR-0049、#151) |
| P2-Admin-List-Suspend | sd30 `AdminListPage` | 停止申請のダイアログ | 合わせた | — |
| P2-Admin-Add | sd31 `AdminAddPage` `#/admins/new` | 入力 | 一部 | 「権限」の選択は出さない(ADR-0049、#151)。文字数の数え(「0 / 100 文字」)を残した |
| P2-Admin-Add-Done | sd31 `AdminAddPage` | 申請の後 | 一部 | 帯の文言から権限(「・閲覧のみ」)を外した(ADR-0049、#151) |
| P2-Admin-Suspended | sd32 `SuspendedUsersPage` `#/suspended-users` | 一覧 | 一部 | 「アカウント」列は名前とメールアドレス |
| P2-Admin-Requests | sd33 `PermissionRequestsPage` `#/permission-requests` | 他の管理者の申請 | 一部 | 「対象操作」の 2 行目に対象(名前とメールアドレス)を足した |
| P2-Admin-Profile | sd34 `AdminProfilePage` `#/profile` | 表示 | 一部 | 名前の下の「全権限」は出さない(ADR-0049、#151) |
| P2-Admin-Logout-Confirm | sd34 サイドナビの「ログアウト」(`LogoutDialog`) | 確認ダイアログ | 合わせた | どの画面からでも開ける(デザインはプロフィールの上) |
| P2-Admin-Profile-Edit | sd35 `AdminProfileEditPage` `#/profile/edit` | 新しい画像を選んだ後 | 合わせた | — |
| P2-Admin-Events | sd36 `AdminEventsPage` `#/events` | 一覧 | 合わせた | 「詳細」はダイアログ(デザインに詳細の画面が無い)。削除の確認はブラウザの確認ダイアログ(デザインに確認の形が無い)。検索欄の虫眼鏡は押せるボタン(「検索」、Enter と同じく絞り込む) |
| P2-Admin-Map | sd37 `FacilitiesPage` `#/facilities` | 建物を選んだ・屋外を選んだ | 一部 | 建物の箱は `buildings.map_position` の位置に置く(地図の画像は #152)。最初はどこも選ばない。混雑のカードの件数は「直近15分の投稿」(集計の幅が 15 分) |
| P2-Admin-Calendar | sd38 `AdminEventCalendarPage` `#/events/calendar` | 月と選んだ日 | 合わせた | マスの線はデザインの CSS の値(1px `#E3E6EF`)。デザインの描画で太く見えるのはボタンの既定の枠が残っているため。中止で通報もあるイベントは、中止の形(「中止」の印と取り消し線)に通報ありの赤を重ね、マスの名前に「（中止）（通報あり）」を入れる(デザインに無い組み合わせ) |

## デザインに無い画面・状態
- sd25 通報対象閲覧(デザインは canvas.json に名前だけあり、ファイルが無い。#151)
- 各画面の読み込み中・エラー・空の一覧、イベントの詳細ダイアログ、検索の詳細ダイアログ、管理者の詳細ダイアログ、通報詳細のアカウント停止のダイアログ

## 管理 Web に無いデザイン
- 無い(デザイン 18 枚すべてに対応する画面か状態がある)
