"""シーケンス図 PDF(1 ページ = 1 図)を、人と AI が読める markdown に変換する。

使い方: python3 -P scripts/seqdiag/to_markdown.py <PDF> <出力ディレクトリ>
  (-I ではなく -P。pymupdf が user site に入っているため)
出力: <出力ディレクトリ>/sdNN-<題名>.md と index.md。既存ファイルは上書きする。

各ファイルの先頭に Mermaid の図(GitHub で図として表示される)、その下にテキストの流れを置く。
テキストの書式(1 行 1 メッセージ。断片はインデントで入れ子を表す):
  N. 送り手 → 受け手: ラベル           同期呼び出し
  N. 送り手 ⇢ 受け手: ラベル           非同期
  N. 対象 ↺ ラベル                     自己呼び出し
     送り手 ⇠ 受け手: 戻り値            戻り(番号なし)
  [alt] ガード / [else] ガード / [opt] / [loop] / ref 参照先
"""

import re
import sys
from pathlib import Path

import pymupdf

sys.path.insert(0, str(Path(__file__).resolve().parent))
import parse  # noqa: E402

ARROW = {"sync": "→", "async": "⇢", "return": "⇠"}


def safe_name(title):
    # 'sd 03 タイムライン画面' → 'sd03-タイムライン画面'
    m = re.match(r"sd\s*(\d+)\s*(.*)", title or "")
    num, name = (m.group(1), m.group(2)) if m else ("00", title or "untitled")
    name = re.sub(r'[\s/\\:*?"<>|（）()・]+', "-", name).strip("-")
    return f"sd{int(num):02d}", name


MERMAID_ARROW = {"sync": "->>", "async": "-)", "return": "-->>"}


def mermaid_text(s):
    # Mermaid では ; と # が区切り・エスケープに使われるので文字参照にする
    return (
        (s or "").replace("#", "#35;").replace(";", "#59;").replace("\n", " ").strip()
    )


def mermaid_guard(e):
    # ガードは PDF 上で [ ] 付き。Mermaid も [ ] を付けて描くので外す
    return mermaid_text(e.get("guard", "")).removeprefix("[").removesuffix("]")


def render_mermaid(m):
    """GitHub で図として表示するための Mermaid。番号は PDF の番号をそのまま付ける。"""
    out = ["```mermaid", "sequenceDiagram"]
    for i, p in enumerate(m["parts"]):
        kw = "actor" if p["kind"] == "actor" else "participant"
        out.append(f"    {kw} p{i} as {mermaid_text(p['name'])}")
    depth = 0
    for e in m["events"]:
        t = e["t"]
        ind = "    " * (depth + 1)
        num = f"{e['num']}. " if e.get("num") else ""
        if t == "frag":
            out.append(f"{ind}{e['op']} {mermaid_guard(e)}".rstrip())
            depth += 1
        elif t == "else":
            if depth == 0:
                continue
            out.append(
                f"{'    ' * depth}else {mermaid_guard(e)}".rstrip()
            )
        elif t == "end":
            if depth == 0:
                continue  # 対応する断片の無い end は捨てる(図が壊れないように)
            depth -= 1
            out.append(f"{'    ' * (depth + 1)}end")
        elif t == "ref":
            last = len(m["parts"]) - 1
            out.append(f"{ind}Note over p0,p{last}: ref {mermaid_text(e['label'])}")
        elif t == "self":
            p = f"p{e['on']}"
            out.append(f"{ind}{p}->>{p}: {num}{mermaid_text(e['label'])}")
        elif t == "msg":
            arrow = MERMAID_ARROW[e["kind"]]
            out.append(
                f"{ind}p{e['frm']}{arrow}p{e['to']}: {num}{mermaid_text(e['label'])}"
            )
    out += ["    end"] * depth  # 閉じ忘れの断片を閉じる
    out.append("```")
    return out


def render(m):
    parts = m["parts"]
    names = [p["name"] for p in parts]
    lines = [f"# {m['title']}", ""]
    lines += ["## 図", ""] + render_mermaid(m) + [""]
    lines.append("## 参加者(左から)")
    lines.append("| 名前 | 種別 |")
    lines.append("|---|---|")
    kind_ja = {
        "actor": "利用者(アクター)",
        "box": "オブジェクト",
        "external": "外部システム",
    }
    for p in parts:
        k = kind_ja.get(p["kind"], p["kind"])
        if p["name"].endswith("DM"):
            k += "(データ管理)"
        elif p["name"].endswith("ctl"):
            k += "(コントローラ)"
        elif "画面" in p["name"] or p["name"].endswith("UI"):
            k += "(画面)"
        lines.append(f"| {p['name']} | {k} |")
    lines += ["", "## 流れ", ""]
    depth = 0

    def ind():
        return "    " * depth

    for e in m["events"]:
        t = e["t"]
        num = f"{e['num']}. " if e.get("num") else ""
        if t == "frag":
            lines.append(f"{ind()}[{e['op']}] {e.get('guard', '')}".rstrip())
            depth += 1
        elif t == "else":
            depth = max(depth - 1, 0)
            lines.append(f"{ind()}[else] {e.get('guard', '')}".rstrip())
            depth += 1
        elif t == "end":
            depth = max(depth - 1, 0)
            lines.append(f"{ind()}[end]")
        elif t == "ref":
            lines.append(f"{ind()}ref {e['label']}")
        elif t == "self":
            lines.append(f"{ind()}{num}{names[e['on']]} ↺ {e['label']}")
        elif t == "msg":
            frm, to = names[e["frm"]], names[e["to"]]
            if e["kind"] == "return":
                lines.append(f"{ind()}   {to} ⇠ {frm}: {e['label']}")
            else:
                lines.append(f"{ind()}{num}{frm} {ARROW[e['kind']]} {to}: {e['label']}")
    if m.get("leftover"):
        lines += ["", "## 図の注記(位置を特定できなかった文字)", ""]
        lines += [f"- {t}" for t in m["leftover"]]
    lines.append("")
    return "\n".join(lines)


def write_entities(outdir, models):
    """DM 名(○○DM)からエンティティ一覧、external からは外部システム一覧を作る。"""
    ents, ext = {}, {}
    for sd, m in models:
        for p in m["parts"]:
            if p["name"].endswith("DM"):
                ents.setdefault(p["name"][:-2], set()).add(sd)
            elif p["kind"] == "external":
                ext.setdefault(p["name"], set()).add(sd)
    out = [
        "# エンティティ一覧(シーケンス図の DM 名から抽出)",
        "",
        "`make gen-seqdiag` で再生成する。手で直さない。テーブル定義は `docs/generated/db-schema.md`(別物)。",
        "",
        "| エンティティ | 登場する図 | 図の数 |",
        "|---|---|---|",
    ]
    for k, v in sorted(ents.items(), key=lambda a: (-len(a[1]), a[0])):
        out.append(f"| {k} | {' '.join(sorted(v))} | {len(v)} |")
    out += ["", "## 外部システム", "", "| 名前 | 登場する図 |", "|---|---|"]
    for k, v in sorted(ext.items()):
        out.append(f"| {k} | {' '.join(sorted(v))} |")
    (outdir / "entities.md").write_text("\n".join(out) + "\n", encoding="utf-8")
    return len(ents), len(ext)


def main():
    pdf, outdir = Path(sys.argv[1]), Path(sys.argv[2])
    outdir.mkdir(parents=True, exist_ok=True)
    for old in outdir.glob("*.md"):
        old.unlink()
    doc = pymupdf.open(pdf)
    models = []
    index = [
        "# シーケンス図(画面ごと)の写し",
        "",
        f"元: `{pdf.name}`({len(doc)} ページ)。",
        "",
        "**状態: 確定(2026-12-08 に凍結。ADR-0035)。** 画面の挙動の正。",
        "図を変えるときは先に ADR で決め、`make gen-seqdiag SEQDIAG_PDF=<新しい PDF>` で丸ごと作り直す。手で直さない。",
        "",
        "| 図 | 画面 | 参加者数 | メッセージ数 |",
        "|---|---|---|---|",
    ]
    for page in doc:
        m = parse.parse_page(page)
        sd, name = safe_name(m["title"])
        models.append((sd, m))
        fname = f"{sd}-{name}.md"
        (outdir / fname).write_text(render(m), encoding="utf-8")
        msgs = sum(1 for e in m["events"] if e["t"] in ("msg", "self") and e.get("num"))
        index.append(f"| {sd} | [{m['title']}]({fname}) | {len(m['parts'])} | {msgs} |")
        print(f"{fname}: {len(m['parts'])} parts, {msgs} msgs")
    n_ent, n_ext = write_entities(outdir, models)
    index += [
        "",
        f"エンティティ {n_ent} 種・外部システム {n_ext} 種 → [entities.md](entities.md)",
    ]
    (outdir / "index.md").write_text("\n".join(index) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
