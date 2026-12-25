# Which licence

Until a file named `LICENSE` is here, the code can be read but not used by others. This is the owner's choice. The advice:

**MIT, if you want as many people as possible to use it and build on it.** It is one page. Anybody may use, change and even sell the code, as long as your name stays in it. Everything inside the app fits with it. It is the usual choice for a project that is shown in a video and hopes for helpers.

**GPL 3.0, if nobody should make a closed app out of it.** Whoever passes on a changed version has to pass on its code too. Everything inside the app fits with this as well. Some companies stay away from such code.

To take one: on GitHub, "Add file", "Create new file", name it `LICENSE`, and GitHub offers the text. Then change the last paragraph of the README, and set `license = "MIT"` (or `"GPL-3.0-only"`) in `Cargo.toml` under `[workspace.package]`.

This is not legal advice.
