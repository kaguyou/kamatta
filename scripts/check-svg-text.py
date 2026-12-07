"""生成したクラス図の SVG で、日本語の文字がつぶれていないかを確かめる(make lint-repo から呼ばれる)。

PlantUML は文字の幅を「作った環境のフォント」で測り、textLength として SVG に書く。
日本語フォントの無い環境(CI のコンテナなど)で作ると幅が狭く測られ、見る側で文字が詰まって重なる。
全角の文字は 1 文字がほぼ font-size と同じ幅なので、textLength がそれよりずっと短ければつぶれている。

使い方: python3 scripts/check-svg-text.py docs/generated/classdiag/*.svg
"""
import re
import sys
import unicodedata

RATIO = 0.8  # 全角だけで数えた幅の 8 割を下回ったら、つぶれていると見なす
MIN_WIDE = 4  # 短い文字列は誤差が大きいので見ない

TEXT = re.compile(r"<text\b([^>]*)>([^<]*)")


def attr(attrs, name):
    m = re.search(rf'\b{name}="([0-9.]+)"', attrs)
    return float(m.group(1)) if m else None


def main(paths):
    bad = 0
    for path in paths:
        with open(path, encoding="utf-8") as f:
            svg = f.read()
        worst = None
        count = 0
        for attrs, text in TEXT.findall(svg):
            size, length = attr(attrs, "font-size"), attr(attrs, "textLength")
            wide = sum(1 for c in text if unicodedata.east_asian_width(c) in "WF")
            if size is None or length is None or wide < MIN_WIDE:
                continue
            ratio = length / (wide * size)
            if ratio < RATIO:
                count += 1
                if worst is None or ratio < worst[0]:
                    worst = (ratio, text)
        if count:
            bad += 1
            print(
                f"[lint] {path}: 日本語の文字がつぶれている({count} か所。例: 「{worst[1]}」の幅が本来の {worst[0]:.0%})。"
                "日本語フォントのある環境で make gen-classdiag を回し直す(docs/design-docs/classdiag/README.md)",
                file=sys.stderr,
            )
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
