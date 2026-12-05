#!/usr/bin/env python3
"""
Extracts official event, collab, and expansion attract/reward banner textures
from Initial D THE ARCADE Season 5's unencrypted `GameProject-WindowsNoEditor.pak`
into `%LOCALAPPDATA%\\idacs5\\event-art\\` (Windows) or
`~/.local/share/idacs5/event-art/` (Linux) for display in `idacs5-launcher`.
"""

import os
import pathlib
import struct
import sys
import zlib

from PIL import Image
import texture2ddecoder

DEFAULT_SRC_PAK = pathlib.Path(
    r"E:\IDACS5\App\DAC\WindowsNoEditor\GameProject\Content\Paks\GameProject-WindowsNoEditor.pak"
)


def default_out_dir() -> pathlib.Path:
    if os.name == "nt":
        base = pathlib.Path(os.environ.get("LOCALAPPDATA", "."))
    else:
        xdg = os.environ.get("XDG_DATA_HOME", "").strip()
        base = pathlib.Path(xdg) if xdg else pathlib.Path.home() / ".local/share"
    return base / "idacs5" / "event-art"


def read_fstring(buf: bytes, off: int):
    ln = struct.unpack_from("<i", buf, off)[0]
    off += 4
    if ln < 0:
        s = buf[off : off + (-ln) * 2].decode("utf-16le").rstrip("\x00")
        return s, off + (-ln) * 2
    return buf[off : off + ln].decode("ascii", "ignore").rstrip("\x00"), off + ln


def parse_pak_index(pak_path: pathlib.Path):
    entries = {}
    with open(pak_path, "rb") as f:
        f.seek(-204, os.SEEK_END)
        tail = f.read(204)
        magic_pos = tail.find(b"\xe1\x12\x6f\x5a")
        if magic_pos < 0:
            raise RuntimeError("Invalid UE4 .pak footer magic")
        _ver, idx_off, idx_sz = struct.unpack_from("<IQQ", tail, magic_pos + 4)
        f.seek(idx_off)
        idx = f.read(idx_sz)

    off = 0
    _mount, off = read_fstring(idx, off)
    count = struct.unpack_from("<I", idx, off)[0]
    off += 4
    for _ in range(count):
        fname, off = read_fstring(idx, off)
        pos, comp_sz, uncomp_sz, comp_method = struct.unpack_from("<QQQI", idx, off)
        off += 28
        off += 20  # sha1
        blocks = []
        if comp_method != 0:
            bcount = struct.unpack_from("<I", idx, off)[0]
            off += 4
            for _ in range(bcount):
                b0, b1 = struct.unpack_from("<QQ", idx, off)
                off += 16
                blocks.append((b0, b1))
        _flags, _blk_sz = struct.unpack_from("<BI", idx, off)
        off += 5
        entries[fname] = (pos, comp_sz, uncomp_sz, comp_method, blocks)
    return entries


def read_pak_file(f, entry) -> bytes:
    pos, comp_sz, uncomp_sz, comp_method, blocks = entry
    hdr_sz = 53 + (4 + len(blocks) * 16 if comp_method != 0 else 0)
    if comp_method == 0:
        f.seek(pos + hdr_sz)
        return f.read(uncomp_sz)
    out = bytearray()
    for b0, b1 in blocks:
        f.seek(pos + b0)
        chunk = f.read(b1 - b0)
        out.extend(zlib.decompress(chunk))
    return bytes(out[:uncomp_sz])


def decode_ue4_texture(uexp: bytes, ubulk: bytes | None) -> Image.Image:
    """Decodes the highest-res mip of a cooked UE4.25 UTexture2D (.uexp + optional .ubulk)."""
    # Find pixel format string in uexp (PF_DXT1, PF_DXT5, PF_BC7, PF_B8G8R8A8)
    fmt = None
    fmt_pos = -1
    for cand in (b"PF_DXT5\x00", b"PF_DXT1\x00", b"PF_BC7\x00", b"PF_B8G8R8A8\x00"):
        p = uexp.find(cand)
        if p != -1:
            fmt = cand[:-1].decode("ascii")
            fmt_pos = p
            break
    if not fmt:
        raise ValueError("Unsupported or missing UE4 pixel format")

    # Right before the FString PixelFormat (4-byte len + string) are SizeX (i32), SizeY (i32), PackedData (u32)
    # Walk back from fmt_pos - 4 (string length field)
    size_x, size_y = struct.unpack_from("<II", uexp, fmt_pos - 16)
    if not (16 <= size_x <= 4096 and 16 <= size_y <= 4096):
        # Fallback: scan nearby for plausible power-of-two/UI dimensions
        for delta in range(8, 32, 4):
            sx, sy = struct.unpack_from("<II", uexp, fmt_pos - delta)
            if 32 <= sx <= 4096 and 32 <= sy <= 4096:
                size_x, size_y = sx, sy
                break

    if fmt == "PF_DXT1":
        expected = ((size_x + 3) // 4) * ((size_y + 3) // 4) * 8
    elif fmt in ("PF_DXT5", "PF_BC7"):
        expected = ((size_x + 3) // 4) * ((size_y + 3) // 4) * 16
    else:  # PF_B8G8R8A8
        expected = size_x * size_y * 4

    # Locate raw mip bytes: either in .ubulk (first mip) or inline in .uexp
    raw = None
    if ubulk and len(ubulk) >= expected:
        raw = ubulk[:expected]
    else:
        # In cooked UE4 .uexp, the mip bulk data is preceded by (BulkDataFlags u32, ElementCount i32, SizeOnDisk i32, OffsetInFile i64)
        # Search for ElementCount == expected right after fmt_pos
        needle = struct.pack("<ii", expected, expected)
        p = uexp.find(needle, fmt_pos)
        if p != -1:
            data_start = p + 16  # 8 (count+size) + 8 (offset i64)
            if data_start + expected <= len(uexp):
                raw = uexp[data_start : data_start + expected]
        if raw is None:
            # Try 32-bit offset variant (UE4.25 sometimes uses 4-byte or 8-byte offset)
            p = uexp.find(struct.pack("<i", expected), fmt_pos)
            if p != -1:
                for skip in (12, 16, 8):
                    ds = p + skip
                    if ds + expected <= len(uexp):
                        raw = uexp[ds : ds + expected]
                        break

    if raw is None:
        raise ValueError(f"Could not locate {expected} bytes of mip0 ({fmt} {size_x}x{size_y})")

    if fmt == "PF_DXT1":
        rgba = texture2ddecoder.decode_bc1(raw, size_x, size_y)
        img = Image.frombytes("RGBA", (size_x, size_y), rgba, "raw", "BGRA")
    elif fmt == "PF_DXT5":
        rgba = texture2ddecoder.decode_bc3(raw, size_x, size_y)
        img = Image.frombytes("RGBA", (size_x, size_y), rgba, "raw", "BGRA")
    elif fmt == "PF_BC7":
        rgba = texture2ddecoder.decode_bc7(raw, size_x, size_y)
        img = Image.frombytes("RGBA", (size_x, size_y), rgba, "raw", "BGRA")
    else:
        img = Image.frombytes("RGBA", (size_x, size_y), raw, "raw", "BGRA")

    # Resize down neatly for fast launcher loading (max width 720px, preserving aspect)
    if img.width > 720:
        new_h = max(1, int(img.height * 720 / img.width))
        img = img.resize((720, new_h), Image.Resampling.LANCZOS)
    return img


# Output filename -> (primary asset, optional background asset to composite behind transparent reward overlays)
ASSET_MAP = {
    "expansion_3.png": (
        "GameProject/Content/IND/Expansion/03_SOZO/UI/ModeSelect/Textures/T_Expansion_Kaiji_ModeRewardImage",
        "GameProject/Content/IND/Expansion/03_SOZO/UI/ModeSelect/Textures/T_Expansion_Kaiji_mode_back",
    ),
    "expansion_4.png": (
        "GameProject/Content/IND/Expansion/04_TAIKEN/UI/ModeSelect/Textures/T_Expansion_Toho02_ModeRewardImage",
        "GameProject/Content/IND/Expansion/04_TAIKEN/UI/ModeSelect/Textures/T_Expansion_Toho02_mode_back",
    ),
    "expansion_99.png": (
        "GameProject/Content/IND/Expansion/04_TAIKEN/UI/ModeSelect/Textures/T_Expansion_Toho02_ModeRewardImage",
        "GameProject/Content/IND/Expansion/04_TAIKEN/UI/ModeSelect/Textures/T_Expansion_Toho02_mode_back",
    ),
    "special_2.png": ("GameProject/Content/IND/UI/Select/Mode/BaseWindow/Texture/T_special_MFG_mode_back", None),
    "special_3.png": ("GameProject/Content/IND/UI/Select/Mode/Reward/Texture/T_Select_RewardImage_Bunta", None),
    "special_4.png": ("GameProject/Content/IND/UI/Select/Mode/BaseWindow/Texture/T_special_Tohou_mode_back", None),
    "special_5.png": ("GameProject/Content/IND/UI/Select/Mode/BaseWindow/Texture/T_special_DIVA_mode_back", None),
    "special_6.png": ("GameProject/Content/IND/UI/Select/Mode/BaseWindow/Texture/T_special_HV_mode_back", None),
    "special_7.png": ("GameProject/Content/IND/UI/Select/Mode/BaseWindow/Texture/T_special_Toho03_mode_back", None),
    "collabo_0.png": (
        "GameProject/Content/IND/UI/Boot/Title/Texture/T_TitleLogo",
        "GameProject/Content/IND/UI/Boot/Title/Texture/T_Title_TitleBack",
    ),
    "collabo_1.png": (
        "GameProject/Content/IND/UI/Reward/Texture/Wangan/T_Reward_WanganLogo",
        "GameProject/Content/IND/UI/Boot/Title/Texture/T_Title_TitleBack",
    ),
    "collabo_2.png": ("GameProject/Content/IND/UI/Select/Mode/BaseWindow/Texture/T_special_Tohou_mode_back", None),
    "collabo_3.png": (
        "GameProject/Content/IND/Assets/CAR/Common/Decal/Neon/T_Car_Neon_cheerio_life_01",
        "GameProject/Content/IND/UI/Boot/Title/Texture/T_Title_TitleBack",
    ),
    "collabo_4.png": ("GameProject/Content/IND/UI/Select/Mode/BaseWindow/Texture/T_special_MFG_mode_back", None),
    "collabo_5.png": (
        "GameProject/Content/IND/Assets/Menu/StartPA/StartPA09_Garage_D8/Textures/T_20thLogo",
        "GameProject/Content/IND/UI/Boot/Title/Texture/T_Title_TitleBack",
    ),
    "collabo_6.png": (
        "GameProject/Content/IND/Expansion/04_TAIKEN/UI/ModeSelect/Textures/T_Expansion_Toho02_ModeRewardImage",
        "GameProject/Content/IND/Expansion/04_TAIKEN/UI/ModeSelect/Textures/T_Expansion_Toho02_mode_back",
    ),
    "collabo_7.png": ("GameProject/Content/IND/UI/Select/Mode/BaseWindow/Texture/T_special_DIVA_mode_back", None),
    "collabo_8.png": ("GameProject/Content/IND/UI/Select/Mode/BaseWindow/Texture/T_special_HV_mode_back", None),
    "collabo_9.png": ("GameProject/Content/IND/UI/Select/Mode/BaseWindow/Texture/T_special_Toho03_mode_back", None),
    "collabo_10.png": (
        "GameProject/Content/IND/Assets/CAR/Common/Decal/Vinyl/T_Car_Decal_popteamepic_01",
        "GameProject/Content/IND/UI/Boot/Title/Texture/T_Title_TitleBack",
    ),
    "collabo_11.png": (
        "GameProject/Content/IND/Assets/CAR/Common/Decal/Vinyl/T_Car_Decal_gotoubun_01DX",
        "GameProject/Content/IND/UI/Boot/Title/Texture/T_Title_TitleBack",
    ),
    "collabo_12.png": ("GameProject/Content/IND/UI/Select/Mode/BaseWindow/Texture/T_special_MFG_mode_back", None),
    "collabo_13.png": (
        "GameProject/Content/IND/Expansion/03_SOZO/UI/ModeSelect/Textures/T_Expansion_Kaiji_ModeRewardImage",
        "GameProject/Content/IND/Expansion/03_SOZO/UI/ModeSelect/Textures/T_Expansion_Kaiji_mode_back",
    ),
    "collabo_default.png": ("GameProject/Content/IND/UI/Select/Mode/Reward/Texture/T_Select_RewardImage_Special", None),
}


def load_asset_image(f, entries, base: str) -> Image.Image:
    uexp_key = base + ".uexp"
    ubulk_key = base + ".ubulk"
    uexp = read_pak_file(f, entries[uexp_key])
    ubulk = read_pak_file(f, entries[ubulk_key]) if ubulk_key in entries else None
    return decode_ue4_texture(uexp, ubulk)


def main():
    pak_path = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_SRC_PAK
    out_dir = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else default_out_dir()

    if not pak_path.exists():
        print(f"ERROR: Source pak not found: {pak_path}", file=sys.stderr)
        sys.exit(1)

    out_dir.mkdir(parents=True, exist_ok=True)
    entries = parse_pak_index(pak_path)
    ok = 0

    with open(pak_path, "rb") as f:
        for out_name, (fg_base, bg_base) in ASSET_MAP.items():
            if fg_base + ".uexp" not in entries:
                print(f"  [skip] missing {fg_base}.uexp")
                continue
            try:
                fg = load_asset_image(f, entries, fg_base)
                if bg_base and (bg_base + ".uexp") in entries:
                    bg = load_asset_image(f, entries, bg_base).resize((720, 405), Image.Resampling.LANCZOS).convert("RGBA")
                    # Preserve aspect ratio when compositing logos/decals onto 720x405 canvas
                    fg_rgba = fg.convert("RGBA")
                    scale = min(680.0 / max(1, fg_rgba.width), 370.0 / max(1, fg_rgba.height))
                    nw = max(1, int(fg_rgba.width * scale))
                    nh = max(1, int(fg_rgba.height * scale))
                    fg_fit = fg_rgba.resize((nw, nh), Image.Resampling.LANCZOS)
                    overlay = Image.new("RGBA", (720, 405), (0, 0, 0, 0))
                    overlay.paste(fg_fit, ((720 - nw) // 2, (405 - nh) // 2), fg_fit)
                    img = Image.alpha_composite(bg, overlay)
                else:
                    img = fg
                img.save(out_dir / out_name, format="PNG", optimize=True)
                print(f"  [ok] {out_name} ({img.width}x{img.height})")
                ok += 1
            except Exception as e:
                print(f"  [err] {out_name}: {e}")

    print(f"Extracted {ok}/{len(ASSET_MAP)} event attract banners to {out_dir}")


if __name__ == "__main__":
    main()
