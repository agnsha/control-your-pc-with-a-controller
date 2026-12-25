# How the window is drawn, and why so

The app draws every pixel of its window and of what floats itself, with the processor, in `crates/screen`.

## What else was possible

| Way | For it | Against it |
| --- | --- | --- |
| A web page in a window (WebView2, Electron, Tauri) | Animations are easy to write | 100 to 300 MB of memory for an app that is there all day, a browser that may be missing or old, and a second language |
| Windows' own drawing (Direct2D, DirectComposition) | The graphics card does the work | Needs far more code that only runs on Windows, so pictures could not be checked on every change |
| A ready library (egui, Slint, Iced) | Buttons are there already | Each looks like itself, brings a graphics card layer, and cannot draw the see-through things over other windows |
| **Drawing it ourselves** | One small part draws the window, the wheel, the signs and the icon. Every test draws the same pixels as the app. No graphics card needed | We had to write it: about 2,500 lines |

The way was open because the pages are simple: rounded shapes, letters, icons, soft shadows.

## Why it is still smooth

- Shapes and shadows are worked out once and kept.
- A picture is compared with the one before, shape by shape. Only the places that changed are drawn again, on up to four threads, and only those are sent to Windows.
- When nothing moves, nothing is drawn. The app then sleeps.
- While something moves, `DwmFlush` waits for the screen. On screens above 90 pictures a second every second one is left out.

Measured on four cores of a server, pages changing all the time (`cargo test -p screen --release speed -- --ignored --nocapture`):

| Window | Half of the pictures | 95 of 100 | The slowest |
| --- | --- | --- | --- |
| 1040 by 716, a usual screen | 0.8 ms | 6.3 ms | 17.5 ms |
| 1560 by 1074, enlarged to 150 % | 1.0 ms | 11 ms | 14 ms |
| 2080 by 1432, enlarged to 200 % | 1.3 ms | 18 ms | 24 ms |

A smooth picture has 16.7 ms. So at 200 % a page change may miss a picture here and there.

## The rules for movement

They follow Emil Kowalski's way of thinking about interfaces.

- What people do a hundred times a day does not move: keys on the keyboard, the pointer, words on a sign.
- Everything else moves for a reason: a button gives way, a sheet comes from where it belongs, a page's parts arrive a few hundredths of a second after each other.
- Things come in within a quarter of a second and leave faster. Nothing starts from size zero.
- Springs, so that a change of mind halfway goes on from where it is.
- Nothing loops. Three small bars dance for four seconds when Windows begins to listen, then they rest.
- With "Less movement", here or in Windows, things fade and no longer slide.
- Drawing has a thread of its own. The pointer never waits for a picture.
