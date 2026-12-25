# When something goes wrong

Every known way in which the app can fail, what it does by itself, what it says, and the way back. The words here are the words in the app: a test keeps them the same (`apps/controller/src/troubles.rs`).

One rule comes before all others: **whatever happens, no key and no mouse button stays down.** The app lets go of everything when a mode changes, when the controller goes away, when the PC is locked and when it ends. If the app itself crashes or hangs, a second small process, the guard, lets go for it.

## Shown in the window until it is solved

At the foot of every page, with a cross to put it away. What is wrong with speaking stands in the settings and in the guide instead, and in the line that opens when somebody wants to speak.

| What happens | What the app does | What it says | Way back |
| --- | --- | --- | --- |
| The part that reads controllers does not start | Goes on without a controller | Controllers can't be read | Start again |
| DS4Windows, reWASD, BetterJoy or JoyShockMapper runs | Works, but names the program | "… is running" | Close that program |
| Steam runs | Works; Steam takes controllers only when set up so. Told until it is put away once | Steam is running | |
| Windows doesn't describe the screen | Steers, clicks and scrolls without jumps | Jumping doesn't work right now | Start again |
| The settings file is no text | Keeps the settings from before | The settings file can't be read | Write a new one |
| A line in the settings file is wrong | Uses its last good value | A line in the settings file makes no sense | Open the file |
| The settings can't be written | Uses them until it closes | Your settings can't be saved | Open the folder |
| The file with what it learned is damaged | Keeps a copy and learns again | The file with what it learned was damaged | Open the folder |
| What it learns can't be written | Uses it until it closes | What it learns can't be saved | Open the folder |
| The app crashed or hung | The guard lets go of all keys and starts it once more | The app had a problem and started again | Open the folder |
| Windows refuses to start the app by itself | Leaves the switch off | Windows didn't let the app start by itself | |
| Another program uses Ctrl, Alt, Shift and P | Switching off with the controller still works | Ctrl, Alt, Shift and P belong to another program | |
| Windows is older than voice typing | Everything else works | This Windows is too old for voice typing | |
| There is no microphone | Looks again each time | No microphone found | Open its settings |
| Programs may not use the microphone | Looks again each time | Windows blocks the microphone | Open its settings |
| Online speech recognition is off | Looks again each time | Speech recognition is off in Windows | Open its settings |

## Said once, in a line that floats

| What happens | What the app does | What it says |
| --- | --- | --- |
| The controller goes away | Lets go of everything and waits for it | The controller is gone. Nothing is held down. |
| Bluetooth readings come with holes | Never jumps over a hole | The controller's signal is weak. Move closer, or use a cable. |
| The battery is at 20 and at 10 percent | Turns the light orange at 20 | The controller's battery is at 20 percent. |
| The window in front runs as administrator | Sends nothing that would be lost | This window runs as administrator, so Windows blocks the controller there. |
| The controller moved while it was measured | Keeps the old values | It moved, so nothing was changed. Please try again. |
| A game comes to the front | Stays out of its way | A game is in front, so the controller is left to it. |
| Windows goes on listening after it was told to stop | Says so instead of hiding it | Windows is still listening. Say "stop listening", or click its microphone. |
| "Scratch that" with nothing of the app's own to take back | Takes nothing back | There is nothing of mine to take back here. |
| A spoken command is asked for and Windows does the listening | Does not listen | Commands need speaking on this PC. Choose it under Settings, Speak to type. |

## Before there is a window

| What happens | What the app does |
| --- | --- |
| It is started twice | Shows the window of the one that runs |
| It crashes twice in a row | Is not started a third time, and a message names `crash.txt` |
| It can't start at all | A message says why in one sentence |

## Handled without a word

| What happens | What the app does |
| --- | --- |
| The PC is locked or sleeps | Lets go of everything, and comes back with it |
| A screen is added, removed or enlarged | Finds its place again |
| The Documents folder can't be written to | Uses the next folder that works |
| The notes for problems can't be written | Goes on without notes |
| A program does not answer when asked what it shows | Stops waiting after a moment; its window has no jumps |
| There is no memory for a picture | Leaves that picture out |
| Explorer restarts | Puts its icon back near the clock |
