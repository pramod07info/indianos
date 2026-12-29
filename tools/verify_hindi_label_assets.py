#!/usr/bin/env python3
"""Verify the eight bounded Hindi rasters; optionally reproduce pinned shaping.

The default check has no font, Pillow, network, or compositor dependency.
The optional exact-source check requires the recorded font and shaping stack.
Neither check establishes general Hindi input or a licensing release decision.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import struct

ROOT=Path(__file__).resolve().parents[1]
SOURCE=ROOT/"userland/rust/src/ui/shell/desktop_shortcuts_help.rs"
LICENSE=ROOT/"desktop/HINDI_LABEL_LICENSE.txt"
FONT_SHA="79a470365ccb210fa3c7d8d8ff2e005ef9d983cfd067f735a0caf7e15070ca9f"
LICENSE_SHA="b5585acbf40ec54af174facd6241e98d8299040bbc82e1f231475c6756b44f33"
VERSIONS={"Pillow":"13.0.0","raqm":"0.11.0","harfbuzz":"14.5.0","freetype2":"2.14.3"}
# SHA256 of raw RAQM alpha, then SHA256 of thresholded little-endian u64 rows.
ASSETS=(
 ("FILES","फ़ाइलें",14,31,15,"875e53613db55f425a5f7da9607a3cef7bd9bd31bbf47abb18b76133fa49b5c0","b8daeef511d553bfde9b41213b869e36a5533adecf61afaad3496121ae42a034"),
 ("FILES","फ़ाइलें",21,47,22,"085161abeba9bf5166a84deb5c3573c78a869d3fd4ff82ae98a12e60e0cd3918","3ce3a0fa3cd2adb4c9c4cb8f5a26a7df99e66d8565bd467e01605c1b43e653a9"),
 ("SETTINGS","सेटिंग्स",14,34,15,"3ba8289fbd7b785dad08049b374a125e99791810c41e3b3d6500d557dd5f4e05","5a26c954711afaad9946870cc7eb17131c18c0f241b46f87e78b4dc166173089"),
 ("SETTINGS","सेटिंग्स",21,51,20,"3fb5c18afb789d7613c0a1026e89e595a6f0a2cbfaead98904eca9a72f7e1559","f1cca0dd70d640c776f821aabdd5de71e4f544f7286c961a4310f715ddadeb5a"),
 ("TERMINAL","टर्मिनल",14,37,14,"f5d90e0bf1ff6224331673f4410a4681eff4464dc1709912d7b5cf66de990220","bb7f4a93f812d8606b241cb0d3c820b6186cec01238cba452817fc3364477d10"),
 ("TERMINAL","टर्मिनल",21,55,20,"824550c9111b19b280a109ee4e6c0897723aa256f007ac73fe23423436d6c358","79cd3c5e4b9c804be4749d4760e53b6f11bf2f6bbbc2a65bf49cabd535f0e328"),
 ("NOTES","नोट्स",14,28,18,"025976daaa43d129fa60cdf79ec6f0b7d29857133c2295fdda0727c1e4fa7ad5","6937da09554b6e6d62ac82fefdbee8bcf9f94050b002f891eb86853c95d9ee9d"),
 ("NOTES","नोट्स",21,43,25,"a1fd9820111f702918e258c1243ec5be6ca2bf9ffda3a018577a5697510204b5","28502de83257f92767b767d0575aaff0337730575b6f776d97e758efeb3ad70c"),
)
ARRAY=re.compile(r"const\s+(HINDI_[A-Z]+_(?:14|21))\s*:\s*\[u64\s*;\s*(\d+)\]\s*=\s*\[([^\]]*)\]\s*;",re.S)
MAPPING=re.compile(r"\((Files|Settings|Terminal|Notes)\s*,\s*(true|false)\)\s*=>\s*\(&\s*(HINDI_[A-Z]+_(?:14|21))\s*,\s*(\d+)\s*\)")


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def row_bytes(rows):
    return struct.pack("<"+"Q"*len(rows),*rows)


def embedded(source: str,license_bytes: bytes)->dict:
    if digest(license_bytes)!=LICENSE_SHA:
        raise ValueError("Hindi label attribution/OFL bytes changed")
    found=ARRAY.findall(source)
    expected={f"HINDI_{name}_{size}" for name,_,size,*_ in ASSETS}
    if len(found)!=len(expected) or {name for name,_,_ in found}!=expected:
        raise ValueError("missing, duplicate or unexpected Hindi mask constants")
    mappings=MAPPING.findall(source)
    if len(mappings)!=len(expected) or len(set(mappings))!=len(expected):
        raise ValueError("missing or duplicate Hindi runtime width map")
    arrays={name:(int(length),body) for name,length,body in found}
    result={}
    for name,text,size,width,height,alpha_sha,rows_sha in ASSETS:
        key=f"HINDI_{name}_{size}"
        length,body=arrays[key]
        tokens=[token.strip() for token in body.split(",") if token.strip()]
        if any(not re.fullmatch(r"(?:0x[0-9a-f]+|0)",t) for t in tokens):
            raise ValueError(f"unexpected row literal: {key}")
        rows=[int(t,16) for t in tokens]
        if length!=height or len(rows)!=height or any(row>=1<<width for row in rows):
            raise ValueError(f"bounded mask dimension mismatch: {key}")
        if (name.title(),str(size==21).lower(),key,str(width)) not in mappings:
            raise ValueError(f"runtime width mapping changed: {key}")
        if digest(row_bytes(rows))!=rows_sha:
            raise ValueError(f"embedded thresholded mask digest mismatch: {key}")
        result[key]={"word":text,"size":size,"width":width,"height":height,
                     "alpha_sha256":alpha_sha,"rows_sha256":rows_sha}
    return result


def reproduce(font: Path):
    if font.stat().st_size!=229336 or digest(font.read_bytes())!=FONT_SHA:
        raise ValueError("source Noto Devanagari font does not match recorded bytes")
    import PIL
    from PIL import ImageFont,features
    observed={"Pillow":PIL.__version__,**{key:features.version(key) for key in ("raqm","harfbuzz","freetype2")}}
    if observed!=VERSIONS:
        raise ValueError(f"exact shaping stack required: {observed}")
    for name,text,size,width,height,alpha_sha,rows_sha in ASSETS:
        mask=ImageFont.truetype(str(font),size,layout_engine=ImageFont.Layout.RAQM).getmask(
            text,mode="L",direction="ltr",language="hi")
        if mask.size!=(width,height) or digest(bytes(mask))!=alpha_sha:
            raise ValueError(f"unthresholded shaping differs: {name}/{size}")
        rows=[sum((mask[y*width+x]>=96)<<x for x in range(width)) for y in range(height)]
        if digest(row_bytes(rows))!=rows_sha:
            raise ValueError(f"thresholded shaping differs: {name}/{size}")
    return observed


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--font",type=Path,help="optional exact source font for independent shaping")
    args=p.parse_args()
    result={"scope":"bounded native pre-shaped label assets only","font_sha256":FONT_SHA,
            "license_sha256":LICENSE_SHA,"embedded":embedded(SOURCE.read_text(),LICENSE.read_bytes()),
            "shaping_reproduced":False}
    if args.font:
        result["shaping_stack"]=reproduce(args.font)
        result["shaping_reproduced"]=True
    print(json.dumps(result,indent=2,ensure_ascii=False))


if __name__=="__main__":
    main()
