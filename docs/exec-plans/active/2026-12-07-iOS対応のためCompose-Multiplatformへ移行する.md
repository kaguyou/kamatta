# 計画: iOS 対応のため Compose Multiplatform へ移行する

- 日付: 2026-12-07
- 関係する ADR / 仕様: ADR-0032(ADR-0006 を置き換え)、ADR-0057、ADR-0003、ADR-0013、ADR-0016、Issue #59
- 見積り: 1 日(土台まで)。画面の移植は別計画に分割する

## 目的(1 行)
`android/` を KMP + Compose Multiplatform の構成にして、Android と iOS で同じ画面コードを動かせる土台を作る。

## 完了条件(チェックできる形で)
- [x] 共有モジュール(`commonMain`)に API クライアント(Ktor)とモデルがあり、Android と iOS の両方から使える(iOS 側は #143 の ios ワークフローで、iosSimulatorArm64 のリンクと xcodebuild が通った)
- [ ] 共有の Compose 画面で API 生存確認(今の `MainActivity` 相当)が Android で動く
- [ ] iOS ターゲットが Mac 上でビルドでき、同じ画面が出る(要確認: Mac を使える人。配布方法は下の「要確認」)
- [x] 検査が全部通る: `make check`(Android SDK ありの手元で、android の lint・テストまで)
- [x] 文書更新: AGENTS.md / ARCHITECTURE.md / android/AGENTS.md / README.md の「移行する。今は Android だけ」を「移行済み」に書き換える

## やらないこと(範囲外)
- 利用者向け 23 画面の移植(別計画。1 画面ずつ sdNN に沿って)
- Google ログイン・プッシュ通知・画像アップロードの OS 別実装(別計画)
- backend の変更

## 手順
1. `android/` のフォルダ構成を決める(`shared/` に commonMain / androidMain / iosMain、`androidApp/`、`iosApp/`)
2. `gradle/libs.versions.toml` と Gradle を KMP + Compose Multiplatform に切り替える
3. `data/` の API 層を `commonMain` へ移す(Ktor のエンジンは OS 別)
4. 画面を `commonMain` の Compose に置き、Android の `MainActivity` と iOS の `ViewController` から呼ぶ
5. `scripts/check-deps.sh` と Makefile(`lint-android` `test-android`)を新構成に合わせる
6. iOS ビルドの検査方法を決める(macOS ランナーを足すか、対象外と決めて ADR に書く)
7. 文書を更新する

## 検証方法
`make check` が通ること。Android エミュレータで生存確認画面が出ること。Mac 上で iOS シミュレータでも同じ画面が出ること。

## 要確認
- Mac / Xcode を使える人はいるか(iOS ビルドに必須)
- **iOS アプリの配布方法が未定**(Issue #59 で「App Store には公開しない」と決まった)。
  無料の Apple ID では実機に入れられるのは自分の端末のみで、署名は 7 日で切れる。
  TestFlight・Ad Hoc 配布も有料の Apple Developer Program が要る。
  学生の iPhone へ配る手段が無い場合、Compose Multiplatform で iOS を作っても利用者に届かない。
  配布方法が決まるまで、手順 3 以降(iOS ターゲットの実装)には進まず、決まったら ADR を足す
- **2026-12-17 判断更新(ADR-0057)**: オーナーの判断により、iOS の配布方法が決まる前に iOS ターゲットと共有 UI の実装へ進む。配布方法は未決定のまま(Issue #59 は閉じている。【検討】#150 で決める)。iOS ビルドは GitHub Actions の macOS ランナー(`.github/workflows/ios.yml`)で検査する

## 振り返り(完了時に書く)
- 見積りとの差: 土台までで 1 日の見積りどおり(実装は agy、レビュー・検証は Claude)
- 手順 5 のうち `scripts/check-deps.sh` は変えていない。backend/src の 4 層だけを見る検査で、android の構成には関係しないため
- 確かめたこと: `make check`、`./gradlew :androidApp:assembleDebug`。iOS は Linux ではビルドできないので、#143 の CI(ios.yml、macOS ランナー)で確かめた(4 分 12 秒で通過)
- 残したこと(この計画を active/ に残す理由):
  - Android エミュレータでの表示(手元の環境ではエミュレータが起動中に落ちた。Android Studio か実機で `make run-android` を見る)と、iOS シミュレータでの表示(Mac 上で)→ #153
  - iOS の配布方法 →【検討】#150
  - iOS から呼ぶ API の URL が `http://localhost:8080` に固定(`iosMain/MainViewController.kt`。Android の `-PkamattaApiUrl` にあたる差し替え口が要る。実機ではつながらない)→ #152
  - 平文 HTTP(Android の `usesCleartextTraffic`、iOS の `NSAllowsLocalNetworking`)を公開前に外す → #152
