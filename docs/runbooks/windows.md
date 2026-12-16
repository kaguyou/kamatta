# Windows で動かす

Windows の PC でこのリポジトリを動かす準備。手順や道具が変わったら書き換える。

> **まだ実機の Windows では確かめていない。** Linux で Windows をまねて試しただけで、Git Bash での `make check` 全体も未確認。`make gen-seqdiag` は `python3` のまま。
> この手順で `make lint-repo` が通ったらこの注意を消し、通らなければ手順を直す。

`make check` は bash と make を前提にしている。CI は Ubuntu で同じ `make check` を回す(`.github/workflows/check.yml`)。

**コードを直すとき: WSL2 を使う(おすすめ)。** CI と同じ Ubuntu なので、README の「はじめかた」がそのまま動く。
```powershell
wsl --install -d Ubuntu      # PowerShell(管理者)で 1 回。再起動が要る
```
```bash
# ここから Ubuntu の中。リポジトリは /mnt/c ではなく Ubuntu 側(~/)に clone する(遅さと改行の事故を避ける)
sudo apt update && sudo apt install -y make build-essential python3-yaml shellcheck
# Rust(rustup)、Node 22、DB 用の Docker を入れたら
make setup && make db-up && make check
```

**文書だけ直すとき: Git Bash のままでよい。** make と Python を入れれば、文書に関係する検査は回せる。
```powershell
winget install ezwinports.make        # make
winget install Python.Python.3.13     # Python。入れたら Git Bash を開き直す
```
```bash
python -m pip install pyyaml          # YAML の検査に使う
make lint-repo                        # 文書だけの変更なら、これが通れば PR を出してよい。残りは CI が回す
```
- Windows の `python3` は、ストアを開くだけの入れ物のことがある。検査スクリプトは `python3` → `python` → `py -3` の順に、動くものを探す(`scripts/find-python.sh`)
- 道具が足りないときは、何を入れればよいかを言って失敗する。「JSON として読めない」と出たら、本当にファイルが壊れている
- shellcheck・PlantUML・コンテナの道具(docker / podman)だけは、無くても手元では「スキップ」と言って飛ばす(CI は必ず入れて回し、無ければ落とす)。
  シェルのスクリプトを直すときは shellcheck を入れておくと、CI で初めて指摘されずに済む
- 「`\r`: command not found」のような改行のエラーが出たら、この手順が入る前に clone した作業コピーの改行が CRLF のまま残っている。変更を push してから clone し直す(`.gitattributes` は取り出し済みのファイルを直さない)
- Git Bash で `make check` 全体(Rust・Node・Android・DB)を回すことは確かめていない。コードを直すときは WSL2 を使う
