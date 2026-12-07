# 学内SNSアプリ レイアウトXML（Android）

キャンバス Page 2 のユーザー画面 57 枚を、Android のレイアウトXMLにしたものです。
`app/src/main/res/` をそのままプロジェクトの同じ場所に重ねて使えます。

## 中身

| フォルダ | 内容 |
|---|---|
| `layout/` | 画面ごとのレイアウト 57 ファイル（対応は `画面一覧.md`） |
| `drawable/` | 角丸・枠線の背景（shape / layer-list）と、アイコン（vector） |
| `drawable-nodpi/` | サンプル画像 `sample_photo.jpg` |
| `values/colors.xml` | 色（primary＝#F5B800 など、デザインの色をそのまま） |
| `values/dimens.xml` | 文字サイズ（text_12 = 12sp など） |
| `values/strings.xml` | 画面の文言すべて（画面ごとに `<!-- 画面名 -->` で区切り） |
| `values/styles.xml` | アプリのテーマ `Theme.CampusSns` |
| `menu/menu_bottom_nav.xml` | 下のメニュー（タイムライン／イベント／マップ／検索／DM） |
| `color/bottom_nav_item.xml` | 下のメニューの選択中・非選択の色 |

## 使うときに必要なもの

- `build.gradle`（app）の dependencies に追加:
  ```
  implementation "com.google.android.material:material:1.12.0"
  implementation "androidx.core:core-ktx:1.13.1"
  implementation "com.google.android.flexbox:flexbox:3.0.0"   // 折り返すチップの行で使用
  ```
- `minSdk` は 23 以上（ボタンの押した感じ `android:foreground` を使うため）
- `AndroidManifest.xml` の application か activity に `android:theme="@style/Theme.CampusSns"`
- 画面は Activity / Fragment から `setContentView(R.layout.activity_login)` や
  `inflater.inflate(R.layout.fragment_timeline, container, false)` で読み込みます

## コードで補う必要があるところ

XMLだけでは表せないものは、レイアウトの中に `<!-- -->` のコメントで書いてあります。

- **下のメニューの選択中のタブ**: `bottomNav.selectedItemId = R.id.nav_events` など
- **DM の未読の丸**: `bottomNav.getOrCreateBadge(R.id.nav_dm)`
- **取り消し線**（中止したイベント）: `textView.paintFlags = textView.paintFlags or Paint.STRIKE_THRU_TEXT_FLAG`
- **ボタン・タブ・チップの「選択中」**: コメントの「選択中／未選択」を見て、タップ時に背景と文字色を切り替える
- **プルダウン**（クラス・建物・階など）: いまは見た目だけの TextView。実装では Spinner か ExposedDropdownMenu に置き換える
- **角丸の画像**: ShapeableImageView か `clipToOutline` で角を丸める

## 作り方についての注意

- 一覧（タイムラインの投稿、通知、カレンダーの予定など）は、デザインと同じ内容を
  そのまま並べた**静的なXML**です。実装では RecyclerView ＋ 1件分のレイアウト（item_xxx.xml）に分けてください。
- メニュー・ダイアログ・ボトムシート・FAB など、デザインで重ねて表示しているものは、
  一番外の FrameLayout の上に重ねて置いています。実装では PopupMenu / Dialog / BottomSheetDialog に置き換えるのが普通です。
- 週表示カレンダーの予定ブロックは、時刻に合わせた位置（余白の数値）で置いています。
- IDは `btn1`・`et1`・`sw1` のような連番です。実装に合わせて分かりやすい名前に変えてください。
- 文字の大きさは 1px＝1dp／1sp で写しています（デザインの幅 390px ＝ 390dp）。
- フォント（Noto Sans JP）は入れていません。使う場合は res/font にダウンロードフォントを追加してテーマで指定してください。
- このXMLは Android Studio でのビルドは試していません（XMLとして正しいこと・参照する色や文言がすべて存在することは確認済み）。
