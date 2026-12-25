# whisper.cpp 1.8.3 (MIT, see LICENSE)

The parts of [whisper.cpp](https://github.com/ggml-org/whisper.cpp) and ggml
that a CPU build for x86 needs, as they come in the crate `whisper-rs-sys`
0.15.0. One change: the line in `CMakeLists.txt` that writes a JavaScript
package file into the sources is taken out. Nothing else is ours.
