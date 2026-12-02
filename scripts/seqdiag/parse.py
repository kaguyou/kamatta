"""元 PDF の各ページ (1 ページ = 1 シーケンス図) を意味のあるモデルに読み戻す。

モデル:
  title: str
  parts: [{name, kind: actor|box|external, x}]
  events: y 順の列
    {t:'msg', frm, to, kind: sync|async|return, label, y}
    {t:'self', on, label, y}
    {t:'frag', op, guard, y, x0, x1}      複合断片の開始 (上辺)
    {t:'else', guard, y}                  オペランド区切り
    {t:'end', y}                          複合断片の終わり (下辺)
    {t:'ref', label, y, y1, x0, x1}
  bars: [{lane, x0, x1, y0, y1}]          活性区間 (検証用)
"""
import re
import sys
import json
import pymupdf

YELLOW = (1.0, 1.0, 0.78)
BLUE = (0.86, 0.9, 0.96)


def close(a, b, tol=0.02):
    return a is not None and b is not None and all(abs(p - q) < tol for p, q in zip(a, b))


def spans(page):
    out = []
    for b in page.get_text('dict')['blocks']:
        for l in b.get('lines', []):
            for s in l['spans']:
                if s['text'].strip():
                    out.append({'bbox': pymupdf.Rect(s['bbox']), 'text': s['text'], 'size': round(s['size'], 1)})
    return out


def strip_num(label):
    m = re.match(r'^(\d+):[ \xa0](.*)$', label)
    return (int(m.group(1)), m.group(2)) if m else (None, label)


def parse_page(page):
    dr = page.get_drawings()
    sp = spans(page)
    used = set()

    def take_text(pred):
        best = [i for i, s in enumerate(sp) if i not in used and pred(s['bbox'], s)]
        return best

    # ---- タイトル
    title = None
    for i, s in enumerate(sp):
        if s['size'] == 8.5:
            title = s['text']; used.add(i)

    # ---- 参加者
    parts = []
    for x in dr:
        if x['type'] == 'fs' and x['items'][0][0] == 're' and x['rect'].y0 < 40 and (close(x.get('fill'), YELLOW) or close(x.get('fill'), BLUE)):
            r = x['rect']
            idx = take_text(lambda bb, s: r.contains(bb.tl + (1, 1)) and r.y0 - 1 <= bb.y0 <= r.y1)
            names = [sp[i] for i in idx if sp[i]['text'] != '«external»']
            for i in idx:
                used.add(i)
            parts.append({'name': ''.join(s['text'] for s in names), 'kind': 'external' if close(x.get('fill'), BLUE) else 'box',
                          'x': round((r.x0 + r.x1) / 2, 2), 'w': round(r.width, 2), 'h': round(r.height, 2)})
        if x['type'] == 'fs' and x['items'][0][0] == 'c':
            cx = (x['rect'].x0 + x['rect'].x1) / 2
            idx = take_text(lambda bb, s: abs((bb.x0 + bb.x1) / 2 - cx) < 40 and 55 < bb.y0 < 75)
            for i in idx:
                used.add(i)
            parts.append({'name': ''.join(sp[i]['text'] for i in idx), 'kind': 'actor', 'x': round(cx, 2)})
    parts.sort(key=lambda p: p['x'])
    xs = [p['x'] for p in parts]

    def lane(x):
        return min(range(len(xs)), key=lambda i: abs(xs[i] - x))

    # ---- 活性区間
    bars = []
    for x in dr:
        if x['type'] == 'fs' and x['items'][0][0] == 're' and close(x.get('fill'), (1, 1, 1)) and abs(x['rect'].width - 8) < 0.1:
            r = x['rect']
            bars.append({'lane': lane(r.x0 + 4), 'x0': round(r.x0, 2), 'x1': round(r.x1, 2), 'y0': round(r.y0, 2), 'y1': round(r.y1, 2)})

    # ---- 線分
    hlines, vlines, heads = [], [], []
    for x in dr:
        it = x['items']
        col = x.get('color')
        if x['type'] == 's' and len(it) == 1 and it[0][0] == 'l' and close(col, (0.25, 0.25, 0.25)):
            a, b = it[0][1], it[0][2]
            if abs(a.y - b.y) < 0.01:
                hlines.append({'a': a, 'b': b, 'dash': x.get('dashes') not in (None, '[] 0')})
            else:
                vlines.append({'a': a, 'b': b})
        elif len(it) in (2, 3) and all(i[0] == 'l' for i in it) and (close(col, (0, 0, 0)) or close(col, (0.25, 0.25, 0.25))) and x['rect'].width <= 7.1 and x['rect'].height <= 7.1:
            tip = it[0][2]
            heads.append({'tip': tip, 'filled': x['type'] == 'fs'})

    def head_at(p):
        for h in heads:
            if abs(h['tip'].x - p.x) < 0.2 and abs(h['tip'].y - p.y) < 0.2:
                return h
        return None

    events = []
    # 自己呼び出し: 短い横線 → 縦線 → 戻る横線
    selfs = []
    for v in vlines:
        top = min(v['a'].y, v['b'].y)
        bot = max(v['a'].y, v['b'].y)
        h1 = [h for h in hlines if abs(h['b'].x - v['a'].x) < 0.2 and abs(h['b'].y - top) < 0.2]
        h2 = [h for h in hlines if abs(h['a'].x - v['a'].x) < 0.2 and abs(h['a'].y - bot) < 0.2]
        if h1 and h2:
            selfs.append((h1[0], h2[0]))
            on = lane(h1[0]['a'].x - 4)
            # ラベル: 自己呼び出しの右
            idx = take_text(lambda bb, s: abs(bb.x0 - (h1[0]['a'].x + 26)) < 3 and abs(bb.y0 - (top - 4)) < 3)
            for i in idx:
                used.add(i)
            lab = ''.join(sp[i]['text'] for i in idx)
            events.append({'t': 'self', 'on': on, 'label': strip_num(lab)[1], 'num': strip_num(lab)[0], 'y': round(top, 2)})
    selfids = {id(h) for pair in selfs for h in pair}
    for h in hlines:
        if id(h) in selfids:
            continue
        a, b = h['a'], h['b']
        hd = head_at(b)
        kind = 'return' if h['dash'] else ('sync' if hd and hd['filled'] else 'async')
        y = a.y
        lo, hi = min(a.x, b.x), max(a.x, b.x)
        idx = take_text(lambda bb, s: abs(bb.y1 - (y - 1.2)) < 2.5 and lo - 40 <= bb.x0 and bb.x1 <= hi + 40 and abs((bb.x0 + bb.x1) / 2 - (lo + hi) / 2) < 6)
        for i in idx:
            used.add(i)
        lab = ''.join(sp[i]['text'] for i in idx)
        n, lab2 = strip_num(lab)
        events.append({'t': 'msg', 'frm': lane(a.x), 'to': lane(b.x), 'kind': kind, 'label': lab2, 'num': n, 'y': round(y, 2)})

    # ---- 複合断片
    frames = []
    for x in dr:
        if x['items'][0][0] == 're' and close(x.get('color'), (0.3, 0.3, 0.3)) and (x['type'] == 's' or close(x.get('fill'), (1, 1, 1))):
            frames.append(x['rect'])
    for r in frames:
        opi = take_text(lambda bb, s: s['size'] == 7.5 and abs(bb.x0 - (r.x0 + 5)) < 2 and abs(bb.y0 - (r.y0 + 2.9)) < 2)
        op = sp[opi[0]]['text'] if opi else '?'
        for i in opi:
            used.add(i)
        if op == 'ref':
            li = take_text(lambda bb, s: r.contains(bb) and s['size'] == 8.0)
            for i in li:
                used.add(i)
            events.append({'t': 'ref', 'label': ''.join(sp[i]['text'] for i in li), 'y': round(r.y0, 2), 'y1': round(r.y1, 2),
                           'x0': round(r.x0, 2), 'x1': round(r.x1, 2), 'right': lane(r.x1), 'roff': round(r.x1 - xs[lane(r.x1)], 2)})
            continue
        gi = take_text(lambda bb, s: s['size'] == 7.0 and abs(bb.y0 - (r.y0 + 3.3)) < 2 and r.x0 < bb.x0 < r.x0 + 60)
        guard = ''.join(sp[i]['text'] for i in gi)
        for i in gi:
            used.add(i)
        events.append({'t': 'frag', 'op': op, 'guard': guard, 'y': round(r.y0, 2), 'x0': round(r.x0, 2), 'x1': round(r.x1, 2), 'y1': round(r.y1, 2)})
        events.append({'t': 'end', 'y': round(r.y1, 2), 'x0': round(r.x0, 2), 'x1': round(r.x1, 2)})
    for x in dr:
        if x['type'] == 's' and len(x['items']) == 1 and x.get('dashes') and '4 3' in x['dashes']:
            a, b = x['items'][0][1], x['items'][0][2]
            gi = take_text(lambda bb, s: s['size'] == 7.0 and abs(bb.y0 - (a.y + 3.8)) < 2 and abs(bb.x0 - (a.x + 5)) < 3)
            for i in gi:
                used.add(i)
            events.append({'t': 'else', 'guard': ''.join(sp[i]['text'] for i in gi), 'y': round(a.y, 2), 'x0': round(a.x, 2), 'x1': round(b.x, 2)})

    # y 順。同じ y では end → else → frag → その他 (終わりが先)
    order = {'end': 0, 'else': 1, 'frag': 2, 'ref': 3, 'msg': 4, 'self': 4}
    events.sort(key=lambda e: (e['y'], order[e['t']], -e.get('x0', 0) if e['t'] == 'end' else e.get('x0', 0)))
    # 利用者 → 画面 のメッセージで新しい活性区間が始まるか (元の図の指定をそのまま持つ)
    for e in events:
        if e['t'] == 'msg' and parts[e['frm']]['kind'] == 'actor' and e['kind'] != 'return':
            e['newbar'] = any(b['lane'] == e['to'] and abs(b['y0'] - e['y']) < 0.3 for b in bars)
    leftover = [sp[i]['text'] for i in range(len(sp)) if i not in used]
    return {'title': title, 'parts': parts, 'events': events, 'bars': bars, 'leftover': leftover,
            'size': [round(page.rect.width, 2), round(page.rect.height, 2)]}


if __name__ == '__main__':
    doc = pymupdf.open(sys.argv[1])
    outdir = sys.argv[2]
    import os
    os.makedirs(outdir, exist_ok=True)
    for i, p in enumerate(doc):
        m = parse_page(p)
        nums = [e['num'] for e in m['events'] if e['t'] in ('msg', 'self') and e.get('num')]
        ok_nums = nums == list(range(1, len(nums) + 1))
        print(f"p{i+1:02d} parts={len(m['parts'])} events={len(m['events'])} nums_ok={ok_nums} leftover={m['leftover'][:6]}")
        with open(f"{outdir}/sd{i+1:02d}.json", 'w') as f:
            json.dump(m, f, ensure_ascii=False, indent=1)
