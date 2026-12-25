"""python fetch_clicks.py OUT.jsonl.gz

Mind2Web (Deng and others, 2023, https://arxiv.org/abs/2306.06070), CC BY 4.0.
Reduce the training split (6 GB, one file at a time) to desktop control geometry.
Run again to resume.
"""
import gzip
import json
from pathlib import Path
import random
import re
import shutil
import sys
import time
from urllib.request import Request, urlopen

URL = "https://huggingface.co/datasets/osunlp/Mind2Web/resolve/main/data/train/"


def download(path):
    part = path.with_suffix(".part")
    if path.exists():
        return path
    for attempt in range(6):
        offset = part.stat().st_size if part.exists() else 0
        try:
            headers = {"Range": f"bytes={offset}-"} if offset else {}
            with urlopen(Request(URL + path.name, headers=headers), timeout=60) as response:
                if response.status == 200:
                    offset = 0
                end = offset + int(response.headers["Content-Length"])
                with part.open("ab" if offset else "wb") as f:
                    while chunk := response.read(262144):
                        f.write(chunk)
                    if f.tell() != end:
                        raise OSError("short download")
            part.replace(path)
            return path
        except OSError:
            if attempt == 5:
                raise
            time.sleep(2 ** attempt)


def tasks(f):
    decoder = json.JSONDecoder()
    buf = ""
    delimiter = "["
    while True:
        buf = buf.lstrip()
        if delimiter and buf:
            if buf.startswith("]") and delimiter == ",":
                return
            if not buf.startswith(delimiter):
                raise ValueError("invalid task list")
            buf = buf[1:].lstrip()
            delimiter = ""
        if buf and not delimiter:
            try:
                task, end = decoder.raw_decode(buf)
            except json.JSONDecodeError:
                pass
            else:
                yield task
                buf = buf[end:]
                delimiter = ","
                continue
        chunk = f.read(max(2**20, len(buf)))
        if not chunk:
            raise ValueError("incomplete task list")
        buf += chunk


TAGS = set("a button input select textarea option li summary".split())
ROLES = set("button link checkbox combobox listbox menuitem menuitemcheckbox menuitemradio "
            "option radio searchbox slider spinbutton switch tab textbox treeitem".split())


def wraps(outer, inner, container):
    a, b, c, d = outer
    x, y, w, h = inner
    return (x >= a - 1.5 and y >= b - 1.5 and x + w <= a + c + 1.5 and y + h <= b + d + 1.5
            and (container or w * h >= 0.6 * c * d))


def screen(action, dice):
    """Return [x, y, width, height, editable] boxes and the chosen index."""
    root = re.search(r'<html\b[^>]*?bounding_box_rect="([^"]+)"', action["raw_html"])
    pos = action["pos_candidates"]
    if not root or root[1].count(",") != 3 or len(pos) != 1:
        return
    _, _, width, height = map(float, root[1].split(","))
    if width <= 0:
        return
    scale = 1280 / width
    bottom = max(720, height * scale)
    boxes = {}
    wrappers = set()
    wanted = None
    for c in pos + action["neg_candidates"]:
        attr = json.loads(c["attributes"])
        tag, role = c["tag"], attr.get("role")
        if tag not in TAGS and role not in ROLES:
            continue
        rect = attr.get("bounding_box_rect", "")
        if not rect or rect.count(",") != 3:
            continue
        x, y, w, h = box = tuple(float(v) * scale for v in rect.split(","))
        if not (x >= 0 and y >= 0 and x + w <= 1280 and y + h <= bottom
                and w >= 5 and 5 <= h <= 720 and w * h <= 0.4 * 1280 * 720):
            continue
        edit = tag == "textarea" or role in ("textbox", "searchbox") or (
            tag == "input" and attr.get("type", "text") in
            ("text", "search", "email", "tel", "url", "password", "number"))
        if tag not in TAGS or tag == "li":
            wrappers.add(box)
        boxes[box] = boxes.get(box, False) or edit
        if c is pos[0]:
            wanted = box
    if wanted is None:
        return
    # Positives come separately, so use outer-first order independent of labels.
    kept = []
    for box in sorted(boxes, key=lambda b: (b[2] * b[3], b), reverse=True):
        if not boxes[box]:
            kept = [outer for outer in kept if boxes[outer] or not wraps(outer, box, outer in wrappers)]
        kept.append(box)
    if wanted not in kept:
        return
    _, y, _, h = wanted
    top = dice.uniform(max(0, y + h - 720), min(y, bottom - 720))
    visible = sorted(b for b in kept if top <= b[1] and b[1] + b[3] <= top + 720)
    if 4 <= len(visible) <= 400 and wanted in visible:
        return [[x, y - top, w, h, int(boxes[x, y, w, h])] for x, y, w, h in visible], visible.index(wanted)


def main(out):
    out.parent.mkdir(parents=True, exist_ok=True)
    parts = []
    for i in range(11):
        dice = random.Random(i)
        part = out.parent / f"{out.name}.{i}"
        parts.append(part)
        done = out.parent / f"{out.name}.{i}.done"
        path = out.parent / f"train_{i}.json"
        if not done.exists() or not part.exists():
            done.unlink(missing_ok=True)
            download(path)
            count = 0
            with path.open(encoding="utf8") as f, gzip.open(part, "wt") as dest:
                for task in tasks(f):
                    for n, action in enumerate(task["actions"]):
                        row = screen(action, dice)
                        if row:
                            boxes, want = row
                            data = dict(website=task["website"], task=task["annotation_id"],
                                        action=n, boxes=boxes, want=want, op=action["operation"]["op"])
                            print(json.dumps(data, separators=(",", ":")), file=dest)
                            count += 1
            print(i, count, "screens", flush=True)
            done.touch()
        path.unlink(missing_ok=True)
    tmp = out.with_suffix(".tmp")
    with tmp.open("wb") as dest:
        for part in parts:
            with part.open("rb") as f:
                shutil.copyfileobj(f, dest)
    tmp.replace(out)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
