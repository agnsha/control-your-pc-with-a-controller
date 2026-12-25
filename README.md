# Controller app

Runs a Windows PC from a game controller. It is built in steps. Version 0 was
the typing test; from 0.2 on it runs the whole PC, and 0.3 has a window of its
own. The plan is the document "Run a whole PC from a controller: the plan".
`docs/pointer-lock-on.md` describes the pointer that locks on to buttons, and
`docs/features.md` ranks everything else.

## How it fits together

| Part | Its one job |
| --- | --- |
| `crates/model` | The plain data every part agrees on, and every threshold (`tuning.rs`) |
| `crates/reader` | The only part that talks to controllers (SDL3) |
| `crates/motion` | Turns tilt into aiming; removes drift and trembling |
| `crates/keys` | Where each key of the on-screen keyboard sits |
| `crates/words` | Guesses words from swipes and presses |
| `crates/brain` | Decides what every press, tilt and swipe means |
| `crates/sender` | The only part that types, clicks and moves the pointer |
| `crates/targets` | Finds the buttons on the screen |
| `crates/desktop` | The app's window, what floats, the tray icon, and news from Windows |
| `crates/guard` | Lets go of held keys when the app crashes or hangs |
| `crates/support` | Files, threads and recordings, for both apps |
| `crates/recorder` | Saves controller readings and plays them back |
| `crates/trial` | The typing test: order, scoring, results |
| `crates/screen` | Draws pages into a picture; decides nothing |
| `crates/pretend` | A pretend player, for tests only |
| `apps/controller` | The app: joins the parts, on two processes |
| `apps/typing-test` | The typing test: threads, window, files |
| `tools/build-words` | Makes the word list from public counts |
| `tools/package` | Makes the zip for Windows |

One reading's way through the app, all on the input thread:

    controller -> reader -> motion -> brain -> sender -> Windows
                                      ^  ^
                                      |  +-- word guesser (its own thread)
                                      +----- targets on screen (its own thread)

The desktop thread draws what floats and watches for another window, a game,
a lock or sleep. The program that is started first is only the guard: it runs
the app as a second process, hears five times a second which keys are down,
and lets go of them when the app goes quiet. After a crash it starts the app
once more.

`crates/model/tests/walls.rs` checks the walls on every test run: only the
reader may use the controller library, only the sender may type or click, the
brain has no clock, no chance and no way out, and nothing goes online.

## Working on it

    cargo test                       everything, on Linux or Windows
    cargo clippy --all-targets       must be clean
    cargo test --target x86_64-pc-windows-gnu -p sender
                                     real clicks and typing, on Windows or Wine
    cargo test -p reader --test dualshock_4
                                     a DualShock 4 made of bytes, by cable and
                                     over Bluetooth, on Linux
    cargo test -p brain measure -- --nocapture
                                     how often a flick finds the right thing
    cargo test -p screen --lib -- --ignored
                                     writes every page and picture to /tmp
    cargo mutants -p brain           breaks the code to see if tests notice
    tools/package/make-zip.sh out    the Windows zip, from Linux

The Windows build needs the Rust target `x86_64-pc-windows-gnu`, `mingw-w64`,
`cmake`, `jq` and `zip`.

To look into something odd, switch on "Save my movements", do it again, and
play the file: `typing-test --play "movements ....txt"`, or
`controller --play FILE` to let it loose on the real desktop. Good recordings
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
| `windows` 0.62.2 | Talking to Windows | MIT/Apache-2.0 |
| `chrono` 0.4 | Today's date | MIT/Apache-2.0 |
| `proptest` 1.12.0 | Random input, tests only | MIT/Apache-2.0 |

`tools/package/licences.py` stops the packaging if a library arrives whose
licence would not allow both a free and a paid app.

Data: spellings from SCOWL, word counts from Google Books Ngrams (Creative
Commons Attribution 3.0), the font Inter (Open Font License). All allow a free
and a paid app, with their notices in `LICENCES.txt`. The test phrases are our
own.

The project itself has no licence yet. That is the owner's choice.
