# ADR-0061: アプリの自動ログイントークンは OS 固有の暗号化領域に expect/actual で保存する

- 状態: 採用
- 日付: 2026-12-17
- 関係する計画: docs/exec-plans/completed/2026-12-17-利用者のアカウント(sd02・sd23・アプリのログイン).md

## 背景
自動ログイントークンは 30 日間有効な Bearer 資格情報(ADR-0010・ADR-0042)であり、端末の平文ストレージ(素の SharedPreferences や UserDefaults)に置くのは避けたい。
一方、スマホアプリは Compose Multiplatform で Android / iOS を共有している(ADR-0032・ADR-0057)。Android 向けの `androidx.security:security-crypto` は非推奨化が進んでおり、KMP 向けサードパーティ製ラッパーは依存と版追従のコストが増える。

## 決めたこと
- 共有コード(`android/shared/src/commonMain`)には `TokenStorage` インターフェースと `expect fun createTokenStorage(context: PlatformContext)` だけを置く
- Android(`androidMain`): Android Keystore の AES-256-GCM 鍵でトークンを暗号化し、`MODE_PRIVATE` の `SharedPreferences` に `iv:ciphertext` として保存する(`minSdk = 24` で追加ライブラリ不要)
- iOS(`iosMain`): `platform.Security` の Keychain API(`SecItemAdd` / `SecItemCopyMatching` / `SecItemDelete`、`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`)に保存する
- 復号に失敗した壊れた値は即座に破棄し、未ログイン(`null`)として扱う

## 検討した選択肢
| 選択肢 | 利点 | 欠点 |
|---|---|---|
| OS 標準の暗号化 API を expect/actual で直接呼ぶ(採用) | 追加依存ゼロ、非推奨 API なし、Android/iOS 双方でハードウェア保護された保存ができる | プラットフォーム別の実装を数十行ずつ書く必要がある |
| `androidx.security:security-crypto` + Keychain | Android のコードが短い | `security-crypto` が非推奨で AGP/SDK 更新時の警告・維持コストがある |
| サードパーティ KMP ライブラリ(`multiplatform-settings` 等) | 呼び出しが統一される | Kotlin 2.4.21 への追従待ちや暗号化拡張の追加依存が増える |

## 結果・影響
- 良くなること: 外部ライブラリを増やさず、Android / iOS ともに OS 標準の安全な保存領域に自動ログイントークンを格納できる。テストでは `TokenStorage` をインメモリ偽物に差し替えて単体テストできる
- 引き受けること: iOS の Keychain 呼び出しは Linux ではコンパイルできないため、macOS CI(`.github/workflows/ios.yml`)で検証する
- 変わるファイル・文書: `android/shared/src/{commonMain,androidMain,iosMain}/kotlin/jp/kamatta/app/platform/PlatformBridge*.kt`、`android/AGENTS.md`
