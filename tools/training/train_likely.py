"""Trains the small network in crates/targets/src/likely.txt.

Usage: python3 train_likely.py TAPS.jsonl.gz [--save]
Needs: pip install numpy

The question: of all things on a screen, which one does somebody want? The
answer may only use what the app knows on a PC: sizes and places against each
other. No words, no pictures, and nothing about phones.

The training data is "Android in the Wild" by Google Research (Rawles and
others, 2023, https://arxiv.org/abs/2307.10088), CC BY 4.0.
"""
import collections
import gzip
import json
import pathlib
import sys

import numpy as np

HIDDEN = 8
NAMES = ["high", "wide", "size", "alone", "row", "column", "same"]


def load(path):
    screens = []
    for line in gzip.open(path, "rt"):
        d = json.loads(line)
        boxes = np.array(d["box"], np.float32).reshape(-1, 4)
        if not 4 <= len(boxes) <= 150:
            continue
        width, height = d["wh"]
        y, x, h, w = boxes.T
        px = np.stack([x * width, y * height, w * width, h * height], 1) * (412 / width)
        tap = np.array([d["tap"][1] * width, d["tap"][0] * height]) * (412 / width)
        dx = np.maximum(np.maximum(px[:, 0] - tap[0], tap[0] - px[:, 0] - px[:, 2]), 0)
        dy = np.maximum(np.maximum(px[:, 1] - tap[1], tap[1] - px[:, 1] - px[:, 3]), 0)
        far = np.hypot(dx, dy)
        near = np.where(far <= far.min() + 0.5)[0]
        if far.min() > 12:
            continue
        screens.append((d["ep"], d["act"], px, near[np.argmin(px[near, 2] * px[near, 3])], d["wh"]))
    return screens


def facts(px):
    """The same numbers as `likely.rs` works out."""
    x, y, w, h = px.T
    w, h = np.maximum(w, 2), np.maximum(h, 2)
    cx, cy = x + w / 2, y + h / 2
    usual = np.sort(h)[len(h) // 2]
    dx = np.maximum(0, np.abs(cx[:, None] - cx) - (w[:, None] + w) / 2)
    dy = np.maximum(0, np.abs(cy[:, None] - cy) - (h[:, None] + h) / 2)
    gap = (np.hypot(dx, dy) + np.eye(len(px)) * 1e6).min(1)
    row = (np.abs(cy[:, None] - cy) < usual * 0.5).sum(1) - 1
    column = (np.abs(x[:, None] - x) < usual * 0.25).sum(1) - 1
    same = (np.abs(h[:, None] - h) < usual * 0.15).sum(1) - 1
    all_ = [np.log(h / usual), np.log(w / h), np.log(w * h / usual**2) / 2, np.log1p(np.minimum(gap / usual, 50))]
    all_ += [np.log1p(row), np.log1p(column), np.log1p(same)]
    return np.stack(all_, 1).astype(np.float32)


def train(inputs, wanted, chosen, seed=1, epochs=10):
    dice = np.random.default_rng(seed)
    net = [dice.normal(0, 0.3, (len(NAMES), HIDDEN)), np.zeros(HIDDEN), dice.normal(0, 0.1, HIDDEN)]
    mean, square, step = [np.zeros_like(p) for p in net], [np.zeros_like(p) for p in net], 0
    for epoch in range(epochs):
        dice.shuffle(chosen)
        for start in range(0, len(chosen), 64):
            some = chosen[start : start + 64]
            x = np.concatenate([inputs[i] for i in some])
            counts = [len(inputs[i]) for i in some]
            whose, first = np.repeat(np.arange(len(some)), counts), np.cumsum([0] + counts[:-1])
            right = first + np.array([wanted[i] for i in some])
            hidden = np.tanh(x @ net[0] + net[1])
            score = hidden @ net[2]
            score = np.exp(score - np.maximum.reduceat(score, first)[whose])
            error = score / np.add.reduceat(score, first)[whose]
            error[right] -= 1
            error /= len(some)
            back = np.outer(error, net[2]) * (1 - hidden**2)
            step += 1
            for j, slope in enumerate([x.T @ back, back.sum(0), hidden.T @ error]):
                slope = slope + 3e-4 * net[j]
                mean[j] = 0.9 * mean[j] + 0.1 * slope
                square[j] = 0.999 * square[j] + 0.001 * slope**2
                rate = 3e-3 * (1 - 0.8 * epoch / epochs)
                net[j] -= rate * (mean[j] / (1 - 0.9**step)) / (np.sqrt(square[j] / (1 - 0.999**step)) + 1e-8)
    return net


def score(net, x):
    s = np.tanh(x @ net[0] + net[1]) @ net[2]
    return s - np.log(np.exp(s).mean())


def flicks(screens, inputs, chosen, net, weight):
    """Simulated flicks at what people really tapped: how often the first one
    is right with the rules alone, and with the network's opinion added."""
    dice = np.random.default_rng(11)
    right, tries = np.zeros(2), 0
    for i in chosen:
        px, want = screens[i][2], screens[i][3]
        x, y, w, h = px.T
        middle = np.stack([x + w / 2, y + h / 2], 1)
        small = np.minimum(-np.minimum(np.log2(np.minimum(np.minimum(w, h) / 14, 1)), 0) * 0.35, 1)
        opinion = np.clip(score(net, inputs[i]), -3, 3)
        for _ in range(3):
            at = dice.integers(len(px))
            way = middle - middle[at]
            far = np.hypot(*way.T) + 1e-3
            if at == want or far[want] < 20:
                continue
            angle = np.arctan2(way[:, 1], way[:, 0])
            toward = angle[want] + dice.normal() * 0.143
            reach = np.log(far[want]) + dice.normal() * 0.42
            off = np.abs((angle - toward + np.pi) % (2 * np.pi) - np.pi)
            across = (w * np.abs(way[:, 1]) + h * np.abs(way[:, 0])) / far
            along = (w * np.abs(way[:, 0]) + h * np.abs(way[:, 1])) / far
            unlikely = lambda by, hand, thing: by**2 / (hand**2 + thing**2) / 2 + np.log(np.hypot(hand, thing) / hand)
            cost = unlikely(off, 0.13, np.arctan(across * 0.15 / far))
            cost += unlikely(np.log(far) - reach, 0.42, along * 0.15 / far) + small
            cost[at] = 1e9
            tries += 1
            right += [np.argmin(cost) == want, np.argmin(cost - weight * opinion) == want]
    return 100 * right / tries, tries


def main():
    screens = load(sys.argv[1])
    inputs = [facts(s[2]) for s in screens]
    wanted = [s[3] for s in screens]
    print(len(screens), "taps on", len({s[0] for s in screens}), "tasks in", len({s[1] for s in screens}), "apps")
    whole = np.concatenate(inputs)
    middle, spread = whole.mean(0), whole.std(0)
    inputs = [(x - middle) / spread for x in inputs]
    apps = collections.Counter(s[1] for s in screens)
    names = sorted(a for a, count in apps.items() if count < 2000)
    np.random.default_rng(3).shuffle(names)
    # Three rounds, each with other apps that the network never sees.
    for turn in range(3):
        held = set(names[turn::3])
        seen = np.array([i for i, s in enumerate(screens) if s[1] not in held])
        new = [i for i, s in enumerate(screens) if s[1] in held]
        net = train(inputs, wanted, seen, seed=turn)
        surprise = np.mean([np.log(np.exp(score(net, inputs[i])).sum()) - score(net, inputs[i])[wanted[i]] for i in new])
        chance = np.mean([np.log(len(inputs[i])) for i in new])
        (rules, both), tries = flicks(screens, inputs, new, net, 0.8 * 0.35)
        print(f"{len(held)} new apps, {tries} flicks: first one right {rules:.1f} % with rules, {both:.1f} % with "
              f"the network too; surprise {surprise:.2f} against {chance:.2f} for guessing")
    if "--save" in sys.argv:
        net = train(inputs, wanted, np.arange(len(screens)), epochs=12)
        rows = [middle, spread, *net[0].T, net[1], net[2]]
        text = "\n".join(" ".join(f"{v:.4f}" for v in row) for row in rows)
        out = pathlib.Path(__file__).parents[2] / "crates/targets/src/likely.txt"
        out.write_text(text + "\n")
        print("saved", sum(len(r) for r in rows), "numbers")


main()
