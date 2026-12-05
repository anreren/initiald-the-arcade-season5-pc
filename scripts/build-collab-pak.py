#!/usr/bin/env python3
"""
Builds `GameProject-WindowsNoEditor_99_P.pak` from the unencrypted base
`GameProject-WindowsNoEditor.pak`:

1. Restores all `IND/Expansion/` assets (`03_SOZO` Kaiji + `04_TAIKEN` Touhou/Taiken)
   that the encrypted `_0_P.pak` patch hides.
2. Restores Collab/Special DataTables, Textures, Audio, and Effects while NEVER
   overwriting Season 5 core `WBP_*` / `BP_*` widgets outside `IND/Expansion/`
   (preventing `SetDriverSupportMissionPanelTexture` mismatches with `_0_P.pak`).
3. Patches `DT_StoryTypeData.uexp` inside `_99_P.pak` so `Story_02` (MF Ghost),
   `Story_04` (Touhou 1), `Story_05` (Project DIVA), and `Story_06` (Hot Version)
   have visible `DisplayNo` (3..6 instead of 99) in the Single Story menu.

Original `.pak` files are never modified; uninstalling simply deletes `_99_P.pak`.
"""

import hashlib
import os
import pathlib
import struct
import sys
import zlib

DEFAULT_SRC_PAK = pathlib.Path(
    r"E:\IDACS5\App\DAC\WindowsNoEditor\GameProject\Content\Paks\GameProject-WindowsNoEditor.pak"
)
DEFAULT_OUT_DIR = (
    pathlib.Path(os.environ.get("LOCALAPPDATA", "."))
    / r"rea-initiald\runtimes\ta5\App\DAC\WindowsNoEditor\GameProject\Content\Paks"
)

SAFE_KEYWORDS = (
    "datatable/story/",
    "datatable/event/",
    "datatable/special/",
    "specialclear/",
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

DT_STORY_TYPE_UEXP = "GameProject/Content/IND/DataTable/Story/Tables/DT_StoryTypeData.uexp"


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
    # Always include everything under IND/Expansion/ (03_SOZO Kaiji, 04_TAIKEN, Common)
    if "ind/expansion/" in low:
        return True
    # Never overwrite core Season 5 Blueprints / Widgets outside IND/Expansion/
    base = low.rsplit("/", 1)[-1]
    if base.startswith(("wbp_", "bp_", "bpc_", "bpl_", "bpvm_")):
        return False
    return any(k in low for k in SAFE_KEYWORDS)


def patch_dt_story_type_uexp(raw: bytes, uasset_raw: bytes) -> bytes:
    """Changes ONLY the `DisplayNo` IntProperty from 99 -> 3, 4, 5, 6 for Story_02 (MFG),
    Story_04 (Toho), Story_05 (Diva), and Story_06 (Hot Version) so all appear in Single Story."""
    # Read FName table from DT_StoryTypeData.uasset to match exact DisplayNo + IntProperty pair
    _, _, _, _, _, cc = struct.unpack_from("<iiiiii", uasset_raw, 0)
    o = 24 + cc * 20 + 4
    _, o = read_fstring(uasset_raw, o)
    _, name_cnt, name_off = struct.unpack_from("<III", uasset_raw, o)
    names = []
    p = name_off
    for _ in range(name_cnt):
        s, p = read_fstring(uasset_raw, p)
        p += 4
        names.append(s)
    disp_idx = names.index("DisplayNo")
    st_idx = names.index("StoryType")
    dg_idx = names.index("DriverGrade")
    int_idx = names.index("IntProperty")
    lt_special_idx = names.index("EStoryLimitedTime::Special")
    lt_normal_idx = names.index("EStoryLimitedTime::Normal")

    buf = bytearray(raw)
    # 1. Unhide DisplayNo 99 -> 3, 4, 5, 6
    pat_disp = struct.pack("<QQIIBi", disp_idx, int_idx, 4, 0, 0, 99)
    pos = 0
    next_disp = 3
    patched_disp = 0
    while True:
        idx = buf.find(pat_disp, pos)
        if idx == -1:
            break
        struct.pack_into("<i", buf, idx + 25, next_disp)
        next_disp += 1
        patched_disp += 1
        pos = idx + len(pat_disp)

    # 2. Remove impossible LockDisplay/LockSelect requirement StoryType=99 -> 0
    pat_st = struct.pack("<QQIIBi", st_idx, int_idx, 4, 0, 0, 99)
    pos = 0
    patched_st = 0
    while True:
        idx = buf.find(pat_st, pos)
        if idx == -1:
            break
        struct.pack_into("<i", buf, idx + 25, 0)
        patched_st += 1
        pos = idx + len(pat_st)

    # 3. Also unlock Bunta Challenge (DriverGrade 19 -> 0) immediately
    pat_dg = struct.pack("<QQIIBi", dg_idx, int_idx, 4, 0, 0, 19)
    pos = 0
    patched_dg = 0
    while True:
        idx = buf.find(pat_dg, pos)
        if idx == -1:
            break
        struct.pack_into("<i", buf, idx + 25, 0)
        patched_dg += 1
        pos = idx + len(pat_dg)

    # 4. Change EStoryLimitedTime::Special -> EStoryLimitedTime::Normal so Story_02..07
    # are always visible in Single Story without needing to beat Main Story or run SpecialMode
    pat_lt = struct.pack("<Q", lt_special_idx)
    rep_lt = struct.pack("<Q", lt_normal_idx)
    pos = 0
    patched_lt = 0
    while True:
        idx = buf.find(pat_lt, pos)
        if idx == -1:
            break
        buf[idx : idx + 8] = rep_lt
        patched_lt += 1
        pos = idx + 8

    print(
        f"  Patched DT_StoryTypeData.uexp: DisplayNo({patched_disp}), "
        f"LockStoryType({patched_st}), BuntaGrade({patched_dg}), LimitedTime({patched_lt})"
    )
    return bytes(buf)


def decompress_entry(src, pos, comp_method, blocks, uncomp_sz, meta_len) -> bytes:
    if comp_method == 0:
        src.seek(pos + meta_len)
        return src.read(uncomp_sz)
    out = bytearray()
    for bs, be in blocks:
        src.seek(pos + bs)
        out += zlib.decompress(src.read(be - bs))
    return bytes(out)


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

    print(f"Packing {len(entries)} safe Collab/Expansion/Story assets into {out_pak}...")

    new_index = bytearray()
    new_index += write_fstring(mount)
    new_index += struct.pack("<I", len(entries))

    dt_uasset_entry = next(
        (e for e in entries if e[0].endswith("DT_StoryTypeData.uasset")), None
    )

    with src_pak.open("rb") as src, out_pak.open("wb") as dst:
        dt_uasset_raw = (
            decompress_entry(src, dt_uasset_entry[1], dt_uasset_entry[4], dt_uasset_entry[6], dt_uasset_entry[3], dt_uasset_entry[9])
            if dt_uasset_entry
            else None
        )

        for fname, pos, comp_sz, uncomp_sz, comp_method, sha1, blocks, flags, cbs, meta_len in entries:
            new_pos = dst.tell()
            if fname.endswith("DT_StoryTypeData.uexp") and dt_uasset_raw is not None:
                raw_uexp = decompress_entry(src, pos, comp_method, blocks, uncomp_sz, meta_len)
                patched = patch_dt_story_type_uexp(raw_uexp, dt_uasset_raw)
                p_sha1 = hashlib.sha1(patched).digest()
                p_sz = len(patched)
                # Write uncompressed entry header (pos=0, comp_sz, uncomp_sz, method=0, sha1, flags=0, cbs=0) + data
                entry_hdr = struct.pack("<QQQI", 0, p_sz, p_sz, 0) + p_sha1 + struct.pack("<BI", 0, 0)
                dst.write(entry_hdr)
                dst.write(patched)

                new_index += write_fstring(fname)
                new_index += struct.pack("<QQQI", new_pos, p_sz, p_sz, 0)
                new_index += p_sha1
                new_index += struct.pack("<BI", 0, 0)
                continue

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
