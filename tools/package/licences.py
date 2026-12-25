"""Collects the licence of everything inside the Windows program.

Usage: python -I tools/package/licences.py > LICENCES.txt

Stops with an error if a library has a licence that is not on the list below,
so nothing that would forbid selling the app can slip in unnoticed.
"""

import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
# Each of these allows free and paid programs, as long as the text is included.
FINE = {
    "MIT", "Apache-2.0", "Zlib", "BSD-3-Clause", "BSD-2-Clause", "ISC", "0BSD", "Unlicense",
    "Unicode-3.0", "Apache-2.0 WITH LLVM-exception", "CC0-1.0", "BSL-1.0",
}


def allowed(expression: str) -> bool:
    """True if at least one offered choice consists of fine licences only."""
    text = expression.replace("/", " OR ").replace("(", " ").replace(")", " ")
    choices = [c.strip() for c in text.split(" OR ")]
    return any(all(p.strip() in FINE for p in c.split(" AND ")) for c in choices)


def main() -> None:
    # Windows would otherwise write in its old code page.
    sys.stdout.reconfigure(encoding="utf-8")
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked",
         "--filter-platform", "x86_64-pc-windows-msvc"],
        cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout)
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    queue = [i for i in meta["workspace_members"] if "/apps/" in i]
    seen = set()
    while queue:
        node = queue.pop()
        if node in seen:
            continue
        seen.add(node)
        for dep in nodes[node]["deps"]:
            # Test-only and build-only libraries are not inside the program,
            # except SDL itself, which is source code that a build step uses.
            if any(k["kind"] is None for k in dep["dep_kinds"]) or dep["name"] == "sdl3_src":
                queue.append(dep["pkg"])

    print("What is inside this program, and on what terms")
    print("==============================================\n")
    own = [
        ("Word list, spelling: SCOWL", ROOT / "crates/words/data/LICENCE-scowl.txt"),
        ("Font: Inter", ROOT / "crates/screen/fonts/OFL.txt"),
        ("Icons: Lucide", ROOT / "crates/screen/src/LICENCE-lucide.txt"),
        ("Speech to text: whisper.cpp and ggml", ROOT / "crates/hears/whisper.cpp/LICENSE"),
    ]
    print("Word list, how common words are: counted from the Google Books Ngram data,")
    print("English Fiction, version 20200217, by Google, https://books.google.com/ngrams,")
    print("used under the Creative Commons Attribution 3.0 licence,")
    print("https://creativecommons.org/licenses/by/3.0/. The counts were filtered to common")
    print("words, short forms like \"don't\" were rebuilt, and the result was rounded.\n")
    print("What people usually tap: 86 numbers, trained on Android in the Wild by Google")
    print("Research (Rawles and others, 2023), https://arxiv.org/abs/2307.10088, used under")
    print("the Creative Commons Attribution 4.0 licence,")
    print("https://creativecommons.org/licenses/by/4.0/. Only sizes and places of what was")
    print("on the screens were used, and none of the data itself is in here.\n")

    bad = []
    texts = {}
    for package in sorted((packages[i] for i in seen), key=lambda p: p["name"]):
        if package["source"] is None:
            continue
        name = f"{package['name']} {package['version']}"
        licence = package["license"] or "unknown"
        if not allowed(licence):
            bad.append(f"{name}: {licence}")
        print(f"{name}: {licence}")
        folder = pathlib.Path(package["manifest_path"]).parent
        files = [f for pattern in ("LICEN[SC]E*", "COPYING*", "SDL/LICENSE.txt",
                                         "SDL/src/hidapi/LICENSE-bsd.txt",
                                         "whisper.cpp/LICENSE") for f in folder.glob(pattern)]
        for file in sorted(set(files)):
            if file.is_file():
                texts.setdefault(file.read_text(encoding="utf-8", errors="replace").strip(), []).append(name)
    print("")
    for title, file in own:
        texts.setdefault(file.read_text(encoding="utf-8", errors="replace").strip(), []).append(title)
    for text, names in texts.items():
        print("-" * 78 + "")
        print(", ".join(dict.fromkeys(names)) + "\n")
        print(text.replace("", "") + "\n")
    if bad:
        sys.exit("Licences to check by hand first:\n" + "\n".join(bad))


main()
