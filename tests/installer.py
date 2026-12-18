"""Read and verify both installer payloads without changing the installed app."""
import hashlib
import json
import lzma
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import zlib

release = Path("release")
version = json.loads(Path("src-tauri/tauri.conf.json").read_text(encoding="utf-8"))["version"]
exe = Path("src-tauri/target/release/doto-facebook-video-manager.exe").read_bytes()
assert exe[:2] == b"MZ"
pe = struct.unpack_from("<I", exe, 60)[0]
assert exe[pe:pe+6] == b"PE\0\0\x64\x86"
for line in (release / "SHA256SUMS.txt").read_text().splitlines():
    expected, name = line.split()
    assert hashlib.sha256((release/name).read_bytes()).hexdigest() == expected
data = (release / "DoTo-Facebook-Video-Manager-Setup.exe").read_bytes()
i = data.index(b"\xef\xbe\xad\xdeNullsoftInst")-4
assert i > 0 and data.startswith(b"MZ")
assert zlib.crc32(data[512:-4]) == int.from_bytes(data[-4:],"little")
assert i + struct.unpack_from("<I",data,i+24)[0] == len(data)
buf = data[i+28:-4]
assert buf[0] == 93
decoder = lzma.LZMADecompressor(format=lzma.FORMAT_RAW, filters=[{
    "id":lzma.FILTER_LZMA1,"dict_size":int.from_bytes(buf[1:5],"little"),"lc":3,"lp":0,"pb":2
}])
raw = decoder.decompress(buf[5:])
p = 0
payloads = []
while p < len(raw):
    length = int.from_bytes(raw[p:p+4],"little")
    p += 4
    if length == len(exe):
        payloads.append(raw[p:p+length])
    p += length
assert p == len(raw) and len(payloads) == 1
# tauri-cli patches one bundle-kind tag while creating the NSIS installer.
delta = [i for i,(a,b) in enumerate(zip(exe, payloads[0])) if a != b]
assert len(delta) == 3 and delta == list(range(delta[0],delta[0]+3))
marker = delta[0]
assert exe[marker:marker+3] == b'UNK' and payloads[0][marker:marker+3] == b'NSS'
assert payloads[0] == exe[:marker]+b'NSS'+exe[marker+3:]
print("NSIS PASS: CRC32, LZMA blocks, AMD64 application with Tauri NSS tag")
with tempfile.TemporaryDirectory(dir=".work") as root:
    path=Path(root)
    subprocess.run([sys.argv[1],"-nologo","-x",str(path/"contents"),str(release/"DoTo-Facebook-Video-Manager.msi"),str(path/"metadata.wxs")],check=True)
    assert (path/"contents/File/Exe").read_bytes() == exe
    xml=(path/"metadata.wxs").read_text(encoding="utf-8-sig")
    assert 'Manufacturer="DoTo Company"' in xml and f'Version="{version}"' in xml and 'Name="DoTo Facebook Video Manager"' in xml
print("MSI PASS: WiX extraction, product, version, publisher and exact payload")
