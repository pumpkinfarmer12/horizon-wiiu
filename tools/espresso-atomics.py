#!/usr/bin/env python3
"""Works around the Wii U processor's bug with atomics, in an ELF built by the cafe toolchain.

Espresso's stwcx. (the store that ends every atomic operation) only works between cores if the
cache line is written back first (https://fail0verflow.com/blog/2014/console-hacking-2013-omake/);
Cafe OS's own locks do "dcbst; stwcx.". LLVM doesn't know the bug, so each stwcx. is replaced by a
branch to a stub with both instructions, which then branches back. The stubs go into the space the
app keeps for them in its code (the symbol espresso_stubs). No emulator has the bug.

usage: espresso-atomics.py app.elf   (changes it in place; running it again does nothing)
"""
import struct
import sys

SHF_EXECINSTR = 4


def main(path):
    elf = bytearray(open(path, "rb").read())
    assert elf[:6] == b"\x7fELF\x01\x02", "not a 32-bit big-endian ELF"
    (shoff,), (shentsize, shnum, _) = struct.unpack_from(">I", elf, 0x20), struct.unpack_from(">HHH", elf, 0x2E)
    sections = [struct.unpack_from(">IIIIIIIIII", elf, shoff + i * shentsize) for i in range(shnum)]
    area = None
    for (_, kind, _, _, off, size, link, _, _, entsize) in sections:
        if kind != 2:
            continue
        names = sections[link][4]
        for at in range(off, off + size, entsize):
            name, value, length = struct.unpack_from(">III", elf, at)
            if elf.startswith(b"espresso_stubs\0", names + name):
                area = (value, length)
    assert area and area[1], "the app keeps no space for stubs (espresso_stubs)"
    free, end = area[0], area[0] + area[1]
    patched = 0
    for (_, kind, flags, addr, off, size, *_) in sections:
        if kind != 1 or not flags & SHF_EXECINSTR or not addr <= free < addr + size:
            continue
        words = list(struct.unpack_from(f">{size // 4}I", elf, off))
        # Constants may sit between functions: a real one has a lwarx nearby.
        reach = 64
        for i, w in enumerate(words):
            if w & 0xFC0007FF != 0x7C00012D or area[0] <= addr + i * 4 < end:
                continue
            same = w & 0x001FF800
            assert any(v & 0xFC0007FE == 0x7C000028 for v in words[max(0, i - reach):i + reach]), \
                f"stwcx. without a lwarx at {addr + i * 4:#x}"
            at, here = free, addr + i * 4
            assert at + 12 <= end, "too many atomics: make espresso_stubs larger"
            jump = lambda a, b: 0x48000000 | ((b - a) & 0x03FFFFFC)
            assert abs(at - here) < 1 << 25
            words[i] = jump(here, at)
            s = (at - addr) // 4
            words[s:s + 3] = [0x7C00006C | same, w, jump(at + 8, here + 4)]
            free += 12
            patched += 1
        struct.pack_into(f">{len(words)}I", elf, off, *words)
    open(path, "wb").write(elf)
    print(f"{patched} atomics patched, {(end - free) // 12} stubs left")


main(sys.argv[1])
