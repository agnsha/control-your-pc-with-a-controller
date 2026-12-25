# Working on it

Thank you for looking inside. This is what helps. What you need to build is in the [README](README.md).

## Before you send something

    cargo fmt --all
    cargo clippy --release --workspace --all-targets -- -D warnings
    cargo test --release --workspace --exclude sender --exclude desktop

None of this needs a controller. One test in `targets` opens a window for a few seconds.

The other tests type and click for real, so only run them if you touched those parts, and then leave mouse and keyboard alone for a minute:

    cargo test --release -p sender -p desktop
    cargo test --release -p targets -- --ignored

## Rules that a test or the compiler watches

- Only `reader`, `sender`, `desktop`, `targets` and `hears` may talk to the system. `crates/model/tests/walls.rs` fails otherwise.
- `brain` gets the time and the controller as plain data. So every decision can be played again.
- Nothing goes online, except the voice model's download when the person clicks for it (`crates/hears/src/get.rs`).
- No `unwrap`, `expect` or `panic` outside tests. A thing that can fail has an answer: see `docs/errors.md`. A new trouble goes into that table, and a test compares the table with the app.
- Every number that was tuned is in `crates/model/src/tuning.rs`, with its unit and its reason.

## Useful

    cargo test --release -p screen --lib -- --ignored
                 draws every page, light and dark, into \tmp on the current drive
                 (make that folder first)
    cargo test --release -p brain measure -- --nocapture
                 how often a flick finds the right thing, for made-up people
    controller --play FILE
                 plays a recording instead of a controller

## Words in the app

Short, whole sentences that say what to do. No jargon and no blame. If a button on the controller is named, use `ButtonNames`, so that somebody with an Xbox controller reads "A" and not "Cross".

## Telling about a problem

Say which controller, cable or Bluetooth, and what you did. The file "notes for problems.txt" in Documents, "Controller app", helps. It holds no names of windows and nothing you typed.
