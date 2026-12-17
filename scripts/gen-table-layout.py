#!/usr/bin/env python3
"""ER 図(docs/design-docs/er-diagram.md)から、テーブル一覧とテーブルレイアウトの Markdown を作る。

  python3 scripts/gen-table-layout.py          # docs/generated/table-layout/ を書き直す(make gen-docs から呼ぶ)
  python3 scripts/gen-table-layout.py --check  # ER 図と合っているかだけ見る(lint-repo.sh から呼ぶ)
  ... | python3 scripts/gen-table-layout.py --check-db
      # DB の「表|列|型|必須(t/f)|初期値」を標準入力で受けて、型・必須・初期値を比べる(test-migrations.sh から呼ぶ)

ER 図に無いもの(分類・表の説明・初期値)はこのファイルに書く。表を足したら GROUPS に 1 行足す。
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ER = ROOT / "docs/design-docs/er-diagram.md"
OUT = ROOT / "docs/generated/table-layout"

# 分類 → (物理名, 説明)。一覧と詳細はこの順に並ぶ
GROUPS = [
    ("アカウント・管理", [
        ("google_accounts", "ログインに使う大学のGoogleアカウント。利用停止の状態もここに持つ"),
        ("users", "アプリの利用者(学生・教職員)。退会後の再登録は世代番号で区別する"),
        ("profiles", "ユーザーの表示名・学科・自己紹介などの公開情報"),
        ("departments", "カレッジと学科の一覧"),
        ("auto_login_tokens", "次回から自動でログインするための情報(ユーザー・管理者共通)"),
        ("user_operation_logs", "ユーザーが行った操作の記録"),
        ("admins", "管理画面を使う管理者"),
        ("admin_operation_logs", "管理者が行った操作の記録"),
        ("admin_operation_permission_requests", "管理者の追加・停止の申請"),
        ("request_approvals", "管理者の追加・停止の申請を、だれがいつ承認したか"),
    ]),
    ("つながり・通知・個人の記録", [
        ("follows", "だれがだれをフォローしているか"),
        ("user_notification_settings", "特定の相手の投稿・イベントの通知を受け取る設定"),
        ("notification_type_settings", "オフにした通知の種類(行があればオフ、無ければオン)"),
        ("notifications", "ユーザーに届いた通知"),
        ("search_histories", "ユーザーが検索した言葉の履歴"),
        ("user_schedules", "ユーザーが自分で登録したカレンダーの予定"),
    ]),
    ("ダイレクトメッセージ", [
        ("direct_message_rooms", "2人で行うダイレクトメッセージの部屋"),
        ("direct_messages", "部屋の中で送られたメッセージ"),
        ("direct_message_media_files", "メッセージに付けた写真・動画"),
    ]),
    ("投稿", [
        ("posts", "ユーザーの投稿。返信と下書きも含む"),
        ("post_media_files", "投稿に付けた写真・動画"),
        ("poll_options", "投稿に付けたアンケートの選択肢"),
        ("poll_votes", "アンケートへの投票"),
        ("post_likes", "投稿に付けられたいいね"),
        ("post_shares", "投稿の共有"),
        ("post_visibility_targets", "投稿を「選んだ学科だけ」に公開するときの学科"),
    ]),
    ("イベント", [
        ("events", "ユーザーが主催するイベント"),
        ("event_participations", "イベントへの参加・取り消し"),
        ("event_announcements", "イベントについて出されたお知らせ"),
        ("event_questions", "イベントへの質問と、その返信"),
        ("event_likes", "イベントに付けられたいいね"),
        ("event_shares", "イベントの共有"),
        ("event_visibility_targets", "イベントを「選んだ学科だけ」に公開するときの学科"),
    ]),
    ("施設", [
        ("buildings", "学内の建物"),
        ("floors", "建物ごとの階"),
        ("facilities", "部屋・屋外の場所・共有施設など、学内の場所"),
        ("facility_use_plans", "部屋や屋外の場所を、いつ使うかの予定"),
        ("congestion_statuses", "共有施設の混み具合(ユーザーが選んだもの)"),
    ]),
    ("通報", [
        ("reports", "通報に共通する内容(通報者・理由・処理状況)"),
        ("post_reports", "どの投稿への通報か"),
        ("event_reports", "どのイベントへの通報か"),
        ("user_reports", "どのユーザーへの通報か"),
        ("question_reports", "どのイベント質問への通報か"),
        ("direct_message_reports", "どのダイレクトメッセージへの通報か"),
    ]),
]

# 初期値(マイグレーションの DEFAULT)。ここに無い列は、初期値なし
DEFAULTS = {
    "is_deleted": "FALSE", "is_read": "FALSE",
    "like_count": "0", "share_count": "0", "following_count": "0", "follower_count": "0",
    "user_status": "1",
}
# 外部キーではないが、ID を入れるので BIGINT の列(ADR-0051)
BIGINT_COLUMNS = {("admin_operation_logs", "target_id")}


def die(message):
    sys.exit(f"gen-table-layout.py: {message}")


def section(text, heading):
    m = re.search(rf"^## {re.escape(heading)}\n(.*?)(?=^## )", text, re.S | re.M)
    if not m:
        die(f"er-diagram.md に「## {heading}」が無い")
    return m.group(1)


def table_rows(body):
    rows = [[c.strip() for c in l.strip().strip("|").split("|")] for l in body.split("\n") if l.startswith("| ")]
    return rows[1:]  # 見出しの行を除く


def names_in(cell, names):
    """「投稿の写真・動画・ダイレクトメッセージの写真・動画」のような書き方から、表の名前を取り出す。"""
    found = []
    for name in sorted(names, key=len, reverse=True):
        if name in cell:
            found.append(name)
            cell = cell.replace(name, "")
    if cell.strip("・ "):
        die(f"制約の表の「{cell.strip('・ ')}」が、どの表か分からない")
    return found


def build():
    text = ER.read_text(encoding="utf-8")
    tables = {}  # 論理名 → (物理名, [(論理名, 物理名, 型, 必須か, 主キーか, 参照先の表)])
    for name, phys, body in re.findall(r"^### ([^\n]+?)\(`(\w+)`\)\n(.*?)(?=^### |\Z)", section(text, "表の定義"), re.S | re.M):
        cols = []
        for row in table_rows(body):
            ref = re.search(r"FK→(.+)", row[4])
            cols.append((row[0], row[1].strip("`"), row[2], row[3] == "不可", "PK" in row[4], ref and ref.group(1).strip()))
        tables[name] = (phys, cols)
    logical = {phys: name for name, (phys, _) in tables.items()}
    listed = [p for _, ts in GROUPS for p, _ in ts]
    if sorted(listed) != sorted(logical):
        die(f"GROUPS と ER 図の表が違う: {sorted(set(listed) ^ set(logical))}")

    def target(col):
        """外部キーが指す列。参照先に同じ物理名の主キーがあればそれ、無ければ 1 つだけの主キー。"""
        pks = [c for c in tables[col[5]][1] if c[4]]
        same = [c for c in pks if c[1] == col[1]]
        if not same and len(pks) != 1:
            die(f"{col[0]} が {col[5]} のどの列を指すか分からない")
        return (same or pks)[0]

    def auto_numbered(name, col):
        return col[4] and col[2] == "INT" and not col[5] and sum(c[4] for c in tables[name][1]) == 1

    def db_type(name, col):
        if col[2] == "TIMESTAMP":
            return "TIMESTAMPTZ"
        if col[2] != "INT":
            return col[2]
        if col[5]:
            return db_type(col[5], target(col))
        return "BIGINT" if auto_numbered(name, col) or (tables[name][0], col[1]) in BIGINT_COLUMNS else "INTEGER"

    values, rules, uniques = {}, {n: [] for n in tables}, {n: [] for n in tables}
    for who, cols, allowed, _ in table_rows(section(text, "値の制約(CHECK)")):
        for n in names_in(who, tables):
            for c in cols.split("・"):
                if c not in [x[0] for x in tables[n][1]]:
                    die(f"値の制約の {n}.{c} が表の定義に無い")
                values[n, c] = allowed
    for who, rule, _ in table_rows(section(text, "行の制約(CHECK)")):
        if who.startswith("削除フラグ・削除日時 を持つ表"):
            excluded = re.search(r"\((.+?) を除く\)", who)
            skip = names_in(excluded.group(1), tables) if excluded else []
            targets = [n for n, (_, cs) in tables.items()
                       if {"is_deleted", "deleted_at"} <= {c[1] for c in cs} and n not in skip]
        else:
            targets = names_in(who, tables)
        for n in targets:
            rules[n].append(rule)
    for who, constraint, cols in table_rows(section(text, "重複禁止(代替キー)")):
        if constraint != "(主キー)":
            uniques[who].append((constraint, cols))

    note = "<!-- 自動生成。手で編集しない。元は docs/design-docs/er-diagram.md。再生成: make gen-docs -->\n"
    total = sum(len(cs) for _, cs in tables.values())
    lst = [note + "# テーブル一覧\n", f"テーブル {len(tables)}、列 {total}。名前を押すと、[テーブルレイアウト](table-layout.md)の詳細に移る。\n"]
    det = [note + "# テーブルレイアウト\n", "全体の一覧は [テーブル一覧](table-list.md)。\n",
           "- **データ型**: DB(PostgreSQL)の型。ER 図の INT は、自動採番の ID とそれを指す列が BIGINT、ほかは INTEGER。TIMESTAMP は TIMESTAMPTZ(時差つき)",
           "- **必須**: ○ = 空(NULL)にできない",
           "- **キー**: PK = 主キー、FK = 外部キー。PK が 2 行以上ある表は、その組み合わせが主キー(複合キー)\n"]
    no = 0
    for group, members in GROUPS:
        lst += [f"## {group}\n", "| No. | テーブル名 | 物理名 | 列数 | 主キー | 説明 |", "|---:|---|---|---:|---|---|"]
        det.append(f"## {group}\n")
        for phys, desc in members:
            no += 1
            name = logical[phys]
            cols = tables[name][1]
            pk = "・".join(c[0] for c in cols if c[4])
            lst.append(f"| {no} | [{name}](table-layout.md#{phys}) | `{phys}` | {len(cols)} | {pk} | {desc} |")
            det += [f'<a id="{phys}"></a>\n', f"### {no}. {name}(`{phys}`)\n", f"{desc}。\n",
                    "| No. | 列名 | 物理名 | データ型 | 必須 | キー | 初期値 | 参照先 | 備考 |", "|---:|---|---|---|:-:|:-:|---|---|---|"]
            for i, c in enumerate(cols, 1):
                key = "・".join(k for k, on in (("PK", c[4]), ("FK", c[5])) if on)
                default = "自動採番" if auto_numbered(name, c) else DEFAULTS.get(c[1], "")
                ref = f"[{c[5]}](#{tables[c[5]][0]}).{target(c)[0]}" if c[5] else ""
                cells = [str(i), c[0], f"`{c[1]}`", db_type(name, c), "○" if c[3] else "", key, default, ref, values.get((name, c[0]), "")]
                det.append("| " + " | ".join(cells) + " |")
            det.append("")
            if uniques[name]:
                det += ["**重複禁止(主キーのほか)**\n"] + [f"- {cs}({u})" for u, cs in uniques[name]] + [""]
            if rules[name]:
                det += ["**列どうしの決まり**\n"] + [f"- {r}" for r in rules[name]] + [""]
            users = [f"[{logical[p]}](#{p})" for p in listed if any(x[5] == name for x in tables[logical[p]][1])]
            if users:
                det += ["**このテーブルを参照しているテーブル**: " + "、".join(users) + "\n"]
            det.append("[一覧へ戻る](table-list.md)\n")
        lst.append("")
    facts = {(phys, c[1]): (db_type(n, c), c[3], "" if auto_numbered(n, c) else DEFAULTS.get(c[1], ""))
             for n, (phys, cs) in tables.items() for c in cs}
    return facts, {"table-list.md": "\n".join(lst).rstrip() + "\n", "table-layout.md": "\n".join(det).rstrip() + "\n"}


def check_db(facts, lines):
    """DB から取り出した列の一覧と、レイアウトに出す型・必須・初期値を比べる。"""
    short = {"character varying": "VARCHAR", "character": "CHAR", "timestamp with time zone": "TIMESTAMPTZ"}
    db = {}
    for line in filter(None, (l.strip() for l in lines)):
        table, column, kind, required, default = line.split("|", 4)
        base, size = re.fullmatch(r"([a-z ]+)(\(\d+\))?", kind).groups()
        db[table, column] = (short.get(base, base.upper()) + (size or ""), required == "t",
                             default.upper() if default in ("true", "false") else default)
    diff = [f"{t}.{c}: レイアウト {facts.get((t, c))} / DB {db.get((t, c))}"
            for t, c in sorted(set(facts) | set(db)) if facts.get((t, c)) != db.get((t, c))]
    if diff:
        die("DB と合っていない(型, 必須, 初期値)。ER 図か DEFAULTS を直す\n  " + "\n  ".join(diff))
    print(f"テーブルレイアウトと DB: {len(db)} 列の型・必須・初期値が一致")


def main():
    check = "--check" in sys.argv[1:]
    stale = []
    facts, files = build()
    if "--check-db" in sys.argv[1:]:
        check_db(facts, sys.stdin)
        return
    for filename, content in files.items():
        path = OUT / filename
        if check:
            if not path.exists() or path.read_text(encoding="utf-8") != content:
                stale.append(str(path.relative_to(ROOT).as_posix()))
        else:
            OUT.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content.encode("utf-8"))
    if stale:
        die("ER 図と合っていない。make gen-docs で作り直す(手では直さない): " + "、".join(stale))


if __name__ == "__main__":
    main()
