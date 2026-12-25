# Control your PC with a controller (CYPWAC)

A Windows app that lets you use your whole PC with a game controller: point, click, scroll, jump from button to button with a flick of the stick, and speak to type.

## What it does

- A small push of the stick moves the pointer slowly and exactly; a push to the edge hurries.
- Flick the stick towards a button and let go, and the pointer lands on it: a light flick goes near, a full one far. It learns how your thumb does that.
- Predicts your next click, shows it with a faint outline, and a right-stick press goes there.
- Speak to type. At first Windows' own voice typing does it. After one 190 MB download that you start yourself, Whisper does it on your PC, with no internet and no account, in English, Hindi and about 100 other languages. It needs a processor with AVX2 (most since 2013).
- Say a command: "open Chrome", "close tab", "volume down". It does nothing when it is not sure.
- Read aloud: hear the selected text, or what is under the pointer, in Windows' own voices.
- Quick menu on the PS or Home button: switch windows, open programs, and run any action without remembering a button.
- Hold actions: a button can do a second thing when it is held.
- Your own keyboard shortcuts on buttons.
- More actions to put on buttons, ready-made sets for browser, reading, slides and video, and other buttons for one program.
- Can also learn from your mouse, if you switch that on.
- Extras that are off until you want them: a slow pointer for tiny things, drag lock, the Windows magnifier, a quick wheel, a laser dot for talks, moving windows by stick, gliding pages, a keyboard on the screen with swipe typing.
- Stays out of the way while a game is in front.

The first start shows you around on your own controller.

## Download and first start

1. Get `controller-app.zip` from [Releases](https://github.com/agnsha/control-your-pc-with-a-controller/releases).
2. Extract it, connect the controller, and start "Controller app".
3. Windows may show "Windows protected your PC", because the program has no paid signature. Click "More info", then "Run anyway". If you would rather not, build it yourself (below).

To switch it off at any moment, hold Share and Options together for one second, or press Ctrl, Alt, Shift and P. `READ ME FIRST.txt` in the zip has the rest.

Close Steam and DS4Windows first. They can hide the controller or move the pointer a second time.

## Controllers

| Controller | Tested |
| --- | --- |
| DualShock 4 | Used for real by the author, over Bluetooth |
| DualSense, Xbox, Switch Pro and others | Not tried with real hardware. They are read through [SDL](https://libsdl.org), which knows them |

Tilt, touchpad and light need a controller that has them. Reports about other controllers are welcome.

## Privacy

- The app sends nothing anywhere. It goes online for one thing only: the voice model (190 MB from huggingface.co), once, and only when you click the button for it.
- With that model your voice stays on your PC. Until then "Speak to type" uses Windows' own voice typing, and that sends your voice to Microsoft.
- To find buttons, the app asks Windows what is on the screen (the same description screen readers get).
- What it learns is a small file of numbers in your Documents, in the folder "Controller app". It holds no titles and no typed text. "Forget" in the settings deletes it.
- Learning from the mouse is off until you switch it on.

## Build it from source (Windows)

You need [Rust](https://rustup.rs) 1.100 or newer, CMake, and the Visual Studio C++ Build Tools. SDL and whisper.cpp are built from source, so the first build takes some minutes.

    cargo build --release -p controller

The program is `target\release\controller.exe`. To make the zip as in a release:

    python tools\package\make-zip.py out

## How it fits together

| Part | Its one job |
| --- | --- |
| `crates/model` | The plain data every part agrees on, and every number that was tuned (`tuning.rs`) |
| `crates/reader` | The only part that talks to controllers (SDL3) |
| `crates/motion` | Turns tilt into aiming; removes drift and trembling |
| `crates/brain` | Decides what every press, tilt and push means, and learns |
| `crates/targets` | Finds what can be clicked on the screen |
| `crates/sender` | The only part that types, clicks and moves the pointer or a window |
| `crates/hears` | Turns speech into text on this PC |
| `crates/screen` | Draws the window and what floats; decides nothing |
| `crates/desktop` | Windows, the icon near the clock, and news from Windows |
| `crates/guard` | Lets go of held keys when the app crashes or hangs |
| `crates/support` | Files, threads and where readings come from |
| `crates/recorder` | Reads and writes recordings of controller readings |
| `crates/keys`, `crates/words` | The keyboard on the screen, and guessing words from swipes |
| `crates/pretend` | A pretend player, for tests only |
| `apps/controller` | Joins the parts, on two processes |
| `tools/` | Makes the word list, the pictures and the small network, and the zip |

One reading's way through the app, all on the input thread:

    controller -> reader -> motion -> brain -> sender -> Windows
                                      ^  ^
                                      |  +-- word guesser (its own thread)
                                      +----- what is on the screen (its own thread)

Pictures are drawn on another thread, so nothing that moves on the screen makes the pointer wait. The program that is started first is only the guard: it runs the app as a second process, hears five times a second which keys are down, and lets go of them when the app goes quiet.

## Read on

- [The pointer, and how it learns](docs/pointer-lock-on.md)
- [Every feature, ranked](docs/features.md)
- [When something goes wrong](docs/errors.md)
- [How the window is drawn, and why so](docs/drawing.md)
- [What was checked, and how](docs/checklist.md)
- [Working on it](CONTRIBUTING.md)

## What it is made of

| Part | For | Licence |
| --- | --- | --- |
| `sdl3-sys` 0.7.4 with SDL 3.4.22 | Reading controllers | Zlib |
| `tiny-skia` 0.12.0 | Drawing shapes | BSD-3-Clause |
| `ab_glyph` 0.2.33 | Drawing letters | Apache-2.0 |
| `windows` 0.62.2 | Talking to Windows | MIT or Apache-2.0 |
| [whisper.cpp](https://github.com/ggml-org/whisper.cpp) | Running the voice model | MIT |
| [Whisper](https://github.com/openai/whisper) model, downloaded separately | Voice typing | MIT |
| `proptest` 1.12.0 | Random input, tests only | MIT or Apache-2.0 |
| [Inter](https://rsms.me/inter/) | The letters | SIL Open Font License 1.1 |
| [Lucide](https://lucide.dev) | The icons | ISC, some MIT |
| [SCOWL](http://wordlist.aspell.net) | Spellings | Its own free licence |
| [Google Books Ngrams](https://books.google.com/ngrams) | How common words are | CC BY 3.0 |
| [Mind2Web](https://arxiv.org/abs/2306.06070) by Deng and others (2023) | 5,664 web actions that trained the 96 numbers in `crates/targets/src/likely.txt` | CC BY 4.0 |
| [Android in the Wild](https://arxiv.org/abs/2307.10088) by Google Research | Phone baseline in `tools/training/phone.txt` | CC BY 4.0 |

`tools/package/licences.py` puts the notices into the zip, and stops it if a library arrives whose terms do not fit. The clicks themselves are not in this repository.

The names DualShock, DualSense, PlayStation, Xbox, Switch and Windows belong to their owners and only say what the app works with.

## Licence

[MIT](LICENSE).
