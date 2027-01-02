"""Collect the licence texts of every library built into Kedvio.

    licenses.py            write assets/licenses.txt.gz, which `kedvio licenses` prints
    licenses.py --check    fail when a library or its licence text differs from that file

Run it after changing Cargo.lock. Writing needs the Rust toolchain's documentation, which holds the
notices of the standard library: rustup component add rust-docs
"""

import argparse
import gzip
import html.parser
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "assets/licenses.txt.gz"
TARGETS = ("aarch64-apple-darwin", "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu")
NAMES = re.compile(r"(licen[sc]e|copying|notice|unlicense|copyright)", re.IGNORECASE)
RULE = "=" * 80
# For a library that names the MIT licence but ships no copy of it.
MIT = """MIT License

Copyright (c) {holder}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""


def libraries():
    """Packages linked into the released program, without build tools and test helpers."""
    packages = {p["id"]: p for target in TARGETS for p in target_libraries(target)}
    return sorted(packages.values(), key=lambda package: (package["name"], package["version"]))


def target_libraries(target):
    command = ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target]
    data = json.loads(subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout)
    nodes = {node["id"]: node for node in data["resolve"]["nodes"]}
    seen, waiting = set(), [data["resolve"]["root"]]
    while waiting:
        current = waiting.pop()
        if current not in seen:
            seen.add(current)
            waiting += [
                dep["pkg"]
                for dep in nodes[current]["deps"]
                if any(kind["kind"] is None for kind in dep["dep_kinds"])
            ]
    seen.discard(data["resolve"]["root"])
    return [package for package in data["packages"] if package["id"] in seen]


def heading(package):
    return f"{package['name']} {package['version']} ({package['license'] or 'see below'})"


def texts(package):
    folder = pathlib.Path(package["manifest_path"]).parent
    # Vendored C code and copied modules keep their own licence further down.
    files = sorted(path for path in folder.rglob("*") if path.is_file() and NAMES.match(path.name)
                   and path.suffix.lower() in ("", ".txt", ".md") or
                   path.is_file() and re.match(r"(?i)licen[sc]e-", path.name))
    found = [path.read_text(errors="replace").strip() for path in files]
    if found:
        return found
    if package["license"] != "MIT":
        sys.exit(f"{heading(package)} ships no licence text; add it by hand")
    return [MIT.format(holder=", ".join(package["authors"]) or f"the {package['name']} authors")]


class Text(html.parser.HTMLParser):
    """The readable part of the standard library's notices."""

    def __init__(self):
        super().__init__()
        self.parts, self.hidden = [], 0

    def handle_starttag(self, tag, attrs):
        self.hidden += tag in ("style", "script", "head")
        if tag in ("p", "li", "h1", "h2", "h3", "h4", "pre", "br", "summary", "details"):
            self.parts.append("\n")

    def handle_endtag(self, tag):
        self.hidden -= tag in ("style", "script", "head")

    def handle_data(self, data):
        if not self.hidden:
            self.parts.append(data)


def standard_library():
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True)
    page = pathlib.Path(sysroot.stdout.strip()) / "share/doc/rust/COPYRIGHT-library.html"
    if not page.is_file():
        sys.exit(f"{page} is missing; run: rustup component add rust-docs")
    parser = Text()
    parser.feed(page.read_text())
    return re.sub(r"\n\s*\n+", "\n\n", "".join(parser.parts)).strip()


def collection():
    own = [(ROOT / name).read_text().strip() for name in ("LICENSE-MIT", "LICENSE-APACHE")]
    parts = [
        "Kedvio is released under the MIT or the Apache 2.0 license, whichever you prefer.",
        *own,
        "Kedvio contains these libraries, each under its own license.",
    ]
    packages, shared = libraries(), {}
    parts.append("\n".join(heading(package) for package in packages))
    for package in packages:
        if "MPL-2.0" in (package["license"] or ""):
            parts.append(f"Source for {heading(package)}\n"
                         f"https://crates.io/api/v1/crates/{package['name']}/{package['version']}/download")
        for text in texts(package):
            # The same licence is often wrapped differently; one copy is enough.
            shared.setdefault(" ".join(text.split()), (text, []))[1].append(heading(package))
    for text, users in shared.values():
        parts.append("\n".join(dict.fromkeys(users)) + "\n\n" + text)
    # Ends where the standard library starts. Its notices change with every Rust release, so the
    # check leaves them out.
    return f"\n\n{RULE}\n".join([*parts, "The Rust standard library\n\n"])


def write():
    OUTPUT.write_bytes(gzip.compress((collection() + standard_library() + "\n").encode(), 9, mtime=0))


def check():
    saved, wanted = gzip.decompress(OUTPUT.read_bytes()).decode(), collection()
    # The standard library's notices are far longer than this; less means they were cut off.
    if not saved.startswith(wanted) or len(saved) - len(wanted) < 10_000:
        sys.exit("assets/licenses.txt.gz is out of date; run scripts/release/licenses.py")
    print("Licence texts are up to date")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true")
    check() if parser.parse_args().check else write()
