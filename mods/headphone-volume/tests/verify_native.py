"""Read-only verification of the exact native operands/curve used by the helper.

Requires pefile (available in the workspace Python runtime). Never loads a game.
"""
from pathlib import Path
import math
import re
import struct
import pefile

CHUNI = Path(r"C:\Users\Lost\Documents\Games\CHUNITHM Mate\bin\chusanApp.exe")
SDVX = Path(r"C:\Users\Lost\Documents\KFC-2026071400\SOUND VOLTEX NABLA\modules\soundvoltex.dll")

def at(path, va, size):
    pe = pefile.PE(str(path))
    offset = pe.get_offset_from_rva(va - pe.OPTIONAL_HEADER.ImageBase)
    return path.read_bytes()[offset:offset + size]

# Global AISAC setter stores xmm1 at [id*4+0x1c1cb08]. ID 4 is HeadphoneVolume.
assert at(CHUNI, 0xa9cde1, 9) == bytes.fromhex("f3 0f 11 0c b5 08 cb c1 01")
assert 0x1c1cb08 + 4 * 4 - 0x400000 == 0x181cb18

# Native three-volume setter clamps third arg to 30 and stores the headphone byte.
assert at(SDVX, 0x180262fb0, 23) == bytes.fromhex(
    "41 0f b6 d8 88 05 eb 02 93 00 41 3a d9 41 0f 47 d9 88 1d df 02 93 00"
)
assert 0x262fc7 + 0x9302df == 0xb932a6

# Native third table, separate from sound/woofer, has 31 float dB attenuations.
table_va = 0x180262fe8 + 0x6461c8 + 31 * 4 * 2
native_db = struct.unpack("<31f", at(SDVX, table_va, 31 * 4))
policy = (Path(__file__).parents[1] / "src/Policy.cs").read_text()
policy_db = tuple(map(float, re.search(r"SdvxDb=\{([^}]+)", policy)[1].split(",")))
assert len(policy_db) == 31
assert all(math.isclose(a, b, abs_tol=1e-5) for a, b in zip(native_db, policy_db))
print("PASS: native Chunithm AISAC operand, SDVX clamp/store operand, all 31 SDVX attenuation values")
