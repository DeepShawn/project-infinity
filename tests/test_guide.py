"""The printed native handbook is a lossless, bounded view of the tested HTML."""
from unittest import TestCase
from tools.guide import BOOK, SOURCE, compile_book
from tools.guide_check import states_match, READ, BACK
import re


class Guide(TestCase):
    def test_native_book_is_current(self):
        html = SOURCE.read_text("utf-8")
        text = compile_book(html)
        self.assertEqual(BOOK.read_text("utf-8"), text, "Run python3 tools/guide.py")
        rows = [r.split("\t") for r in text.splitlines()]
        self.assertEqual([r[1] for r in rows if r[0] == "A"], re.findall(r'<article id="([^"]+)"', html))
        cards = re.findall(r'<a href="\./#w=([^"]+)"', html)
        # The destination must stay attached to the right exercise. A
        # missing card and an unrelated duplicate can have the same count.
        sections = []
        owner = None
        for row in rows:
            if row[0] == "A":
                owner = row[1]
            if row[0] == "W":
                sections.append(owner)
        self.assertEqual(sections, [
            "twins", "righting", "mail",
            "land", "parallax", "library", "fix", "inkwalk",
            "duet", "duet", "seal", "cast", "reef", "loom",
        ])
        # The invitation must be playable without opening the answer.
        # The second address contains the other player's choices.
        start = next(i for i, r in enumerate(rows) if r[:2] == ["A", "duet"])
        duet = [r[0] for r in rows[start + 1:]]
        duet = duet[:duet.index("A")]
        self.assertEqual([kind for kind in duet if kind in ("W", "!")], ["W", "!", "W"])
        self.assertLess(duet.index("W", duet.index("!") + 1), duet.index("E", duet.index("!")))
        self.assertEqual(len(set(cards)), len(cards))
        self.assertEqual([r[1] for r in rows if r[0] == "W"], cards)
        stations = [r[1] for r in rows if r[0] == "L" and re.match(r"^\d\d　", r[2])]
        self.assertEqual(len(set(stations)), 24)
        self.assertEqual(sum(r[0] == "!" for r in rows), html.count('<details class="answer">'))

    def test_titles_and_contents_survive_entities_and_nested_markup(self):
        test = '''<section id="new"><h2>星星</h2>
            <article id="track" data-alias="轨道 拍摄"><h3>观测</h3>
            <ol><li>等 <strong>A &amp; B</strong> 亮起。</li><li>去<a href="#new">星星</a>。</li></ol>
            <details class="answer"><summary>看结果</summary><p>两轨重合。</p></details>
            </article></section>'''
        rows = compile_book(test).splitlines()
        self.assertEqual(rows, [
            "S\tnew\t星星", "A\ttrack\t观测\t轨道 拍摄",
            "P\t1. 等 A & B 亮起。", "P\t2. 去星星。", "L\tnew\t星星",
            "!\t看结果", "P\t两轨重合。", "E",
        ])

    def test_broken_or_external_addresses_cannot_enter_the_guide(self):
        html = SOURCE.read_text("utf-8")
        for source, change in [
            ('id="home"', 'id="triangle"'),
            ('id="home"', 'id="answer"'),
            ('id="home"', 'id="跳转"'),
            ('<h3>三步回家</h3>', ''),
            ('<h3>三步回家</h3>', '<h3>三步回家</h3><h3>重复</h3>'),
            ('<strong>', '<img>'),
            ('<summary>', '<b>'),
            ('<strong>', '</code>'),
            ('href="#burn"', 'href="#gone"'),
            ('href="./#w=', 'href="https://example.com/#w='),
            ('href="./#w=', 'href="./#w=!'),
            ('<details class="answer">', '<details class="answer" open>'),
        ]:
            self.assertIn(source, html)
            with self.subTest(change=change), self.assertRaises(ValueError):
                compile_book(html.replace(source, change, 1))

    def test_window_receipt_checks_puzzle_and_position(self):
        good = {k: dict(page=key, depth=d, failed=False, marked=k in ("pinned", "reading"),
                        sheet=2 if k == "later" else 1, pages=2)
                for k, _, key, d in READ + BACK}
        good["guest"] = dict(mail=True, guest=True, test=True, lost=3)
        states_match(good)
        for step, change in [
            ("resume", dict(page="contents")), ("solution", dict(depth=0)),
            ("later", dict(sheet=1)), ("reading", dict(marked=False)),
            ("guest", dict(lost=4)), ("guest", dict(guest=False)),
            ("earlier", dict(pages=1)), ("clear", dict(failed=True)),
        ]:
            with self.subTest(step=step), self.assertRaises(ValueError):
                states_match({**good, step: {**good[step], **change}})
