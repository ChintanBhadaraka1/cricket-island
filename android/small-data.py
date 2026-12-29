#!/usr/bin/env python3
"""Makes a smaller copy of the text data in the library `icu_segmenter_data` and prints its folder.

It holds dictionaries of about 3 MB, to find words in Chinese, Japanese, Thai, Lao, Khmer and Burmese. Scores don't need
them, so they are replaced by a dictionary with a single word. Such text still shows; a long line of it may only break in
an odd place. ICU4X_DATA_DIR is the library's own way to use other data: ICU4X_DATA_DIR=$(small-data.py) cargo build ...
"""
import json, pathlib, re, shutil, subprocess

here = pathlib.Path(__file__).resolve().parent / "rust"
meta = subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1", "--manifest-path", here / "Cargo.toml"],
                      check=True, capture_output=True, text=True).stdout
packages = [p for p in json.loads(meta)["packages"] if re.fullmatch(r"icu_\w+_data", p["name"])]
to = here / "target" / "small-data"
done = to / "-".join(sorted(p["name"] + p["version"] for p in packages)).replace("icu_", "").replace("_data", "")
if not done.exists():
    shutil.rmtree(to, ignore_errors=True)
    for p in packages:
        shutil.copytree(pathlib.Path(p["manifest_path"]).parent / "data", to / p["name"])
    # Every package reads this file, and goes on with its own data.
    (to / "mod.rs").write_text('include!(concat!(env!("ICU4X_DATA_DIR"), "/", env!("CARGO_PKG_NAME"), "/mod.rs"));\n')
    changed = 0
    for file in (to / "icu_segmenter_data").glob("segmenter_dictionary_*"):
        def shorter(m):
            global changed
            if len(m[0]) < 5000:
                return m[0]
            changed += 1
            # A Char16Trie with the word "a" and the value 1: one unit to match, "a", and a final value
            return m[1] + r'(b"\x30\0\x61\0\x01\x80")'
        text = file.read_text(encoding="utf-8")
        file.write_text(re.sub(r'(from_bytes_unchecked\s*)\(b"(?:[^"\\]|\\.)*"\)', shorter, text, flags=re.S), encoding="utf-8")
    if changed < 2:
        raise SystemExit("The data looks different in this version; check small-data.py")
    done.touch()
print(to)
