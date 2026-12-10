"""Read-only verification of the installed SDHD 2.50 profile and built DLL."""
import argparse
import hashlib
import json
import pathlib
import struct

def pe(data):
    p = struct.unpack_from('<I', data, 60)[0]
    assert data[:2] == b'MZ' and data[p:p+4] == b'PE\0\0'
    assert struct.unpack_from('<H', data, p+4)[0] == 0x14c
    optional = p+24
    base = struct.unpack_from('<I', data, optional+28)[0]
    sections = []
    for index in range(struct.unpack_from('<H', data, p+6)[0]):
        off = optional+struct.unpack_from('<H', data, p+20)[0]+index*40
        _, rva, size, raw = struct.unpack_from('<IIII', data, off+8)
        sections.append((base+rva, size, raw))
    def at(address, size):
        for start, length, raw in sections:
            if start <= address and address+size <= start+length:
                return data[raw+address-start:raw+address-start+size]
        raise ValueError(f'Unmapped address {address:x}')
    return at, p

parser = argparse.ArgumentParser()
parser.add_argument('--exe', type=pathlib.Path, required=True)
parser.add_argument('--dll', type=pathlib.Path, required=True)
parser.add_argument('--report', type=pathlib.Path, required=True)
args = parser.parse_args()
data = args.exe.read_bytes()
digest = hashlib.sha256(data).hexdigest()
assert digest == 'bf5f17754a191210deb52e685ee9c2246ee907010a9fec436ca4b6b76eef9800'
at, _ = pe(data)
sites = {
    0xdf50f0: '56 8b f1 80 7e 65 00 75',
    0xbb51e0: '55 8b ec 83 e4 f8 83 ec',
    0xbbaf10: '53 56 8b f1 32 db 8d 4e',
    0xb17df0: '53 56 8b 71 04 32 db 57',
    0x1022fc0: '56 8b f1 8d 4e 04 e8 d8',
    0x1205cb0: '56 57 8b f9 8d 4f 0c c7',
    0xbb2650: '53 57 8b f9 32 db 80 3f',
}
for address, expected in sites.items():
    assert at(address, 8) == bytes.fromhex(expected), hex(address)
for caller, target in ((0xdf5025, 0x4671cf), (0xd03428, 0x4240a5), (0xced6bc, 0x4295e1)):
    call = at(caller, 5)
    assert call[0] == 0xe8 and caller+5+struct.unpack_from('<i', call, 1)[0] == target, hex(caller)
dll = args.dll.read_bytes()
_, header = pe(dll)
assert struct.unpack_from('<H', dll, header+22)[0] & 0x2000
assert b'ChuniPracticeStatus\0' in dll and b'ChuniEscapeInputFilter' in dll
report = dict(exe_sha256=digest, dll_sha256=hashlib.sha256(dll).hexdigest(),
              machine='x86', prologues_checked=7, callsites_checked=3, passed=True)
args.report.write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
print('PASS exact game hash, seven native prologues, three callsites and x86 DLL exports')
