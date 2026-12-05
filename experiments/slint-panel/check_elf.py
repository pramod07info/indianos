import argparse
import re
import subprocess
from pathlib import Path

p=argparse.ArgumentParser()
p.add_argument("elf", type=Path)
p.add_argument("--max-pages", type=int, default=128)
a=p.parse_args()
def readelf(*flags):
    return subprocess.check_output(["readelf", *flags, str(a.elf)], text=True, env={"PATH":"/usr/bin:/bin", "LC_ALL":"C"})
hdr=readelf("-h")
if not all(re.search(pat,hdr) for pat in (r'Class:\s+ELF64',r'Data:.*little endian',r'Type:\s+EXEC',r'Machine:.*X86-64')):
    raise SystemExit("not static x86_64 executable ELF")
entry=int(re.search(r'Entry point address:\s+(\S+)', hdr).group(1), 16)
segments=[]
for row in readelf("-lW").splitlines():
    cols=row.split()
    if not cols:
        continue
    if cols[0] in ("DYNAMIC","INTERP"):
        raise SystemExit(f"forbidden runtime header {cols[0]}")
    if cols[0] == "LOAD":
        offset, addr, _, filesz, memsz = map(lambda v:int(v,16),cols[1:6])
        flags="".join(cols[6:-1])
        if "R" not in flags or ("W" in flags and "E" in flags) or offset%4096 != addr%4096 or not 0 < memsz or filesz > memsz:
            raise SystemExit("invalid segment flags or layout")
        span=(addr//4096,(addr+memsz+4095)//4096)
        if any(lo < span[1] and span[0] < hi for lo,hi,*_ in segments):
            raise SystemExit("overlapping rounded load pages")
        segments.append((*span,addr,addr+memsz,flags))
if not any(lo <= entry < hi and "E" in flags for _,_,lo,hi,flags in segments):
    raise SystemExit("entry is not within an executable segment")
undef=[line for line in readelf("-Ws").splitlines() if len(line.split()) >= 8 and line.split()[6]=="UND"]
if undef:
    raise SystemExit(f"unresolved imports: {undef}")
pages=sum(hi-lo for lo,hi,*_ in segments)
stack=16
print(f"{a.elf.name}: {len(segments)} load segments; {pages} image pages ({pages*4} KiB) + {stack} stack pages = {pages+stack}/{a.max_pages}; 0 unresolved imports")
if pages+stack > a.max_pages:
    raise SystemExit("exceeds image plus stack page limit")
