# 実行計画(exec-plans)

1 作業単位 = 1 ファイル。`active/` に作り、終わったら `completed/` へ **移動**(削除しない)。

## ファイル名
`active/YYYY-MM-DD-<題名>.md`

## テンプレ
```markdown
# 計画: <題名>

- 日付: YYYY-MM-DD
- 関係する ADR / 仕様: 
- 見積り: (半日 / 1 日)。超えそうなら分割する

## 目的(1 行)

## 完了条件(チェックできる形で)
- [ ] 
- [ ] 検査が全部通る: `make check`
- [ ] 文書更新: AGENTS.md / ARCHITECTURE.md / generated

## やらないこと(範囲外)
- 

## 手順
1. 
2. 

## 検証方法
どう動かして何を見れば完了と言えるか。

## 振り返り(完了時に書く)
- 見積りとの差:
- 残した負債: → tech-debt-tracker.md に転記
```
