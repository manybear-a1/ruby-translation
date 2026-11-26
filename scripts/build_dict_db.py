#!/usr/bin/env python3
"""Build assets/en_ja_base.sqlite from EJDict, frequency lists, and curated idioms."""

from __future__ import annotations

import argparse
import json
import os
import re
import sqlite3
import string
from pathlib import Path

POLYSEMOUS_CORE = {
    "table", "run", "charge", "address", "bear", "spring", "bank", "mean",
    "strike", "pitch", "sound", "present", "matter", "subject", "scale",
    "issue", "draft", "yield", "reserve", "order", "press", "grace", "match",
    "case", "point", "term", "board", "check", "fair", "fine", "fast",
    "ground", "hand", "head", "hold", "interest", "lead", "left", "letter",
    "light", "line", "mark", "mind", "note", "object", "part", "pass",
    "plant", "play", "post", "power", "raise", "range", "rate", "record",
    "rest", "right", "ring", "rock", "round", "rule", "save", "seal",
    "season", "second", "sense", "serve", "set", "share", "sharp", "shoot",
    "show", "side", "sign", "sink", "slip", "solid", "sort", "space",
    "spare", "spirit", "spot", "stage", "stamp", "stand", "state", "station",
    "stay", "step", "stick", "still", "stock", "store", "strain", "stream",
    "study", "suit", "supply", "support", "switch", "taste", "tear", "tie",
    "tip", "title", "tone", "touch", "track", "trade", "train", "treat",
    "trial", "trip", "turn", "type", "value", "view", "voice", "volume",
    "watch", "wave", "way", "wear", "weight", "well", "will", "wind",
    "wing", "wire", "work", "wound", "yard",
}

CURATED_IDIOMS: list[tuple[str, str, list[str], int, str]] = [
    ("take for granted", "当然と思う", ["当然と思う", "当たり前だと思う"], 0, "B1"),
    ("take advantage of", "利用する", ["利用する", "つけ込む"], 1, "B1"),
    ("in spite of", "にもかかわらず", ["にもかかわらず"], 0, "B1"),
    ("regardless of", "に関係なく", ["に関係なく", "を問わず"], 0, "B1"),
    ("on behalf of", "を代表して", ["を代表して", "のために"], 0, "B2"),
    ("in terms of", "の観点から", ["の観点から", "に関しては"], 0, "B1"),
    ("by no means", "決して〜ない", ["決して〜ない"], 0, "B2"),
    ("by all means", "ぜひとも", ["ぜひとも", "あらゆる手段で"], 1, "B1"),
    ("in contrast to", "と対照的に", ["と対照的に"], 0, "B1"),
    ("on the other hand", "一方で", ["一方で"], 0, "A2"),
    ("as a result of", "の結果として", ["の結果として"], 0, "A2"),
    ("due to", "が原因で", ["が原因で", "〜の予定で"], 1, "B1"),
    ("owing to", "のために", ["のために", "が原因で"], 0, "B2"),
    ("apart from", "は別として", ["は別として", "〜以外に"], 0, "B1"),
    ("aside from", "はさておき", ["はさておき", "〜以外に"], 0, "B1"),
    ("prior to", "より前に", ["より前に", "に先立って"], 0, "B2"),
    ("subsequent to", "に続いて", ["に続いて", "の後に"], 0, "C1"),
    ("with respect to", "に関して", ["に関して"], 0, "B2"),
    ("in accordance with", "に従って", ["に従って", "に基づいて"], 0, "B2"),
    ("in light of", "を踏まえて", ["を踏まえて", "に照らして"], 0, "B2"),
    ("at the expense of", "を犠牲にして", ["を犠牲にして"], 0, "B2"),
    ("for the sake of", "のために", ["のために"], 0, "B1"),
    ("in favor of", "に賛成して", ["に賛成して", "を支持して"], 0, "B1"),
    ("out of the question", "論外だ", ["論外だ", "不可能だ"], 0, "B2"),
    ("out of order", "故障中", ["故障中", "手順違い"], 1, "B1"),
    ("out of hand", "手に負えない", ["手に負えない", "即座に"], 1, "B2"),
    ("under pressure", "重圧を受けて", ["重圧を受けて"], 0, "B1"),
    ("at stake", "危機に瀕して", ["危機に瀕して", "賭けられて"], 0, "B2"),
    ("at large", "全体として", ["全体として", "逃亡中で"], 1, "C1"),
    ("by and large", "概して", ["概して", "全般的に"], 0, "B2"),
    ("for good", "永久に", ["永久に", "きっぱりと"], 0, "B2"),
    ("in vain", "無駄に", ["無駄に", "むなしく"], 0, "B2"),
    ("in turn", "順番に", ["順番に", "ひいては"], 1, "B1"),
    ("on the verge of", "寸前で", ["寸前で", "まさに〜しようとして"], 0, "B2"),
    ("to say nothing of", "は言うまでもなく", ["は言うまでもなく"], 0, "C1"),
    ("let alone", "まして〜ない", ["まして〜ない"], 0, "B2"),
    ("bear with", "我慢して付き合う", ["我慢して付き合う", "辛抱する"], 0, "B1"),
    ("bear in mind", "心に留める", ["心に留める", "銘記する"], 0, "B1"),
    ("bear witness to", "を証言する", ["を証言する", "の証人となる"], 0, "C1"),
    ("table a motion", "動議を棚上げする", ["動議を棚上げする", "動議を提出する"], 1, "C1"),
    ("press charges", "告訴する", ["告訴する", "起訴する"], 0, "B2"),
    ("run out of", "を使い果たす", ["を使い果たす", "切らす"], 0, "A2"),
    ("run into", "に出くわす", ["に出くわす", "陥る"], 1, "B1"),
    ("run over", "ひく", ["ひく", "超過する", "ざっと見直す"], 1, "B1"),
    ("put off", "延期する", ["延期する", "気乗りがさせない"], 1, "B1"),
    ("put up with", "我慢する", ["我慢する", "耐える"], 0, "B1"),
    ("put forward", "提案する", ["提案する", "推し進める"], 0, "B2"),
    ("put across", "伝える", ["伝える", "理解させる"], 0, "B2"),
    ("come across", "偶然見つける", ["偶然見つける", "〜という印象を与える"], 1, "B1"),
    ("come up with", "思いつく", ["思いつく", "提案する"], 0, "B1"),
    ("come about", "起こる", ["起こる", "生じる"], 0, "B2"),
    ("come to terms with", "受け入れる", ["受け入れる", "折り合いをつける"], 0, "B2"),
    ("carry out", "実行する", ["実行する", "遂行する"], 0, "B1"),
    ("carry on", "続ける", ["続ける", "騒ぐ"], 1, "A2"),
    ("break down", "故障する", ["故障する", "分解する", "泣き崩れる"], 1, "B1"),
    ("break out", "勃発する", ["勃発する", "脱走する"], 1, "B1"),
    ("break through", "突破する", ["突破する", "打開する"], 0, "B2"),
    ("bring about", "引き起こす", ["引き起こす", "もたらす"], 0, "B1"),
    ("bring up", "育てる", ["育てる", "話題に出す", "吐く"], 1, "B1"),
    ("bring forward", "前倒しする", ["前倒しする", "提案する"], 1, "B2"),
    ("rule out", "除外する", ["除外する", "不可能とみなす"], 0, "B2"),
    ("account for", "説明する", ["説明する", "割合を占める"], 1, "B1"),
    ("figure out", "理解する", ["理解する", "解明する"], 0, "A2"),
    ("find out", "発見する", ["発見する", "突き止める"], 0, "A2"),
    ("point out", "指摘する", ["指摘する"], 0, "A2"),
    ("turn out", "判明する", ["判明する", "生産する", "出席する"], 1, "B1"),
    ("turn down", "断る", ["断る", "音量を下げる"], 1, "B1"),
    ("turn over", "引き渡す", ["引き渡す", "ひっくり返す"], 1, "B1"),
    ("look forward to", "楽しみに待つ", ["楽しみに待つ"], 0, "A2"),
    ("look up to", "尊敬する", ["尊敬する"], 0, "B1"),
    ("look down on", "見下す", ["見下す"], 0, "B1"),
    ("look into", "調査する", ["調査する"], 0, "B1"),
    ("look after", "世話をする", ["世話をする"], 0, "A2"),
    ("get over", "乗り越える", ["乗り越える", "回復する"], 0, "B1"),
    ("get along with", "うまくやっていく", ["うまくやっていく"], 0, "A2"),
    ("get rid of", "取り除く", ["取り除く", "処分する"], 0, "B1"),
    ("get away with", "うまく逃れる", ["うまく逃れる", "罰を受けずに済む"], 0, "B2"),
    ("give up", "諦める", ["諦める", "放棄する"], 0, "A2"),
    ("give in", "屈服する", ["屈服する", "提出する"], 1, "B1"),
    ("give away", "譲る", ["譲る", "秘密を漏らす"], 1, "B1"),
    ("go through", "経験する", ["経験する", "通り抜ける", "精査する"], 1, "B1"),
    ("go over", "見直す", ["見直す", "渡る"], 1, "B1"),
    ("go ahead", "進める", ["進める", "お先にどうぞ"], 1, "A2"),
    ("keep up with", "遅れずについていく", ["遅れずについていく"], 0, "B1"),
    ("keep track of", "把握し続ける", ["把握し続ける", "追跡する"], 0, "B1"),
    ("make up for", "埋め合わせる", ["埋め合わせる", "補う"], 0, "B1"),
    ("make sense of", "理解する", ["理解する", "意味を見出す"], 0, "B1"),
    ("make sure", "確かめる", ["確かめる"], 0, "A2"),
    ("make out", "見分ける", ["見分ける", "理解する", "作成する"], 1, "B1"),
    ("set up", "設立する", ["設立する", "準備する"], 1, "A2"),
    ("set off", "出発する", ["出発する", "引き起こす", "作動させる"], 1, "B1"),
    ("set out", "出発する", ["出発する", "着手する", "並べる"], 1, "B1"),
    ("settle down", "落ち着く", ["落ち着く", "定住する"], 0, "B1"),
    ("show up", "現れる", ["現れる"], 0, "A2"),
    ("shut down", "閉鎖する", ["閉鎖する", "停止する"], 0, "A2"),
    ("sort out", "整理する", ["整理する", "解決する"], 0, "B1"),
    ("stand by", "支持する", ["支持する", "待機する"], 1, "B1"),
    ("stand for", "を表す", ["を表す", "我慢する", "支持する"], 1, "B1"),
    ("stand out", "際立つ", ["際立つ", "目立つ"], 0, "B1"),
    ("step down", "辞任する", ["辞任する"], 0, "B2"),
    ("stick to", "固執する", ["固執する", "守り続ける"], 0, "B1"),
    ("take off", "離陸する", ["離陸する", "脱ぐ", "急成長する"], 1, "A2"),
    ("take over", "引き継ぐ", ["引き継ぐ", "買収する"], 0, "B1"),
    ("take up", "始める", ["始める", "場所を取る", "取り上げる"], 1, "B1"),
    ("take part in", "参加する", ["参加する"], 0, "A2"),
    ("take care of", "世話をする", ["世話をする", "対処する"], 0, "A2"),
    ("think over", "熟考する", ["熟考する"], 0, "B1"),
    ("throw away", "捨てる", ["捨てる", "無駄にする"], 0, "A2"),
    ("try out", "試す", ["試す"], 0, "A2"),
    ("use up", "使い切る", ["使い切る"], 0, "B1"),
    ("wear out", "すり減らす", ["すり減らす", "疲れ果てさせる"], 1, "B1"),
    ("work out", "解決する", ["解決する", "運動する", "うまくいく"], 1, "A2"),
    ("call off", "中止する", ["中止する"], 0, "B1"),
    ("call for", "要求する", ["要求する", "必要とする"], 0, "B1"),
    ("catch up with", "追いつく", ["追いつく"], 0, "B1"),
    ("check out", "確認する", ["確認する", "チェックアウトする"], 1, "A2"),
    ("clean up", "片付ける", ["片付ける"], 0, "A2"),
    ("cut down on", "削減する", ["削減する", "減らす"], 0, "B1"),
    ("cut off", "切断する", ["切断する", "遮断する"], 0, "B1"),
    ("deal with", "対処する", ["対処する", "扱う"], 0, "A2"),
    ("do away with", "廃止する", ["廃止する", "取り除く"], 0, "B2"),
    ("draw up", "作成する", ["作成する", "立案する", "止まる"], 1, "B2"),
    ("drop by", "立ち寄る", ["立ち寄る"], 0, "B1"),
    ("drop out", "脱落する", ["脱落する", "中退する"], 0, "B1"),
    ("end up", "結局〜になる", ["結局〜になる"], 0, "A2"),
    ("face up to", "立ち向かう", ["立ち向かう", "直面する"], 0, "B2"),
    ("fall apart", "崩壊する", ["崩壊する", "バラバラになる"], 0, "B1"),
    ("fall behind", "遅れをとる", ["遅れをとる"], 0, "B1"),
    ("fill in", "記入する", ["記入する", "代理を務める"], 1, "A2"),
    ("follow up", "追跡調査する", ["追跡調査する", "フォローする"], 0, "B1"),
    ("hand over", "引き渡す", ["引き渡す", "譲る"], 0, "B1"),
    ("hang on", "待つ", ["待つ", "しがみつく"], 1, "B1"),
    ("hold back", "抑える", ["抑える", "ためらう"], 1, "B1"),
    ("hold on", "待つ", ["待つ", "持ちこたえる"], 1, "A2"),
    ("hold up", "遅らせる", ["遅らせる", "持ちこたえる", "強盗する"], 1, "B1"),
    ("lay off", "一時解雇する", ["一時解雇する", "やめる"], 0, "B2"),
    ("leave out", "省く", ["省く", "除外する"], 0, "B1"),
    ("let down", "失望させる", ["失望させる"], 0, "B1"),
    ("live up to", "期待に応える", ["期待に応える"], 0, "B2"),
    ("narrow down", "絞り込む", ["絞り込む"], 0, "B2"),
    ("pass away", "亡くなる", ["亡くなる"], 0, "B1"),
    ("pass out", "気絶する", ["気絶する", "配る"], 1, "B1"),
    ("pay off", "報われる", ["報われる", "完済する"], 1, "B1"),
    ("pick up", "拾う", ["拾う", "習得する", "回復する"], 1, "A2"),
    ("pull off", "やり遂げる", ["やり遂げる", "引き離す"], 0, "B2"),
    ("pull over", "路肩に停める", ["路肩に停める"], 0, "B1"),
    ("push forward", "押し進める", ["押し進める"], 0, "B2"),
    ("zero in on", "的を絞る", ["的を絞る", "集中する"], 0, "C1"),
    ("weigh in on", "意見を述べる", ["意見を述べる"], 0, "C1"),
    ("iron out", "解決する", ["解決する", "取り除く"], 0, "B2"),
    ("phase out", "段階的に廃止する", ["段階的に廃止する"], 0, "B2"),
    ("stem from", "に由来する", ["に由来する", "から生じる"], 0, "B2"),
    ("boil down to", "要するに〜だ", ["要するに〜だ", "に要約される"], 0, "B2"),
    ("hinge on", "次第である", ["次第である", "にかかっている"], 0, "C1"),
    ("shed light on", "解明する", ["解明する", "光を当てる"], 0, "B2"),
    ("pave the way for", "道を開く", ["道を開く", "下準備をする"], 0, "B2"),
    ("bridge the gap", "溝を埋める", ["溝を埋める", "隔たりをなくす"], 0, "B2"),
    ("on the contrary", "それどころか", ["それどころか", "逆に"], 0, "B1"),
    ("as a matter of fact", "実のところ", ["実のところ"], 0, "B1"),
    ("all in all", "概して", ["概して", "全体として"], 0, "B1"),
    ("once in a while", "たまに", ["たまに", "時折"], 0, "A2"),
    ("sooner or later", "遅かれ早かれ", ["遅かれ早かれ"], 0, "B1"),
    ("more or less", "多かれ少なかれ", ["多かれ少なかれ", "ほぼ"], 0, "B1"),
    ("little by little", "少しずつ", ["少しずつ"], 0, "A2"),
    ("step by step", "段階的に", ["段階的に"], 0, "A2"),
    ("hand in hand", "手を取り合って", ["手を取り合って", "密接に関連して"], 0, "B2"),
    ("face to face", "面と向かって", ["面と向かって"], 0, "A2"),
    ("from scratch", "ゼロから", ["ゼロから", "最初から"], 0, "B1"),
    ("in the long run", "長い目で見れば", ["長い目で見れば"], 0, "B1"),
    ("at first glance", "一見したところ", ["一見したところ"], 0, "B2"),
    ("in the wake of", "の余波で", ["の余波で", "に続いて"], 0, "C1"),
    ("in lieu of", "の代わりに", ["の代わりに"], 0, "C1"),
    ("vis-a-vis", "に関して", ["に関して", "と対峙して"], 0, "C1"),
]

RE_ANGLE = re.compile(r"〈[^〉]*〉|《[^》]*》")
RE_PARENS = re.compile(r"\([^)]*\)|\[[^\]]*\]|（[^）]*）|「[^」]*」")
RE_QUOTED = re.compile(r"『([^』]+)』")


def clean_gloss(raw: str) -> str:
    s = RE_ANGLE.sub("", raw)
    s = RE_PARENS.sub("", s)
    s = s.replace("…", "").replace("〜", "").replace("~", "")
    m = RE_QUOTED.search(s)
    if m:
        core = m.group(1).strip()
        if core and any(ord(c) > 127 for c in core):
            s = core
    else:
        s = s.replace("『", "").replace("』", "")
        # Take first sub-clause before comma or semicolon or nakaguro
        for sep in [";", "；", ",", "、", "・"]:
            if sep in s:
                part = s.split(sep)[0].strip()
                if part:
                    s = part
    s = re.sub(r"\s+", "", s).strip()
    if len(s) >= 3 and s[0] in ("を", "に", "が", "で", "へ"):
        s = s[1:]
    return s[:16]


def parse_ejdict_senses(defn: str) -> tuple[str, list[str]]:
    raw_senses = [x.strip() for x in defn.split(" / ") if x.strip()]
    glosses: list[str] = []
    seen: set[str] = set()
    for raw in raw_senses:
        # Handle pure cross-ref like =tableland
        if raw.startswith("=") and len(raw) < 32 and not any(ord(c) > 127 for c in raw):
            continue
        cleaned = clean_gloss(raw)
        if not cleaned:
            continue
        # Require at least one Japanese/non-ASCII char or keep short gloss if none exist
        if cleaned not in seen:
            seen.add(cleaned)
            glosses.append(cleaned)
    if not glosses:
        fallback = clean_gloss(defn)
        if fallback:
            glosses = [fallback]
    primary = glosses[0] if glosses else ""
    return primary, glosses[:12]


def rank_to_cefr(rank: int) -> str:
    if rank <= 1000:
        return "A1"
    if rank <= 2500:
        return "A2"
    if rank <= 5500:
        return "B1"
    if rank <= 11000:
        return "B2"
    if rank <= 22000:
        return "C1"
    return "C2"


def build_db(ejdict_dir: Path, freq_path: Path, output_path: Path) -> None:
    output_path.parent.mkdir(parents=True, exist_ok=True)
    if output_path.exists():
        output_path.unlink()

    conn = sqlite3.connect(output_path)
    cur = conn.cursor()
    cur.executescript(
        """
        PRAGMA journal_mode = OFF;
        PRAGMA synchronous = OFF;
        CREATE TABLE dict_entries (
            lemma TEXT PRIMARY KEY,
            pos TEXT NOT NULL,
            sense_count INTEGER NOT NULL,
            primary_gloss TEXT NOT NULL,
            glosses_json TEXT NOT NULL,
            is_polysemous INTEGER NOT NULL
        );
        CREATE TABLE word_freq (
            lemma TEXT PRIMARY KEY,
            freq_rank INTEGER NOT NULL,
            cefr_level TEXT NOT NULL
        );
        CREATE TABLE idioms (
            phrase TEXT PRIMARY KEY,
            primary_gloss TEXT NOT NULL,
            glosses_json TEXT NOT NULL,
            is_polysemous INTEGER NOT NULL,
            cefr_level TEXT NOT NULL
        );
        """
    )

    # 1. Load frequency rankings
    freq_map: dict[str, tuple[int, str]] = {}
    if freq_path.exists():
        with freq_path.open("r", encoding="utf-8") as f:
            rank = 0
            for line in f:
                parts = line.strip().split()
                if not parts:
                    continue
                word = parts[0].lower()
                if not word.isalpha():
                    continue
                rank += 1
                if word not in freq_map:
                    freq_map[word] = (rank, rank_to_cefr(rank))

    # Boost EJDict core 100/850/2000 into A1/A2 if needed
    for fname, cap_rank, level in [
        ("100.txt", 100, "A1"),
        ("850.txt", 850, "A1"),
        ("2000.txt", 2000, "A2"),
    ]:
        p = ejdict_dir / "frequency" / fname
        if p.exists():
            with p.open("r", encoding="utf-8") as f:
                for idx, line in enumerate(f, 1):
                    w = line.strip().lower()
                    if w and w.isalpha():
                        if w not in freq_map or freq_map[w][0] > cap_rank:
                            freq_map[w] = (min(idx, cap_rank), level)

    cur.executemany(
        "INSERT OR REPLACE INTO word_freq(lemma, freq_rank, cefr_level) VALUES (?, ?, ?)",
        [(w, r, lvl) for w, (r, lvl) in freq_map.items()],
    )

    # 2. Load EJDict a-z
    entries: dict[str, tuple[str, int, str, str, int]] = {}
    for ch in string.ascii_lowercase:
        p = ejdict_dir / f"{ch}.txt"
        if not p.exists():
            continue
        with p.open("r", encoding="utf-8") as f:
            for line in f:
                if "\t" not in line:
                    continue
                head_raw, defn = line.rstrip("\r\n").split("\t", 1)
                primary, glosses = parse_ejdict_senses(defn)
                if not primary or not any(ord(c) > 127 for c in primary):
                    continue
                sense_count = len(glosses)
                # Handle comma-separated variants like "color,colour"
                heads = [h.strip() for h in head_raw.split(",") if h.strip()]
                for h in heads:
                    key = h.lower()
                    if not re.fullmatch(r"[a-z][a-z'-]*", key):
                        continue
                    is_poly = 1 if (sense_count >= 2 or key in POLYSEMOUS_CORE) else 0
                    if key not in entries:
                        entries[key] = ("", sense_count, primary, json.dumps(glosses, ensure_ascii=False), is_poly)

    cur.executemany(
        "INSERT OR REPLACE INTO dict_entries(lemma, pos, sense_count, primary_gloss, glosses_json, is_polysemous) VALUES (?, ?, ?, ?, ?, ?)",
        [(k, v[0], v[1], v[2], v[3], v[4]) for k, v in entries.items()],
    )

    # 3. Load idioms
    cur.executemany(
        "INSERT OR REPLACE INTO idioms(phrase, primary_gloss, glosses_json, is_polysemous, cefr_level) VALUES (?, ?, ?, ?, ?)",
        [
            (phrase.lower(), primary, json.dumps(glosses, ensure_ascii=False), poly, cefr)
            for phrase, primary, glosses, poly, cefr in CURATED_IDIOMS
        ],
    )

    cur.executescript(
        """
        CREATE INDEX idx_dict_lemma ON dict_entries(lemma);
        CREATE INDEX idx_freq_lemma ON word_freq(lemma);
        CREATE INDEX idx_idiom_phrase ON idioms(phrase);
        VACUUM;
        """
    )
    conn.commit()
    dict_cnt = cur.execute("SELECT COUNT(*) FROM dict_entries").fetchone()[0]
    freq_cnt = cur.execute("SELECT COUNT(*) FROM word_freq").fetchone()[0]
    idiom_cnt = cur.execute("SELECT COUNT(*) FROM idioms").fetchone()[0]
    conn.close()
    size_mb = output_path.stat().st_size / (1024 * 1024)
    print(f"Built {output_path}: dict_entries={dict_cnt}, word_freq={freq_cnt}, idioms={idiom_cnt}, size={size_mb:.2f} MB")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--ejdict-dir", default="raw_data/ejdict")
    ap.add_argument("--freq-file", default="raw_data/freq/en_50k.txt")
    ap.add_argument("--output", default="assets/en_ja_base.sqlite")
    args = ap.parse_args()
    build_db(Path(args.ejdict_dir), Path(args.freq_file), Path(args.output))


if __name__ == "__main__":
    main()
