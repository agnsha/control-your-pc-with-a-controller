# The pointer that locks on

The idea: the pointer does not only roam. It locks on to things that can be
clicked, typed into or scrolled. How hard and how fast the stick is pushed says
how far away the wanted one is.

## What it does

A push of the right stick has a strength. It is made of how far the stick goes
and how fast, 45 to 55, both over their whole range. It is known as soon as the
stick stops rising or reaches the rim, after 90 ms at most.

1. **A small push stays.** Below 64 percent of the way (30 to 86, the slider
   "Stickiness") the pointer moves slowly and stops at the edge of the button
   it is on. Large things such as a page do not hold it.
2. **A clear push goes to another thing.** The strength says how far: the
   lightest means 0.028 screen widths, the hardest 0.72, and equal steps
   multiply the distance, as people judge it.
3. **The choice.** Every target gets a cost, and the cheapest wins. The parts
   add up, so it can always be said why something won:
   - how far it is off the direction; a hand is usually off by 0.13 radians,
   - how much nearer or further it is than the push asks for; usually off by
     a third,
   - more room for both when the thing itself is large,
   - 0.5 for a window that is not in front, 1.6 for a whole page, up to 1 for
     something tiny, 2 for something left a moment ago without a click,
   - and up to 1.2 less for habit.
4. The pointer glides there in 80 ms, the controller ticks, and a thin frame
   shows the place from the start of the glide. A click during the glide counts
   for the target.
5. **While the stick is held, changing the push changes the choice.** Pushing
   harder goes further, turning the stick goes round.
6. Held at the rim for about half a second (240 to 650 ms, by stickiness), the
   pointer moves freely, slower over buttons. Let go near something, and it
   settles there.
7. **A very fast flick**, straight up or down, opens the windows or the
   taskbar. "Very fast" is measured against this person's own fast pushes. A
   row that is closed again within 1.5 s counts as a mistake, and the next one
   has to be faster.

While something is dragged, or L2 is held, nothing locks on.

## What it learns

Only from clicks, and only numbers (`crates/brain/src/habits.rs`):

- how far off, and which way, this hand's flicks are: how the distance should
  be stretched, for light and for hard pushes, and how much each of the four
  directions should be turned,
- how often each thing is clicked, and what is usually clicked after what.

A program is known by a number made from its file name, a thing by a number
made from its kind, size and place in the window. No title and no text is read
or kept. It is one small file, "what it learned.txt", and "Forget what it
learned" deletes it.

## Measured

`cargo test -p brain measure -- --nocapture` compares the version of 0.2.2,
frozen in `lock_on/before.rs`, with this one. 60 made-up people, each with
their own strength, slant and shakiness, go to 12,000 things on five made-up
screens: a web page, a folder, the settings, a dialog and a video. The people
are drawn without looking at what either version expects, and are others than
those the numbers were tried on.

| | 0.2.2 | 0.3.0 |
| --- | --- | --- |
| Right thing with the first flick, places never clicked before | 21 % | 28 % |
| Within two flicks | 49 % | 64 % |
| First flick, after 20 clicks in places used again and again | 21 % | 59 % |
| After 60 such clicks | 21 % | 62 % |
| Flicks needed for one thing | 3.1 | 1.6 to 2.4 |
| Small unmeant pushes that left the button | 293 of 391 | 25 of 391 |
| Very fast flicks seen, after 30 pushes to learn the hand | | 88 % |
| Ordinary flicks mistaken for one | | 1 in 1,000 |

This says which version is better, not what a real thumb gets: people also see
the frame and correct a held push, and real screens differ. Most of the gain
comes from habits, so somebody who never goes to the same place twice gets
only the smaller part.

All numbers are in `crates/model/src/tuning.rs`, under `lock_on` and `habits`.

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
- The same push at 125 to 1000 readings a second reaches the same button.
- Small pushes stay, clear ones leave, less stickiness lets go sooner.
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
