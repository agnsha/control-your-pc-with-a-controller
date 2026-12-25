# Controller app

Use your whole Windows PC with a game controller. Point, click, scroll, jump from button to button with a flick of the stick, and speak to type. It is made for the DualShock 4. SDL also reads the DualSense, Xbox, Switch Pro and many other controllers; those have had less testing.

- **A small push is small.** The pointer goes slowly and exactly. Push to the edge and it hurries.
- **Flick to jump.** Flick the stick towards a button and let go. The pointer lands on it, and it learns how your thumb does that.
- **Speak to type.** One button starts Windows' own voice typing, or, after one download of 190 MB that you ask for, [whisper.cpp](https://github.com/ggml-org/whisper.cpp) on your own PC, with no internet and no account.
- **Everything else is off** until you want it: a quick wheel, a laser dot for talks, moving windows by stick, gliding pages and more.
- **The app sends nothing anywhere.** It goes online only to fetch the voice model from huggingface.co, and only when you click the button for it. What it learns is a small file of numbers on your PC. (Windows' own voice typing is Windows': it sends your voice to Microsoft.)

The first start shows you around, one thing at a time, on your own controller.

## Build it

You need [Rust](https://rustup.rs) 1.100 or newer, CMake and a C and C++ compiler (SDL and whisper.cpp are built from their source).

The Windows zip from Linux, which is how the releases are made:

    rustup target add x86_64-pc-windows-gnu
    sudo apt install mingw-w64 cmake jq zip python3
    tools/package/make-zip.sh out

On Windows, with the C++ build tools from Visual Studio, `cargo build --release -p controller` should do the same. Nobody has tried that yet, so tell us how it went.

Windows warns about programs without a paid signature. Click "More info" and "Run anyway".

## How it fits together

| Part | Its one job |
| --- | --- |
| `crates/model` | The plain data every part agrees on, and every number that was tuned (`tuning.rs`) |
| `crates/reader` | The only part that talks to controllers (SDL3) |
| `crates/motion` | Turns tilt into aiming; removes drift and trembling |
| `crates/brain` | Decides what every press, tilt and push means, and learns |
| `crates/targets` | Finds what can be clicked on the screen |
| `crates/sender` | The only part that types, clicks and moves the pointer or a window |
| `crates/screen` | Draws the window and what floats; decides nothing |
| `crates/desktop` | Windows, the icon near the clock, and news from Windows |
| `crates/guard` | Lets go of held keys when the app crashes or hangs |
| `crates/support` | Files, threads and recordings |
| `crates/recorder` | Saves controller readings and plays them back |
| `crates/keys`, `crates/words` | The keyboard on the screen, and guessing words from swipes |
| `crates/pretend` | A pretend player, for tests only |
| `apps/controller` | Joins the parts, on two processes |
| `tools/` | Makes the word list, trains the small network, makes the zip |

One reading's way through the app, all on the input thread:

    controller -> reader -> motion -> brain -> sender -> Windows
                                      ^  ^
                                      |  +-- word guesser (its own thread)
                                      +----- what is on the screen (its own thread)

Pictures are drawn on another thread, so nothing that moves on the screen ever makes the pointer wait. The program that is started first is only the guard: it runs the app as a second process, hears five times a second which keys are down, and lets go of them when the app goes quiet.

`crates/model/tests/walls.rs` checks the walls on every test run: only the reader may use the controller library, only the sender may type or click, the brain has no clock, no chance and no way out, and nothing goes online except the voice model's download.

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
| `proptest` 1.12.0 | Random input, tests only | MIT or Apache-2.0 |
| [Inter](https://rsms.me/inter/) | The letters | SIL Open Font License 1.1 |
| [Lucide](https://lucide.dev) | The icons | ISC, some MIT |
| [SCOWL](http://wordlist.aspell.net) | Spellings | Its own free licence |
| [Google Books Ngrams](https://books.google.com/ngrams) | How common words are | CC BY 3.0 |
| [Android in the Wild](https://arxiv.org/abs/2307.10088) by Google Research | 47,603 taps that trained the 86 numbers in `crates/targets/src/likely.txt` | CC BY 4.0 |

All of them allow free and paid use, with their notices. `tools/package/licences.py` puts those into the zip, and stops it if a library arrives whose terms do not fit. The taps themselves are not in this repository.

The names DualShock, DualSense, PlayStation, Xbox and Windows belong to their owners and only say what the app works with.

**The project itself has no licence yet**, so nobody else may use the code until its owner picks one. [docs/licence-choice.md](docs/licence-choice.md) compares two.
