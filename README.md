# Controller app

Runs a Windows PC from a game controller. It is built in steps; this is
version 0, the typing test. The plan is the document "Run a whole PC from a
controller: the plan".

## How it fits together

| Part | Its one job |
| --- | --- |
| `crates/model` | The plain data every part agrees on, and every threshold (`tuning.rs`) |
| `crates/reader` | The only part that talks to controllers (SDL3) |
| `crates/motion` | Turns tilt into aiming; removes drift and trembling |
| `crates/keys` | Where each key of the on-screen keyboard sits |
| `crates/words` | Guesses words from swipes and presses |
| `crates/brain` | Decides what every press, tilt and swipe means |
| `crates/recorder` | Saves controller readings and plays them back |
| `crates/trial` | The typing test: order, scoring, results |
| `crates/screen` | Draws pages into a picture; decides nothing |
| `crates/pretend` | A pretend player, for tests only |
| `apps/typing-test` | Joins the parts: threads, window, files |
| `tools/build-words` | Makes the word list from public counts |
| `tools/package` | Makes the zip for Windows |

One reading's way through the app:

    controller -> reader -> motion -> brain -> text on the page
                                       |  ^
                                       v  |
                                    word guesser (its own thread)

`crates/model/tests/walls.rs` checks the walls on every test run: only the
reader may use the controller library, only the coming sender may type or
click, and the brain has no clock, no chance and no way out.

## Working on it

    cargo test                       everything, on Linux or Windows
    cargo clippy --all-targets       must be clean
    cargo mutants -p brain           breaks the code to see if tests notice
    tools/package/make-zip.sh out    the Windows zip, from Linux

The Windows build needs the Rust target `x86_64-pc-windows-gnu`, `mingw-w64`,
`cmake`, `jq` and `zip`.

To look into something odd, switch on "Save my movements", do it again, and
play the file: `typing-test --play "movements ....txt"`. Good recordings
belong in the tests.

To look at every page without a controller:

    SAVE_PAGES=/tmp cargo test -p typing-test every_page

## Libraries, and why each is here

| Library | For | Licence |
| --- | --- | --- |
| `sdl3-sys` 0.7.4 with SDL 3.4.22 | Reading controllers | Zlib |
| `winit` 0.30.13 | The window | Apache-2.0 |
| `softbuffer` 0.4.8 | Showing a finished picture | MIT/Apache-2.0 |
| `tiny-skia` 0.12.0 | Drawing shapes | BSD-3-Clause |
| `fontdue` 0.9.5 | Drawing letters | MIT/Apache-2.0/Zlib |
| `chrono` 0.4 | Today's date | MIT/Apache-2.0 |
| `proptest` 1.12.0 | Random input, tests only | MIT/Apache-2.0 |

`tools/package/licences.py` stops the packaging if a library arrives whose
licence would not allow both a free and a paid app.

Data: spellings from SCOWL, word counts from Google Books Ngrams (Creative
Commons Attribution 3.0), the font Inter (Open Font License). All allow a free
and a paid app, with their notices in `LICENCES.txt`. The test phrases are our
own.

The project itself has no licence yet. That is the owner's choice.
