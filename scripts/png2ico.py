"""Packs PNG files into a Windows .ico (PNG-compressed entries, Vista+).
usage: png2ico.py out.ico in16.png in32.png ...  (each PNG square, <= 256px)"""
import struct, sys

out, pngs = sys.argv[1], sys.argv[2:]
data = [open(p, "rb").read() for p in pngs]
sizes = [struct.unpack(">II", d[16:24])[0] for d in data]  # IHDR width
header = struct.pack("<HHH", 0, 1, len(data))
offset = 6 + 16 * len(data)
entries, blobs = b"", b""
for d, s in zip(data, sizes):
    entries += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(d), offset + len(blobs))
    blobs += d
open(out, "wb").write(header + entries + blobs)
