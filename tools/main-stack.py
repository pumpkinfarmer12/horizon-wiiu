#!/usr/bin/env python3
"""Gives the main thread of an RPX the stack a computer's has, or near it: 1 MiB. cargo-wiiu writes 64 KiB, and the
app draws the whole game on that thread. (A stack that is too small writes over other memory: nothing notices.)

usage: main-stack.py app.rpx   (changes it in place)"""
import struct
import sys
import zlib

CHECKSUMS, ABOUT = 0x80000003, 0x80000004
STACK = 0x2C  # in the section about the file

rpx = bytearray(open(sys.argv[1], "rb").read())
start, = struct.unpack_from(">I", rpx, 0x20)
each, count = struct.unpack_from(">HH", rpx, 0x2E)
sections = [struct.unpack_from(">10I", rpx, start + i * each) for i in range(count)]
(about, info), = [(i, s) for i, s in enumerate(sections) if s[1] == ABOUT]
(_, sums), = [(i, s) for i, s in enumerate(sections) if s[1] == CHECKSUMS]
at, size = info[4:6]
assert rpx[at:at + 2] == b"\xca\xfe" and not info[2], "not the file cargo-wiiu writes"
struct.pack_into(">I", rpx, at + STACK, 1 << 20)
struct.pack_into(">I", rpx, sums[4] + 4 * about, zlib.crc32(rpx[at:at + size]))
open(sys.argv[1], "wb").write(rpx)
