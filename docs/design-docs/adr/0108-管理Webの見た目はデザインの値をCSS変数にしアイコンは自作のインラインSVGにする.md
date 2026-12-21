# ADR-0108: 管理 Web の見た目はデザインの値を CSS 変数にし、アイコンは自作のインライン SVG にする

- 状態: 採用
- 日付: 2026-12-21
- 関係する計画: 2026-12-20-管理Webをデザインに合わせる

## 背景
管理 Web(`admin-web/`)の見た目は、画面ごとに書いた素の CSS で、デザイン(デザインツールの Page 3「管理者」から書き出した `P2-Admin-*.dc.html` 18 枚)と色・大きさ・角丸・部品の形が合っていなかった。
デザインは 1 枚ごとに同じ `<style>`(色 `#3B4FD8`・背景 `#F6F7FB`・線 `#E3E6EF`、ボタン `.btn` 48px 角丸 12px、カード角丸 16px など)を持ち、アイコンは SVG を直書きしている。
UI ライブラリや CSS の仕組み(Tailwind・CSS Modules・アイコンのライブラリ)を足すには ADR が要る(`admin-web/AGENTS.md`「依存」)。

## 決めたこと
- デザインの `<style>` の値を `admin-web/src/index.css` に 1 か所で写す。色は CSS 変数(`--primary`・`--bg`・`--line`・`--ink`・`--sub`・`--field`・`--danger-bg`・`--ok-ink` など)にし、部品はデザインと同じクラス名(`.btn`・`.btn.s`・`.btn.m`・`.btn.d`・`.in`・`.card`・`.pl.*`・`.tb`・`.chips`・`.ov`/`.dl`・`.done`・`.err` など)にする。見比べるときに、デザインのクラス名で探せるようにするため
- デザインに無い部品(読み込み中・空の表・エラーの帯)は、同じ変数と既存のクラスの組み合わせで作り、新しい色を足さない
- フォントは Noto Sans JP(400・700)を Google Fonts から読む(デザインと同じ)
- アイコンはデザインの SVG の `path` を写した React 部品にして `admin-web/src/components/icons.tsx` に置く。アイコンのライブラリは入れない
- 繰り返し使う形(ダイアログ・完了とエラーの帯・項目名と値の行・ログアウトの確認・イベントの状態のバッジと詳細)は `admin-web/src/components/` の部品にする
- 日時の書き方(「今日 09:30」「10分前」「11/12 (木) 16:30」など、日本時間)は `admin-web/src/utils/dateFormat.ts` にまとめ、単体テストで決める
- Google ログインは、デザインのボタンを描き、その上に Google の公式ボタン(GIS の `renderButton`)を同じ大きさで透明に重ねて押させる

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| デザインの値を 1 つの CSS に CSS 変数とクラスで写す(採用) | 依存が増えない。デザインの `<style>` とクラス名で 1 対 1 に見比べられる | クラス名が全体で 1 つの名前空間になる(画面ごとの名前の衝突は手で避ける) |
| Tailwind CSS | 値をユーティリティで書ける | 依存とビルド設定が増え、デザインのクラス名と対応しなくなる |
| CSS Modules(画面ごとの CSS) | 名前が衝突しない | 同じ部品の値が画面ごとに散り、デザインの共通の `<style>` と形が違う |
| アイコンのライブラリ(lucide など) | 種類が多い | デザインのアイコンと線の太さ・形が一致しない。依存が増える |
| Google の公式ボタンをそのまま出す | 実装が少ない | 見た目(大きさ・文言・枠)がデザインと違う |

## 結果・影響
- 良くなること: 全画面の色・大きさ・角丸・部品の形がデザインと揃う。デザインの値が変わったら `index.css` の変数とクラスを直せば全画面に効く
- 悪くなること: クラス名が全体で共有になるので、新しいクラスを足すときに既存の名前と衝突しないか確かめる必要がある(デザインの `.nw` は「変更後」の印だが、管理 Web では折り返さない列に使っているので、印は `.newb` にした)
- 変わるファイル・文書: `admin-web/index.html`、`admin-web/src/index.css`、`admin-web/src/components/icons.tsx`、`admin-web/src/components/Dialog.tsx`、`admin-web/src/components/Banner.tsx`、`admin-web/src/components/KeyValue.tsx`、`admin-web/src/components/LogoutDialog.tsx`、`admin-web/src/components/EventParts.tsx`、`admin-web/src/utils/dateFormat.ts`、`admin-web/AGENTS.md`、`docs/design-docs/admin-web-design-map.md`、`docs/design-docs/index.md`

## 追記(2026-12-21 レビュー対応): Google ログインは公式ボタンをそのまま見せる
- 変えたこと: 「決めたこと」の最後の項目(デザインのボタンの上に公式ボタンを透明に重ねる)をやめ、Google の公式ボタン(GIS の `renderButton`。`theme: "outline"`・`size: "large"`・`text: "signin_with"`・`locale: "ja"`・幅 376px)をデザインのカードの中のボタンの場所にそのまま出す。デザインの白いボタン(G のロゴと「Googleでログイン」)は描かない。上の「検討した選択肢」の「Google の公式ボタンをそのまま出す」を採る
- 理由:
  - Google のブランドの決まり(Sign in with Google branding guidelines)は、公式ボタンか決まりどおりに描いたボタンを、見える形で押させることを求める。見えないボタンを押させる形はこれに沿わない
  - アクセシビリティ: 透明の公式ボタンにキーボードの焦点が来ても焦点の枠が見えず、見えているボタンは `tabIndex=-1`・`aria-hidden` で操作できなかった。見えているボタン(52px)と公式ボタン(40px)の高さが違い、上下 6px は押しても何も起きなかった
  - GIS のスクリプトが読み込めないとき(広告ブロック・通信の失敗)、見えているボタンを押しても何も起きず、理由も出なかった
- 読み込めないときの扱い: スクリプトの `error`、読み込んだのに `window.google.accounts.id` が無いとき、10 秒たっても使えないときは、「Google ログインを読み込めませんでした。通信や拡張機能の設定を確かめて、再読み込みしてください。」を `role="alert"` で出す。失敗したスクリプトのタグは外し、次にこの画面を開いたときに読み込み直す
- 見た目の違い: ボタンの高さはデザインの 52px でなく公式の 40px、文言とロゴの形は Google が描くもの。対応表(`docs/design-docs/admin-web-design-map.md`)の P2-Admin-Login を「一部」にした
- 変わるファイル: `admin-web/src/pages/AdminLoginPage.tsx`・`admin-web/src/pages/AdminLoginPage.test.tsx`・`admin-web/src/index.css`(`.gbtn`・`.gis-overlay` をやめて `.gis-btn`)・`admin-web/src/components/icons.tsx`(使わなくなった `GoogleIcon` を消す)・`docs/design-docs/admin-web-design-map.md`
