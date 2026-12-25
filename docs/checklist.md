# What was checked, and how

Version 1.0.0. "Test" is checked by the computer on every change. "Wine" was run as a real Windows program on a server without a real Windows, with a played recording in place of a controller, and looked at. "PC" can only be confirmed on a real Windows PC with a real controller, and has not been yet.

| What | Test | Wine | Still open on a PC |
| --- | --- | --- | --- |
| Reading a DualShock 4 by cable and Bluetooth | A controller made of bytes, both ways, with lost and damaged packets (`crates/reader/tests/dualshock_4.rs`) | | Version 0.3.0 was used with a real one |
| Steering, slow and exact | Distances for seven kinds of push; the same at 125 to 1000 readings a second | Yes | How it feels |
| Nothing pulls while steering | 581 pushes that are no flicks | | How it feels |
| Jumping to things | Made-up people on five made-up screens; the pointer lands in the thing | Yes, in the app's own window and in a test window | Browsers, File Explorer, Settings, Office |
| No locking on to plain text | 70 useless things on model pages, none is a target | A test window that describes itself | The Claude window and other pages made of web parts |
| The thin line, and its switch | One pixel, under half solid, gone by itself | Yes | Over a see-through desktop |
| Clicks, dragging, scrolling, keys | All 37 keys go down and up as the key they are; clicks land on the right pixel | Yes, into a real text box | |
| Speak to type | What is shown for each state and each thing that is missing | The key is sent, the states are shown | Windows' voice typing itself |
| The guide | Done from start to end by a pretend person; Escape doesn't end it | Yes, with the real box for words | With your own controller |
| All five pages, sheets and switches | Every switch goes both ways; 2,400 random clicks, keys and turns; any size of window; the keyboard reaches everything | Yes, light and dark; minutes of random clicking | On an enlarged screen |
| Practice, and what it knows | Learning compared after 0, 2, 5 and 10 minutes | Yes | Your real numbers |
| Ready-made buttons, your own wheel | Kept in the file and read again | Yes | |
| Hop with the arrows, gliding pages, shaking | On made-up screens | Shaking: yes | How they feel |
| Moving a window by stick | | A real window moves, grows, leaves the full screen, is never lost | Programs that refuse a size |
| Laser dot | Follows the pointer, goes off again | Yes | |
| Sleeping light | Goes out once after 45 seconds, comes back once | | The light itself |
| Buttons for video, gestures, fast flicks | As before, now off at first | As before | Video sites |
| Games | Told apart by what Windows says about them | | Your games |
| Crash, hang, two crashes in a row | The guard's decisions | A copy that crashes on purpose: started again, then given up with a message | |
| Damaged or locked files | Damaged settings and learning are put aside; a locked folder is told | Yes | |
| Starting twice, starting with Windows | | Yes | |
| Light on the PC | Pictures are drawn only when something changes | Processor use at rest measured against 0.3.0 | With a real screen at 60 or 144 pictures a second |

Random input: thousands of rounds with random buttons, sticks, settings, screens, lost controllers and a PC that swallows keys. After each, no key is down and the pointer is on the screen.
