#!/usr/bin/env python3
"""Независимая проверка ISO-образа axyevsi (ISO 9660 Level 2, опц. El Torito).
Читает файл с диска и сверяет структуру: PVD, таблицы путей, дерево каталогов, данные."""
import struct, sys

SECTOR = 2048

def main(path):
    with open(path, "rb") as f:
        data = f.read()
    assert len(data) % SECTOR == 0, "размер не кратен сектору"
    total = len(data) // SECTOR

    # PVD в секторе 16
    pvd = data[16*SECTOR:17*SECTOR]
    assert pvd[0] == 1, "PVD type"
    assert pvd[1:6] == b"CD001", "CD001"
    vol_space = struct.unpack("<I", pvd[80:84])[0]
    vol_space_be = struct.unpack(">I", pvd[84:88])[0]
    assert vol_space == vol_space_be == total, f"volume space {vol_space}/{vol_space_be} != {total}"
    vol_id = pvd[40:72].decode("ascii").rstrip()
    blk = struct.unpack("<H", pvd[128:130])[0]
    assert blk == SECTOR
    pt_size = struct.unpack("<I", pvd[132:136])[0]
    pt_l = struct.unpack("<I", pvd[140:144])[0]
    pt_m = struct.unpack(">I", pvd[148:152])[0]
    print(f"PVD ok: total={total} sect, vol_id={vol_id!r}, path-table={pt_size}B L@{pt_l} M@{pt_m}")

    # Terminator / Boot Record scan
    for s in range(17, 20):
        d = data[s*SECTOR:(s+1)*SECTOR]
        if d[1:6] == b"CD001":
            if d[0] == 0xFF:
                print(f"terminator @ sector {s}")
            elif d[0] == 0:
                tag = d[7:30]
                if b"EL TORITO" in tag:
                    cat = struct.unpack("<I", d[71:75])[0]
                    print(f"El Torito boot record @ sector {s}, catalog @ {cat}")

    # path table L: прочитать записи
    off = pt_l * SECTOR
    end = off + pt_size
    entries = []
    while off < end:
        nlen = data[off]
        if nlen == 0:
            break
        ext = struct.unpack("<I", data[off+2:off+6])[0]
        parent = struct.unpack("<H", data[off+6:off+8])[0]
        name = data[off+8:off+8+nlen]
        if name != b"\x00":
            entries.append((name.decode("ascii"), ext, parent))
        off += 8 + nlen + (1 if nlen % 2 else 0)
    print(f"path table: {len(entries)} dirs: " + ", ".join(e[0] for e in entries))

    # обойти дерево от корня (PVD offset 156)
    root_lba = struct.unpack("<I", pvd[156+2:156+6])[0]
    root_size = struct.unpack("<I", pvd[156+10:156+14])[0]
    files = []
    def walk(lba, size, prefix):
        base = lba*SECTOR
        e = base + size
        off = base
        while off + 33 <= e:
            ln = data[off]
            if ln == 0:
                off = ((off//SECTOR)+1)*SECTOR
                continue
            ext = struct.unpack("<I", data[off+2:off+6])[0]
            dsize = struct.unpack("<I", data[off+10:off+14])[0]
            flags = data[off+25]
            nlen = data[off+32]
            name = data[off+33:off+33+nlen]
            off += ln
            if nlen == 1 and name[0] in (0,1):
                continue
            nm = name.decode("ascii").replace(";1","")
            full = prefix + "/" + nm if prefix else nm
            if flags & 2:
                walk(ext, dsize, full)
            else:
                files.append((full, ext, dsize))
    walk(root_lba, root_size, "")
    print(f"files: {len(files)}")
    for f in files:
        ext, dsize = f[1], f[2]
        # проверить, что данные влезают в образ
        assert (ext*SECTOR + dsize) <= len(data), f"файл за границей: {f}"
        print(f"  {f[0]:<28} lba={ext} size={dsize}")

    print("OK: ISO валиден")

if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "iso/out/axyevsi.iso")
