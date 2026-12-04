#!/usr/bin/env python3
"""
Builds `GameProject-WindowsNoEditor_99_P.pak` from the unencrypted base
`GameProject-WindowsNoEditor.pak`, restoring all Collab, Expansion Mode
(03_SOZO Kaiji & 04_TAIKEN Touhou/Taiken), Special Mode (Story_02..07),
PlayStamp, and EventCollabo assets that the encrypted `_0_P.pak` patch hides.

Original `.pak` files are never modified; uninstalling simply deletes `_99_P.pak`.
"""

import hashlib
import os
import pathlib
import struct
import sys

DEFAULT_SRC_PAK = pathlib.Path(
    r"E:\IDACS5\App\DAC\WindowsNoEditor\GameProject\Content\Paks\GameProject-WindowsNoEditor.pak"
)
DEFAULT_OUT_DIR = (
    pathlib.Path(os.environ.get("LOCALAPPDATA", "."))
    / r"rea-initiald\runtimes\ta5\App\DAC\WindowsNoEditor\GameProject\Content\Paks"
)

KEYWORDS = (
    "expansion/",
    "special/",
    "specialclear/",
    "datatable/story/",
    "ui/datatable/select/story/",
    "ui/datatable/story/",
    "ui/select/mode/",
    "ui/select/story/",
    "datatable/event/",
    "playstamp/",
    "collabo",
    "toho",
    "mfg",
    "kaiji",
    "diva",
    "hotversion",
    "taiken",
    "sozo",
    "dragon",
    "maimai",
    "gotoubun",
)


def read_fstring(buf: bytes, off: int):
    ln = struct.unpack_from("<i", buf, off)[0]
    off += 4
    if ln < 0:
        s = buf[off : off + (-ln) * 2].decode("utf-16le").rstrip("\x00")
        return s, off + (-ln) * 2
    return buf[off : off + ln].decode("ascii", "ignore").rstrip("\x00"), off + ln


def write_fstring(s: str) -> bytes:
    b = s.encode("ascii") + b"\x00"
    return struct.pack("<i", len(b)) + b


def should_include(fname: str) -> bool:
    low = fname.lower()
    return any(k in low for k in KEYWORDS)


def main():
    src_pak = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_SRC_PAK
    out_dir = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else DEFAULT_OUT_DIR
    out_pak = out_dir / "GameProject-WindowsNoEditor_99_P.pak"

    if not src_pak.exists():
        print(f"ERROR: base pak not found: {src_pak}", file=sys.stderr)
        sys.exit(1)

    out_dir.mkdir(parents=True, exist_ok=True)

    with src_pak.open("rb") as f:
        f.seek(src_pak.stat().st_size - 221)
        footer_full = f.read(221)
        magic, ver, idx_off, idx_sz = struct.unpack_from("<IIQQ", footer_full, 17)
        if magic != 0x5A6F12E1 or ver != 8:
            raise RuntimeError(f"Unsupported pak format: magic={hex(magic)} ver={ver}")
        f.seek(idx_off)
        idx_data = f.read(idx_sz)

    off = 0
    mount, off = read_fstring(idx_data, off)
    count = struct.unpack_from("<I", idx_data, off)[0]
    off += 4

    entries = []
    for _ in range(count):
        fname, off = read_fstring(idx_data, off)
        meta_start = off
        pos, comp_sz, uncomp_sz, comp_method = struct.unpack_from("<QQQI", idx_data, off)
        off += 28
        sha1 = idx_data[off : off + 20]
        off += 20
        blocks = []
        if comp_method != 0:
            bc = struct.unpack_from("<I", idx_data, off)[0]
            off += 4
            for _ in range(bc):
                blocks.append(struct.unpack_from("<QQ", idx_data, off))
                off += 16
        flags = idx_data[off]
        off += 1
        cbs = struct.unpack_from("<I", idx_data, off)[0]
        off += 4
        meta_len = off - meta_start

        if should_include(fname):
            entries.append(
                (fname, pos, comp_sz, uncomp_sz, comp_method, sha1, blocks, flags, cbs, meta_len)
            )

    print(f"Packing {len(entries)} Collab/Expansion/Special assets into {out_pak}...")

    new_index = bytearray()
    new_index += write_fstring(mount)
    new_index += struct.pack("<I", len(entries))

    with src_pak.open("rb") as src, out_pak.open("wb") as dst:
        for fname, pos, comp_sz, uncomp_sz, comp_method, sha1, blocks, flags, cbs, meta_len in entries:
            new_pos = dst.tell()
            src.seek(pos)
            dst.write(src.read(meta_len + comp_sz))

            new_index += write_fstring(fname)
            new_index += struct.pack("<QQQI", new_pos, comp_sz, uncomp_sz, comp_method)
            new_index += sha1
            if comp_method != 0:
                new_index += struct.pack("<I", len(blocks))
                for bs, be in blocks:
                    new_index += struct.pack("<QQ", bs, be)
            new_index += struct.pack("<BI", flags, cbs)

        new_idx_off = dst.tell()
        dst.write(new_index)

        idx_sha1 = hashlib.sha1(new_index).digest()
        comp_table = bytearray(160)
        comp_table[0:4] = b"Zlib"
        footer = bytearray()
        footer += b"\x00" * 16  # EncryptionKeyGuid
        footer += b"\x00"       # bEncryptedIndex = false
        footer += struct.pack("<IIQQ", 0x5A6F12E1, 8, new_idx_off, len(new_index))
        footer += idx_sha1
        footer += comp_table
        assert len(footer) == 221
        dst.write(footer)

    print(f"Done! Wrote {out_pak.stat().st_size / 1024 / 1024:.1f} MB ({len(entries)} files)")


if __name__ == "__main__":
    main()
