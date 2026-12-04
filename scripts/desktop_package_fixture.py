"""Synthetic, unexecutable PE header for the package metadata checks."""

from struct import pack_into


def gui_executable_header() -> bytes:
    pe = 64
    optional = pe + 24
    size = 112
    data = bytearray(optional + size)
    data[0:2] = b"MZ"
    pack_into("<I", data, 60, pe)
    pack_into("<4sH", data, pe, b"PE\0\0", 0x8664)
    pack_into("<H", data, pe + 20, size)
    pack_into("<H", data, optional, 0x20B)
    pack_into("<H", data, optional + 68, 2)
    return bytes(data)
