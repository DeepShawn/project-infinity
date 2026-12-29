#!/usr/bin/env python3
"""Compile the player handbook for the native renderer. Standard library only."""
import argparse
from html.parser import HTMLParser
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "platforms/web/wiki.html"
BOOK = ROOT / "game/src/app/guide/book.txt"
PARENTS = {
    "section": {None}, "h2": {"section"}, "article": {"section"}, "h3": {"article"},
    "p": {"article", "details"}, "ol": {"article", "details"}, "ul": {"article"},
    "li": {"ol", "ul"}, "details": {"article"}, "summary": {"details"},
    "span": {"a"}, "strong": {"p", "li"}, "code": {"p"}, "a": {"li", "p"},
}


def plain(s):
    return re.sub(r"[ \t\r\n]+", " ", s).strip()


class Reader(HTMLParser):
    """Keep links and disclosure boundaries. Fail on unsupported article markup."""

    def __init__(self):
        super().__init__()
        self.stack = []
        self.rows = []
        self.anchors = set()
        self.links = set()
        self.headings = set()
        self.counter = None
        self.targets = []
        self.buf = ""

    def row(self, op, *fields):
        if any(not f or "\n" in f or "\r" in f or "\t" in f for f in fields):
            raise ValueError(f"Invalid {op} record")
        self.rows.append("\t".join((op, *fields)))

    def handle_starttag(self, tag, attrs):
        if not self.stack and tag != "section":
            return
        parent = self.stack[-1] if self.stack else None
        if parent not in PARENTS.get(tag, set()):
            raise ValueError(f"Unsupported {tag} in {parent}")
        data = dict(attrs)
        self.stack.append(tag)
        if tag in ("section", "article"):
            key = data.get("id", "")
            if not re.fullmatch("[a-z][a-z0-9-]*", key) or key in self.anchors or key in {"answer", "hint", "matches", "contents"}:
                raise ValueError(f"Invalid or duplicate address {key}")
            self.anchors.add(key)
            self.key, self.alias = key, plain(data.get("data-alias", ""))
        elif tag in ("ol", "ul"):
            self.counter = 0 if tag == "ol" and "stations" not in data.get("class", "").split() else None
        elif tag == "details":
            if "open" in data:
                raise ValueError("Hints and answers must start closed")
            self.note = "!" if "answer" in data.get("class", "").split() else "?"
            self.prompt = False
        elif tag == "a":
            self.href, self.begin = data["href"], len(self.buf)
        elif tag in ("h2", "h3", "summary", "li", "p"):
            self.buf = ""
            self.targets = []
            self.path = "path" in data.get("class", "").split()

    def handle_data(self, text):
        if not self.stack:
            return
        if self.stack[-1] in ("section", "article", "details", "ol", "ul"):
            if text.strip():
                raise ValueError(f"Uncontained text at {self.getpos()}")
        else:
            self.buf += text

    def handle_endtag(self, tag):
        if not self.stack:
            return
        if self.stack.pop() != tag:
            raise ValueError(f"Unmatched {tag}")
        text = plain(self.buf)
        if tag in ("h2", "h3"):
            if self.key in self.headings:
                raise ValueError("Duplicate heading")
            self.headings.add(self.key)
        if tag == "h2":
            self.row("S", self.key, text)
        elif tag == "h3":
            self.row("A", self.key, text, self.alias)
        elif tag == "span":
            self.buf += "　"
        elif tag == "a":
            label = plain(self.buf[self.begin:])
            if re.fullmatch(r"#[a-z][a-z0-9-]*", self.href):
                self.links.add(self.href[1:])
                self.targets.append(("L", self.href[1:], label))
            elif re.fullmatch(r"\./#w=[a-zA-Z0-9_-]{1,2048}", self.href):
                self.targets.append(("W", self.href[5:], label))
            elif self.href == "./?gpu=paper" and not self.begin and self.key == "softdraw":
                # The web-only launch control starts a separate game. The
                # article still gives the complete URL instructions in print.
                self.buf = ""
            else:
                raise ValueError(f"Unsupported link {self.href}")
        elif tag == "summary":
            if self.prompt:
                raise ValueError("Duplicate summary")
            self.prompt = True
            self.row(self.note, text)
        elif tag == "details":
            if not self.prompt:
                raise ValueError("Disclosure without summary")
            self.row("E")
        elif tag in ("li", "p"):
            if "details" in self.stack and not self.prompt:
                raise ValueError("Disclosure without summary")
            if tag == "li" and self.counter is not None:
                self.counter += 1
                text = f"{self.counter}. {text}"
            if len(self.targets) == 1 and text.startswith(self.targets[0][2]):
                # Turn a standalone link or a leading action into one clickable row.
                action = self.targets.pop()
                if action[0] == "L" and not re.match(r"^\d\d　", action[2]):
                    action = ("J", *action[1:])
                self.row(*action)
                text = text[len(action[2]):].strip()
            if text:
                self.row("R" if self.path else "P", text)
            for target in self.targets:
                self.row(*target)


def compile_book(html):
    reader = Reader()
    reader.feed(html)
    reader.close()
    if reader.stack or not reader.rows or reader.headings != reader.anchors or not reader.links.issubset(reader.anchors):
        raise ValueError("Incomplete handbook or unresolved chapter link")
    return "\n".join(reader.rows) + "\n"


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--check", action="store_true")
    text = compile_book(SOURCE.read_text("utf-8"))
    if args.parse_args().check:
        if BOOK.read_text("utf-8") != text:
            raise SystemExit("Native Wiki is stale. Run python3 tools/guide.py")
    else:
        BOOK.parent.mkdir(parents=True, exist_ok=True)
        BOOK.write_text(text, "utf-8", newline="\n")
    print(len(text.splitlines()), "records,", len(text.encode()), "UTF-8 bytes")


if __name__ == "__main__":
    main()
