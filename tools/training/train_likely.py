"""Train and compare the pointer priors. Requires NumPy.

python fetch_clicks.py clicks.jsonl.gz
python train_likely.py clicks.jsonl.gz [--save]

5,664 actions, 73 websites. Held-out first flicks (%) for phone vs web:
47.61 vs 49.68, 48.46 vs 50.68, 44.25 vs 47.43. See docs/pointer-lock-on.md.
Mind2Web (Deng and others, 2023, https://arxiv.org/abs/2306.06070), CC BY 4.0.
phone.txt is the original Android in the Wild baseline (Rawles and others,
2023, https://arxiv.org/abs/2307.10088, CC BY 4.0).
"""
import gzip
import json
import os
from pathlib import Path
import sys

os.environ["OPENBLAS_NUM_THREADS"] = "1"
import numpy as np

HIDDEN = 8
HERE = Path(__file__).resolve().parent


def load(path):
    screens = []
    with gzip.open(path, "rt") as f:
        for line in f:
            d = json.loads(line)
            boxes = np.array(d["boxes"], np.float32)
            assert 4 <= len(boxes) <= 400 and 0 <= d["want"] < len(boxes)
            assert (boxes[:, :2] >= 0).all() and (boxes[:, 2:4] >= 5).all()
            assert (boxes[:, :2] + boxes[:, 2:4] <= [1280.001, 720.001]).all()
            screens.append((d["task"], d["website"], boxes[:, :4], d["want"], boxes[:, 4]))
    return screens


def facts(px, edit):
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
    all_ += [np.log1p(row), np.log1p(column), np.log1p(same), edit]
    return np.stack(all_, 1).astype(np.float32)


def train(inputs, wanted, chosen, seed=1, epochs=25):
    dice = np.random.default_rng(seed)
    net = [dice.normal(0, 0.3, (inputs[0].shape[1], HIDDEN)), np.zeros(HIDDEN), dice.normal(0, 0.1, HIDDEN)]
    net = [a.astype(np.float32) for a in net]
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


def fit(inputs, wanted, seen, count):
    # Even the normalisation must not see a held-out site.
    whole = np.concatenate([inputs[i][:, :count] for i in seen])
    middle, spread = whole.mean(0, dtype=np.float64), whole.std(0, dtype=np.float64)
    middle, spread = middle.astype(np.float32), spread.astype(np.float32)
    scaled = [(x[:, :count] - middle) / spread for x in inputs]
    into, bias, out = train(scaled, wanted, seen.copy())
    return [a.round(5) for a in (middle, spread, into, bias, out)]


def score(model, x):
    middle, spread, into, bias, out = model
    scaled = (x[:, :len(middle)] - middle) / spread
    s = np.tanh(scaled @ into + bias) @ out
    return s - np.log(np.exp(s).mean())


def evaluate(screens, inputs, chosen, models):
    """Use identical simulated flicks and give tied ranks fractional credit."""
    dice = np.random.default_rng(11)
    right = np.zeros(len(models) + 1)
    top = np.zeros((2, len(right)))
    tries = 0
    for i in chosen:
        px, want = screens[i][2], screens[i][3]
        x, y, w, h = px.T
        middle = np.stack([x + w / 2, y + h / 2], 1)
        small = np.minimum(-np.minimum(np.log2(np.minimum(np.minimum(w, h) / 14, 1)), 0) * 0.35, 1)
        scores = np.stack([np.zeros(len(px))] + [score(m, inputs[i]) for m in models])
        target = scores[:, want, None]
        higher = (scores > target).sum(1)
        tied = (scores == target).sum(1)
        top += np.clip((np.array([[1], [5]]) - higher) / tied, 0, 1)
        opinion = np.clip(scores, -3, 3)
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
            right += np.argmin(cost - 0.8 * 0.35 * opinion, axis=1) == want
    return 100 * np.vstack([right / tries, top / len(chosen)]).T, tries


def main():
    screens = load(sys.argv[1])
    inputs = [facts(s[2], s[4]) for s in screens]
    wanted = [s[3] for s in screens]
    names = sorted({s[1] for s in screens})
    print(len(screens), "actions on", len({s[0] for s in screens}), "tasks in", len(names), "websites")
    np.random.default_rng(3).shuffle(names)
    rows = [np.fromstring(line, sep=" ", dtype=np.float32)
            for line in (HERE / "phone.txt").read_text().splitlines()]
    phone = [*rows[:2], np.stack(rows[2:-2]).T, *rows[-2:]]
    results = []
    for turn in range(3):
        held = set(names[turn::3])
        seen = np.array([i for i, s in enumerate(screens) if s[1] not in held])
        new = [i for i, s in enumerate(screens) if s[1] in held]
        models = [phone] + [fit(inputs, wanted, seen, n) for n in (7, 8)]
        table, tries = evaluate(screens, inputs, new, models)
        results.append(table)
        print(turn + 1, len(held), "sites", len(new), "actions", tries, "flicks")
        print("             flick  top-1  top-5 (%)")
        for name, row in zip(("none", "phone", "web", "web+text"), table):
            print(f"{name:10}", " ".join(f"{v:6.2f}" for v in row))
    if "--save" in sys.argv:
        results = np.array(results)
        if not ((results[:, 3] - results[:, 1] > [1, 0, 0]).all()
                and (results[:, 3, 0] > results[:, 2, 0]).all()):
            sys.exit("No clear win in every fold. Keeping the existing weights.")
        middle, spread, into, bias, out = fit(inputs, wanted, np.arange(len(screens)), 8)
        rows = [middle, spread, *into.T, bias, out]
        text = "\n".join(" ".join(f"{v:.5f}" for v in row) for row in rows)
        (HERE.parents[1] / "crates/targets/src/likely.txt").write_text(text + "\n")


if __name__ == "__main__":
    main()
