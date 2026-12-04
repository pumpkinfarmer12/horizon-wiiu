#!/usr/bin/env python3
"""Takes the builder's folders out of a built ELF: the compiler puts source paths into panic messages, and a
home folder is usually named after somebody. As many other letters go in their place, so nothing moves.

usage: hide-home.py app.elf [strict]   (changes it in place; strict: fails if a name is left)"""
import os
import sys

home = os.path.expanduser("~")
repo = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
folders = [home, repo] + [os.environ[name] for name in ("CARGO_HOME", "RUSTUP_HOME") if os.environ.get(name)]
data = open(sys.argv[1], "rb").read()
found = 0
# The longest first: the repository is often inside the home folder.
for path in sorted({*folders, *map(os.path.realpath, folders)}, key=len, reverse=True):
    old = path.encode()
    if len(old) < 5:
        continue  # "/" or "/root": nobody's name
    found += data.count(old)
    data = data.replace(old, (b"/build" + b"-" * len(old))[:len(old)])
open(sys.argv[1], "wb").write(data)
print(f"{found} of the builder's paths hidden")
# The name on its own would be as bad; short ones are in any program by chance.
name = os.path.basename(home).lower().encode()
left = data.lower().count(name) if len(name) > 5 else 0
if left:
    print(f"warning: your user name ({len(name)} letters) is still in {sys.argv[1]} {left} times; look before sharing it", file=sys.stderr)
    sys.exit("strict" in sys.argv[2:])
