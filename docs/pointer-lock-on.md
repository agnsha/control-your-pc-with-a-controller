# The pointer, and how it learns

## Steering

The right stick steers. A small push is slow and exact, and the speed grows with the push much more slowly at first than at the end. The pointer also starts gently, so that a short nudge is a short way. Only a stick that stays at the edge gets faster after a quarter of a second, to cross a large screen.

How far the pointer goes on a screen 1920 pixels wide, in simulation:

| Push | For | Version 0.3.0 | Version 1.0 |
| --- | --- | --- | --- |
| 70 % | 0.1 s | 197 pixels | 34 |
| 30 % | 0.3 s | 12 | 8 |
| 50 % | 0.3 s | 36 | 43 |
| 70 % | 0.3 s | 216 | 112 |
| 85 % | 0.3 s | 344 | 189 |
| All the way | 0.3 s | 495 | 285 |
| All the way | 1 s | 715 | 888 |

**There is no magnet while steering.** Nothing pulls at the pointer. Of 581 made-up pushes that were no flicks, 322 were drawn more than 24 pixels to something in 0.3.0, and none now. When the stick is let go and the pointer rests a tenth of a second very close to a button, the last few pixels (15 at most) are done for you. The slider "Magnet" makes that more or less, down to nothing.

## Jumping

A **flick** is out quickly and let go at once: a light one within 0.13 seconds, a full one within 0.23. How far the stick went says how far the pointer goes, together with how fast it was: light is near, full is far. With nothing there, the pointer takes one small step. Everything slower is steering, and nothing pulls at that. Then:

1. How hard and fast it was says how far: from 0.02 to 0.60 screen widths.
2. Every thing on the screen gets a cost, and the cheapest wins. The parts add up, so it can always be said why something won:
   - how far it is off the direction; a hand is usually off by 0.13 radians,
   - how much nearer or further it is than the flick asks for,
   - more room for both when the thing itself is large,
   - 0.5 for a window that is not in front, 1.6 for a whole page, something for being tiny, 2 for something left a moment ago without a click,
   - less for what this person often wants, and for what people in general want.
3. The pointer glides there in 80 milliseconds, the controller ticks, and a thin, faint line shows the place for a moment. A click during the glide already counts.

While something is dragged, or L2 is held, nothing jumps.

## What counts as a thing

Only what somebody can use: buttons, links, boxes to tick, tabs, lines in menus and lists that open something, and boxes for text. Windows programs describe themselves to screen readers, and the app asks for that description. Many programs also call plain text, the numbers of a list or a whole empty area "clickable". Those are sorted out (`crates/targets/src/judge.rs`): on model pages 18 of 70 useless things were targets in 0.3.0, and none are now.

## What it learns

Only from clicks, and only numbers (`crates/brain/src/habits.rs`):

- how this hand flicks: too short or too far, and how much it leans to a side. The first few flicks teach most,
- where this person goes: which kind of thing, in which part of a window, which very thing, and what usually comes next. Things that were jumped to and left count against,
- for each day, how many first jumps were right. The page "Practice" shows that.

A program is known by a number made from its file name, a thing by a number made from its kind, size and place or its hidden name. No title and no text is read or kept. It is one small file, "what it learned.txt", and "Forget" in the settings deletes it.

## The trained part

Before the app learns your habits, it uses 96 numbers in `crates/targets/src/likely.txt` to rank controls. It looks at height, shape, area, distance to the nearest neighbour, counts in the same row and column, the number of similar heights and whether you can type in the control. It sees no words or pictures.

We kept 5,664 actions from 1,007 tasks on 73 websites in [Mind2Web](https://huggingface.co/datasets/osunlp/Mind2Web) ([Deng and others, 2023](https://arxiv.org/abs/2306.06070), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). `tools/training/fetch_clicks.py` scales each page to 1,280 pixels wide and samples a 720-pixel-high view containing the chosen control. All candidates pass the same tag or role, size and nesting checks. Each view has 4 to 400 distinct controls.

Each fold tests on different websites withheld from training. The table gives percentages. Flicks use simulated direction and reach errors. Top-1 and top-5 rank the real choice without a flick, sharing credit equally across ties. With no network this is uniform guessing.

| Fold | Model | First flick | Top-1 | Top-5 |
| --- | --- | ---: | ---: | ---: |
| 1 | None | 45.45 | 5.46 | 26.94 |
| 1 | Phone | 47.61 | 6.79 | 34.11 |
| 1 | Web | 49.68 | 16.37 | 48.96 |
| 2 | None | 47.80 | 6.04 | 29.96 |
| 2 | Phone | 48.46 | 7.61 | 33.46 |
| 2 | Web | 50.68 | 14.72 | 49.11 |
| 3 | None | 43.67 | 5.04 | 24.95 |
| 3 | Phone | 44.25 | 6.38 | 26.66 |
| 3 | Web | 47.43 | 15.93 | 44.45 |

With geometry alone, the web model scored 48.78%, 49.54% and 46.18% on first flicks. The text-field flag helped in every fold. These are web tasks with estimated scroll positions. Native Windows controls and real controller movements may give different results.

## Was it worth it?

The first flick after so many minutes of use, in 100 tries. Made-up people, others than those the numbers were tuned on, each with a strength, a slant, a shakiness and a day's work of their own:

| Minutes | 0 | 2 | 5 | 10 |
| --- | --- | --- | --- | --- |
| Everybody, with the flicks of 1.0 | 15 | 34 | 35 | 40 |
| Everybody, now | 23 | 44 | 46 | 54 |
| People with a routine, with the flicks of 1.0 | 13 | 43 | 45 | 44 |
| People with a routine, now | 22 | 53 | 57 | 62 |
| The same, in programs that name their buttons | 22 | 68 | 70 | 77 |
| People who roam about, with the flicks of 1.0 | 17 | 17 | 28 | 31 |
| People who roam about, now | 23 | 24 | 34 | 40 |

Two in three of these people push the stick less far for something near, and the others always push to the rim. Things nearer than 150 pixels were right in 14 of 100 first flicks before anything was learned, and are now in 35. After 60 clicks in usual places it was 26, and is now 70.

The wish was that it knows after ten minutes where somebody wants to go. For people with a routine that is true about two times in three, and for others less often. Nobody's goals can be read from a stick alone. The second flick or a small push does the rest.

These numbers say which version is better, not what a real thumb gets.

A learning model with a weight for every fact, corrected after each click, was tried as well. It was right in 52.4 of 100 cases, and the present way of counting in 52.6. So the simpler one stayed.

**It is light:** one guess among 400 things takes 0.04 milliseconds, the network 0.9 milliseconds on another thread, and the file with everything learned from 60,000 clicks is 0.8 megabytes.

`cargo test -p brain measure -- --nocapture` measures all of this again. All numbers are in `crates/model/src/tuning.rs`, under `lock_on`, `moving` and `habits`.

## Where the targets come from

Windows programs describe their contents for screen readers. `crates/targets`
asks for that description (Microsoft calls it UI Automation) on a thread of
its own:

- It looks at up to six windows on the screen the pointer is on, from the
  front to the back, and leaves out what is covered or off the screen.
- It looks again 0.12 s after a click or a new window, 0.15 s after scrolling
  has stopped, and while the controller is in use: every 0.7 s, and every 1.5 s
  while each look finds the same as the one before. It rests at least twice
  as long as it worked. So something that appears by itself can take 1.5 s
  and a look to be noticed.
- Scrolling, or another window in front, throws the known targets away at
  once. A look that was still running is thrown away too.
- With no targets, the stick moves the pointer the usual way.

It gives exact places and kinds, needs no graphics card, and cannot mistake a
picture of a button for a button.

## An AI model that sees buttons

Some programs describe nothing: many games, some drawing and music programs,
remote desktops. Only there would a model that looks at the picture help. It
would be one more source of targets; the choosing stays the same.

The idea was a model with about a billion parameters. Compared on
25 December 2026, from what their makers publish:

| | About 1 to 3 billion parameters | Small detector |
| --- | --- | --- |
| What it does | Reads a request and points at one thing | Marks every button at once |
| Memory | At least 0.5 GB for each billion, squeezed to 4 bits | 7 to 110 MB files |
| Speed | OmniParser v2, with a small language model in it: 0.6 s a picture on a data centre card, 0.8 s on an RTX 4090 | RF-DETR Atto to Nano: 13 to 200 ms a picture on 4 processor cores, no graphics card |
| Fits a flick? | No | Yes, in the background |

So: a small detector, not a billion parameters. A flick asks "where are all
the buttons?", which is the small detector's whole job. Understanding words is
what the billion parameters are for, and nothing here asks for that.

Which one, given that the app may be free or paid:

| Model | Licence as published | Verdict |
| --- | --- | --- |
| UI-DETR-1 | MIT, made from RF-DETR | First choice to try. The sizes above are for smaller relatives, so its own speed has to be measured. |
| OmniParser v2 `icon_detect` | AGPL | No. A closed paid app could not include it. |
| Salesforce GPA-GUI-Detector | MIT on its page, but made from OmniParser's model and with Ultralytics' tools, both AGPL | Not without asking the makers or a lawyer. |
| Our own, trained from RF-DETR's small sizes | Depends on the pictures used | Best fit later, if the first choice is too slow. |

Not yet done: running any of them. That needs pictures from programs where the
description is missing, and a decision on whether these programs matter
enough. The first 20 looks after a start are noted in "notes for problems.txt"
with how much was found and how long it took, never with names or text, so
real use will show how often the description is missing.

Sources: the model pages of UI-DETR-1, microsoft/OmniParser-v2.0 and
Salesforce/GPA-GUI-Detector on Hugging Face, and Roboflow's article on
RF-DETR on processors without a graphics card.

## How it is tested

Without a controller and without Windows, on every change:

- Made-up flicks at several speeds along a row of buttons: each faster one must land further away.
- The same push at 125 to 1000 readings a second goes the same way.
- 581 pushes of every kind that are no flicks: nothing may pull at the pointer.
- Holding, letting go near and far from something, a second flick during a glide, a click during a glide, dragging, a worn stick, broken values.
- Thousands of runs of random buttons, sticks, targets and settings: the pointer never leaves the screen, and no key stays down.
- Old looks are thrown away after scrolling; covered buttons are no targets.

Only on a real Windows PC: File Explorer, Settings, a browser, the taskbar, an open menu, two screens with different enlargement, and above all how it feels in a hand.
