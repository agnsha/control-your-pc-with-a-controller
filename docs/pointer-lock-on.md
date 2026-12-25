# The pointer that locks on

The idea: the pointer does not only roam. It locks on to things that can be
clicked, typed into or scrolled, and the faster the stick is pushed, the
further away the target is.

## What it does

1. A push of the right stick has a speed. It is measured until the stick is
   nearly at the rim, or for 70 ms at most.
2. The speed gives a distance: 7 stick widths a second or slower means "the
   nearest thing", 45 or faster means 0.7 screen widths.
3. Of all targets within 42 degrees of the push, the one closest to that
   distance and that direction wins. Being off to the side costs 2.2 times as
   much as being too near or too far.
4. The pointer glides there in 80 ms, and the controller ticks. A click during
   the glide counts for the target.
5. Another flick goes on from there.

There is always a way to move freely:

- Hold the stick for longer than a quarter of a second.
- Hold L2 and tilt, or use the touchpad.
- Let go within 1.4 percent of the screen's width of something, and it settles
  on it. Further away it stays where it is.
- While something is dragged, nothing locks on.
- Switch it off in the menu of the icon near the clock.

All numbers are in `crates/model/src/tuning.rs`, under `lock_on`.

## Where the targets come from

Windows programs describe their contents for screen readers. `crates/targets`
asks for that description (Microsoft calls it UI Automation) on a thread of
its own:

- It looks at up to six windows on the screen the pointer is on, from the
  front to the back, and leaves out what is covered or off the screen.
- It looks again 0.12 s after a click or a new window, 0.15 s after scrolling
  has stopped, and every 0.7 s while the controller is in use. It rests at
  least twice as long as it worked.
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

- Made-up flicks at six speeds along a row of buttons: each faster one must
  land further away.
- Directions: nothing outside the 42 degrees is ever taken.
- Holding, letting go near and far from something, a second flick during a
  glide, a click during a glide, dragging, a worn stick, broken values.
- 1,500 runs of random buttons, sticks and targets: the pointer never leaves
  the screen, and no key stays down.
- 2,000 targets: 99 of 100 readings are decided in under 2 ms, checks included.
- Old looks are thrown away after scrolling; covered buttons are no targets.

Only on a real Windows PC:

- `cargo test -p targets -- --ignored` opens a window that describes itself
  and checks what is found and where.
- By hand: File Explorer, Settings, a browser, the taskbar, an open menu, two
  screens with different enlargement.
- The measure of success: 20 given buttons, once with locking on and once
  without. Locking on must be faster, with no more wrong clicks. If it is
  not, it is off from the start until it is.
