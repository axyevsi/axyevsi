//! Минимальный, но корректный генератор образов ISO 9660 (+ El Torito BIOS).
//!
//! Реализован на чистом Rust, без внешних инструментов (mkisofs/xorriso).
//! Поддерживает иерархию каталогов, таблицы путей (L и M), основное дерево
//! каталогов и необязательную загрузочную запись El Torito (no-emulation BIOS).
//!
//! Ограничения (осознанные): ISO 9660 Level 2, верхний регистр, без Rock Ridge /
//! Joliet. Этого достаточно для live-носителя с ядром, initramfs и squashfs.

pub const SECTOR: usize = 2048;

/// Один файл, помещаемый в образ. Путь — в нотации `a/b/c` (без ведущего `/`).
pub struct Entry {
    pub path: String,
    pub data: Vec<u8>,
}

/// Загрузочный образ El Torito (BIOS, no-emulation).
pub struct BootSpec {
    /// Путь образа в ISO (например `boot/eltorito.img`). Должен также присутствовать
    /// среди [`Entry`] — данные берутся оттуда.
    pub image_path: String,
    pub load_segment: u16,
    pub sector_count: u16,
}

pub struct Volume {
    pub id: String,
    pub entries: Vec<Entry>,
    pub boot: Option<BootSpec>,
}

enum Kind {
    Dir,
    File(Vec<u8>),
}

struct Node {
    name: String, // идентификатор: каталог — ВЕРХНИЙ, файл — ВЕРХНИЙ + ";1"
    kind: Kind,
    parent: usize,
    children: Vec<usize>,
    lba: u32,
    size_bytes: u32, // каталог — размер экстента; файл — размер данных
    sectors: u32,    // только каталоги (файлы округляются на лету)
    ordinal: u16,    // номер в таблице путей
}

fn both16(v: u16) -> [u8; 4] {
    let le = v.to_le_bytes();
    let be = v.to_be_bytes();
    [le[0], le[1], be[0], be[1]]
}

fn both32(v: u32) -> [u8; 8] {
    let le = v.to_le_bytes();
    let be = v.to_be_bytes();
    [le[0], le[1], le[2], le[3], be[0], be[1], be[2], be[3]]
}

fn rec_len(name_len: usize) -> usize {
    33 + name_len + if name_len % 2 == 0 { 1 } else { 0 }
}

/// Информационная (дата записи) — фиксированная для детерминизма: 2020-01-01.
fn rec_date() -> [u8; 7] {
    [120, 1, 1, 0, 0, 0, 0]
}

fn dirrec(name: &[u8], lba: u32, size: u32, flags: u8) -> Vec<u8> {
    let mut rec = Vec::with_capacity(rec_len(name.len()));
    rec.push(0); // длина — заполним в конце
    rec.push(0); // длина доп. атрибутов
    rec.extend_from_slice(&both32(lba));
    rec.extend_from_slice(&both32(size));
    rec.extend_from_slice(&rec_date());
    rec.push(flags);
    rec.push(0); // размер блока файла
    rec.push(0); // шаг чередования
    rec.extend_from_slice(&both16(1));
    rec.push(name.len() as u8);
    rec.extend_from_slice(name);
    if name.len() % 2 == 0 {
        rec.push(0);
    }
    let len = rec.len() as u8;
    rec[0] = len;
    rec
}

struct Tree {
    nodes: Vec<Node>, // 0 — корень
}

impl Tree {
    fn new() -> Self {
        Tree {
            nodes: vec![Node {
                name: String::new(),
                kind: Kind::Dir,
                parent: 0,
                children: Vec::new(),
                lba: 0,
                size_bytes: 0,
                sectors: 0,
                ordinal: 0,
            }],
        }
    }

    fn child_dir(&self, parent: usize, name: &str) -> Option<usize> {
        self.nodes[parent].children.iter().copied().find(|&c| {
            matches!(self.nodes[c].kind, Kind::Dir) && self.nodes[c].name == name
        })
    }

    fn add_dir(&mut self, parent: usize, name: &str) -> usize {
        if let Some(i) = self.child_dir(parent, name) {
            return i;
        }
        let idx = self.nodes.len();
        self.nodes.push(Node {
            name: name.to_string(),
            kind: Kind::Dir,
            parent,
            children: Vec::new(),
            lba: 0,
            size_bytes: 0,
            sectors: 0,
            ordinal: 0,
        });
        self.nodes[parent].children.push(idx);
        idx
    }

    fn insert(&mut self, path: &str, data: Vec<u8>) {
        let comps: Vec<String> = path
            .split('/')
            .filter(|c| !c.is_empty())
            .map(|c| c.to_uppercase())
            .collect();
        if comps.is_empty() {
            return;
        }
        let mut cur = 0usize;
        for i in 0..comps.len() {
            let last = i == comps.len() - 1;
            if last {
                let id = format!("{};1", comps[i]);
                let idx = self.nodes.len();
                self.nodes.push(Node {
                    name: id,
                    kind: Kind::File(data.clone()),
                    parent: cur,
                    children: Vec::new(),
                    lba: 0,
                    size_bytes: data.len() as u32,
                    sectors: 0,
                    ordinal: 0,
                });
                self.nodes[cur].children.push(idx);
            } else {
                cur = self.add_dir(cur, &comps[i]);
            }
        }
    }

    fn sort_children(&mut self) {
        let mut i = 0;
        while i < self.nodes.len() {
            let mut ch = std::mem::take(&mut self.nodes[i].children);
            ch.sort_by(|a, b| self.nodes[*a].name.cmp(&self.nodes[*b].name));
            self.nodes[i].children = ch;
            i += 1;
        }
    }

    /// Порядок таблицы путей: BFS, родитель раньше потомка, соседи по имени.
    fn assign_ordinals(&mut self) {
        use std::collections::VecDeque;
        let mut q = VecDeque::new();
        self.nodes[0].ordinal = 1;
        let mut next: u16 = 2;
        q.push_back(0usize);
        while let Some(cur) = q.pop_front() {
            let dirs: Vec<usize> = self.nodes[cur]
                .children
                .iter()
                .copied()
                .filter(|&c| matches!(self.nodes[c].kind, Kind::Dir))
                .collect();
            for d in dirs {
                self.nodes[d].ordinal = next;
                next += 1;
                q.push_back(d);
            }
        }
    }

    fn compute_dir_sizes(&mut self) {
        for i in 0..self.nodes.len() {
            if !matches!(self.nodes[i].kind, Kind::Dir) {
                continue;
            }
            let mut size = rec_len(1) + rec_len(1); // "." и ".."
            for &c in &self.nodes[i].children {
                size += rec_len(self.nodes[c].name.len());
            }
            let sectors = ((size + SECTOR - 1) / SECTOR).max(1) as u32;
            self.nodes[i].size_bytes = sectors * SECTOR as u32;
            self.nodes[i].sectors = sectors;
        }
    }
}

/// Собрать образ ISO 9660 в память.
pub fn build(vol: &Volume) -> Result<Vec<u8>, String> {
    let mut tree = Tree::new();
    for e in &vol.entries {
        tree.insert(&e.path, e.data.clone());
    }
    tree.sort_children();
    tree.assign_ordinals();
    tree.compute_dir_sizes();

    // Индекс загрузочного образа (если есть), чтобы найти его LBA позже.
    let boot_node = if let Some(b) = &vol.boot {
        let n = vol
            .entries
            .iter()
            .position(|e| e.path.eq_ignore_ascii_case(&b.image_path))
            .ok_or_else(|| format!("boot image '{}' not in entries", b.image_path))?;
        // найти соответствующий узел по идентификатору
        let id = {
            let comps: Vec<String> = b
                .image_path
                .split('/')
                .filter(|c| !c.is_empty())
                .map(|c| c.to_uppercase())
                .collect();
            format!("{};1", comps.last().unwrap())
        };
        let mut found = None;
        for i in 0..tree.nodes.len() {
            if tree.nodes[i].name == id {
                found = Some(i);
                break;
            }
        }
        let _ = n;
        Some(found.ok_or_else(|| "boot node missing".to_string())?)
    } else {
        None
    };

    // Размер таблицы путей.
    let mut pt_size = 0usize;
    let dir_count = tree
        .nodes
        .iter()
        .filter(|n| matches!(n.kind, Kind::Dir))
        .count();
    for n in &tree.nodes {
        if matches!(n.kind, Kind::Dir) {
            let name_len = if n.name.is_empty() { 1 } else { n.name.len() };
            pt_size += 8 + name_len + if name_len % 2 == 1 { 1 } else { 0 };
        }
    }
    let pt_sectors = ((pt_size + SECTOR - 1) / SECTOR).max(1) as u32;
    let _ = dir_count;

    // Раскладка LBA.
    let pvd_sector = 16u32;
    let (br_sector, term_sector, first_data) = if vol.boot.is_some() {
        (Some(17u32), 18u32, 19u32)
    } else {
        (None, 17u32, 18u32)
    };

    let pt_l_sector = first_data;
    let pt_m_sector = pt_l_sector + pt_sectors;
    let mut cursor = pt_m_sector + pt_sectors;

    // Каталоги — в порядке ординалов.
    let mut dir_order: Vec<usize> = (0..tree.nodes.len())
        .filter(|&i| matches!(tree.nodes[i].kind, Kind::Dir))
        .collect();
    dir_order.sort_by_key(|&i| tree.nodes[i].ordinal);
    for &i in &dir_order {
        tree.nodes[i].lba = cursor;
        cursor += tree.nodes[i].sectors;
    }

    // Файлы — по индексу узла.
    for i in 0..tree.nodes.len() {
        if matches!(tree.nodes[i].kind, Kind::File(_)) {
            let len = match &tree.nodes[i].kind {
                Kind::File(d) => d.len() as u32,
                _ => 0,
            };
            tree.nodes[i].lba = cursor;
            tree.nodes[i].size_bytes = len;
            let secs = (len + SECTOR as u32 - 1) / SECTOR as u32;
            cursor += secs;
        }
    }

    let catalog_sector = if vol.boot.is_some() {
        let s = cursor;
        cursor += 1;
        Some(s)
    } else {
        None
    };

    let total_sectors = cursor;
    let mut out = vec![0u8; total_sectors as usize * SECTOR];

    // ---- PVD (сектор 16) ----
    {
        let base = pvd_sector as usize * SECTOR;
        let pvd = &mut out[base..base + SECTOR];
        pvd[0] = 1;
        pvd[1..6].copy_from_slice(b"CD001");
        pvd[6] = 1;
        // system id (8..40), volume id (40..72)
        for b in pvd[8..40].iter_mut() {
            *b = b' ';
        }
        let vid = vol.id.to_uppercase();
        for b in pvd[40..72].iter_mut() {
            *b = b' ';
        }
        let vb = vid.as_bytes();
        let n = vb.len().min(32);
        pvd[40..40 + n].copy_from_slice(&vb[..n]);
        // volume space size (80..88)
        pvd[80..88].copy_from_slice(&both32(total_sectors));
        // volume set size, seq number
        pvd[120..124].copy_from_slice(&both16(1));
        pvd[124..128].copy_from_slice(&both16(1));
        // logical block size
        pvd[128..132].copy_from_slice(&both16(SECTOR as u16));
        // path table size
        pvd[132..140].copy_from_slice(&both32(pt_size as u32));
        // L path table LBA (LE), optional L; M path table LBA (BE), optional M
        pvd[140..144].copy_from_slice(&pt_l_sector.to_le_bytes());
        pvd[144..148].copy_from_slice(&0u32.to_le_bytes());
        pvd[148..152].copy_from_slice(&pt_m_sector.to_be_bytes());
        pvd[152..156].copy_from_slice(&0u32.to_be_bytes());
        // root directory record (156..190)
        let root = &tree.nodes[0];
        let rr = dirrec(&[0], root.lba, root.size_bytes, 0x02);
        pvd[156..156 + rr.len()].copy_from_slice(&rr);
        // application id
        let app = b"AXYISO";
        pvd[574..574 + app.len()].copy_from_slice(app);
        // даты
        let d17 = b"2020010100000000";
        pvd[813..829].copy_from_slice(&d17[..16]);
        pvd[830..846].copy_from_slice(&d17[..16]);
        pvd[847..863].copy_from_slice(&d17[..16]);
        pvd[864..880].copy_from_slice(&d17[..16]);
        pvd[881] = 1; // file structure version
    }

    // ---- Boot Record (El Torito) — сектор 17 ----
    if let (Some(br), Some(cat)) = (br_sector, catalog_sector) {
        let base = br as usize * SECTOR;
        let b = &mut out[base..base + SECTOR];
        b[0] = 0;
        b[1..6].copy_from_slice(b"CD001");
        b[6] = 1;
        let sysid = b"EL TORITO SPECIFICATION";
        b[7..7 + sysid.len()].copy_from_slice(sysid);
        b[71..75].copy_from_slice(&cat.to_le_bytes());
    }

    // ---- Terminator ----
    {
        let base = term_sector as usize * SECTOR;
        let t = &mut out[base..base + SECTOR];
        t[0] = 0xFF;
        t[1..6].copy_from_slice(b"CD001");
        t[6] = 1;
    }

    // ---- Path tables ----
    {
        // L
        let mut off = pt_l_sector as usize * SECTOR;
        for &i in &dir_order {
            let node = &tree.nodes[i];
            let name: Vec<u8> = if node.name.is_empty() {
                vec![0u8]
            } else {
                node.name.clone().into_bytes()
            };
            let name_len = name.len();
            out[off] = name_len as u8;
            out[off + 1] = 0;
            out[off + 2..off + 6].copy_from_slice(&node.lba.to_le_bytes());
            let parent_ord = if i == 0 {
                1u16
            } else {
                tree.nodes[node.parent].ordinal
            };
            out[off + 6..off + 8].copy_from_slice(&parent_ord.to_le_bytes());
            out[off + 8..off + 8 + name_len].copy_from_slice(&name);
            off += 8 + name_len + if name_len % 2 == 1 { 1 } else { 0 };
        }
        // M (big-endian поля)
        let mut off = pt_m_sector as usize * SECTOR;
        for &i in &dir_order {
            let node = &tree.nodes[i];
            let name: Vec<u8> = if node.name.is_empty() {
                vec![0u8]
            } else {
                node.name.clone().into_bytes()
            };
            let name_len = name.len();
            out[off] = name_len as u8;
            out[off + 1] = 0;
            out[off + 2..off + 6].copy_from_slice(&node.lba.to_be_bytes());
            let parent_ord = if i == 0 {
                1u16
            } else {
                tree.nodes[node.parent].ordinal
            };
            out[off + 6..off + 8].copy_from_slice(&parent_ord.to_be_bytes());
            out[off + 8..off + 8 + name_len].copy_from_slice(&name);
            off += 8 + name_len + if name_len % 2 == 1 { 1 } else { 0 };
        }
    }

    // ---- Каталоги (данные) ----
    for &i in &dir_order {
        let node = &tree.nodes[i];
        let base = node.lba as usize * SECTOR;
        let buf = &mut out[base..base + node.sectors as usize * SECTOR];
        let mut off = 0usize;
        // "."
        let r = dirrec(&[0], node.lba, node.size_bytes, 0x02);
        buf[off..off + r.len()].copy_from_slice(&r);
        off += r.len();
        // ".."
        let parent = if i == 0 { 0 } else { node.parent };
        let p = &tree.nodes[parent];
        let r = dirrec(&[1], p.lba, p.size_bytes, 0x02);
        buf[off..off + r.len()].copy_from_slice(&r);
        off += r.len();
        // потомки
        for &c in &node.children {
            let ch = &tree.nodes[c];
            let (flags, size) = match &ch.kind {
                Kind::Dir => (0x02u8, ch.size_bytes),
                Kind::File(d) => (0x00u8, d.len() as u32),
            };
            let r = dirrec(ch.name.as_bytes(), ch.lba, size, flags);
            buf[off..off + r.len()].copy_from_slice(&r);
            off += r.len();
        }
    }

    // ---- Данные файлов ----
    for i in 0..tree.nodes.len() {
        if let Kind::File(data) = &tree.nodes[i].kind {
            let base = tree.nodes[i].lba as usize * SECTOR;
            out[base..base + data.len()].copy_from_slice(data);
        }
    }

    // ---- El Torito: каталог загрузки ----
    if let (Some(cat), Some(bnode), Some(spec)) = (catalog_sector, boot_node, &vol.boot) {
        let base = cat as usize * SECTOR;
        let mut s = vec![0u8; SECTOR];
        // Заголовок проверки (Validation Entry)
        s[0] = 0x01;
        s[1] = 0x00; // платформа 80x86
        s[30] = 0x55;
        s[31] = 0xAA;
        // контрольная сумма: сумма 16 слов = 0
        let mut sum: u16 = 0;
        for k in 0..16 {
            let w = u16::from_le_bytes([s[k * 2], s[k * 2 + 1]]);
            sum = sum.wrapping_add(w);
        }
        let cksum = (0u16).wrapping_sub(sum);
        s[28..30].copy_from_slice(&cksum.to_le_bytes());
        // Начальная/загрузочная запись
        let mut e = [0u8; 32];
        e[0] = 0x88; // загрузочная
        e[1] = 0x00; // без эмуляции
        e[2..4].copy_from_slice(&spec.load_segment.to_le_bytes());
        e[6..8].copy_from_slice(&spec.sector_count.to_le_bytes());
        e[8..12].copy_from_slice(&tree.nodes[bnode].lba.to_le_bytes());
        s[32..64].copy_from_slice(&e);
        out[base..base + SECTOR].copy_from_slice(&s);
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_volume() -> Volume {
        Volume {
            id: "AXYEVSI_TEST".into(),
            entries: vec![
                Entry {
                    path: "live/vmlinuz".into(),
                    data: b"KERNEL--DATA".to_vec(),
                },
                Entry {
                    path: "live/initramfs.img".into(),
                    data: b"INITRD".to_vec(),
                },
                Entry {
                    path: "boot/grub/grub.cfg".into(),
                    data: b"menuentry {}".to_vec(),
                },
                Entry {
                    path: "axy/pkgs/hello.axy".into(),
                    data: vec![0xAB; 5000],
                },
            ],
            boot: None,
        }
    }

    // --- Минимальный читатель ISO для проверки корректности ---
    fn u32le(b: &[u8], o: usize) -> u32 {
        u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
    }

    fn read_dir(iso: &[u8], lba: u32, size: u32, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) {
        let base = lba as usize * SECTOR;
        let end = base + size as usize;
        let mut off = base;
        while off + 33 <= end {
            let len = iso[off] as usize;
            if len == 0 {
                // конец записей в секторе — перейти к следующему сектору
                off = ((off / SECTOR) + 1) * SECTOR;
                continue;
            }
            let ext = u32le(iso, off + 2);
            let dsize = u32le(iso, off + 10);
            let flags = iso[off + 25];
            let name_len = iso[off + 32] as usize;
            let name = &iso[off + 33..off + 33 + name_len];
            off += len;
            if name_len == 1 && (name[0] == 0 || name[0] == 1) {
                continue; // "." и ".."
            }
            let nm = String::from_utf8_lossy(name).to_string();
            let nm = nm.trim_end_matches(";1").to_string();
            let full = if prefix.is_empty() {
                nm.clone()
            } else {
                format!("{prefix}/{nm}")
            };
            if flags & 0x02 != 0 {
                read_dir(iso, ext, dsize, &full, out);
            } else {
                let tb = ext as usize * SECTOR;
                out.push((full, iso[tb..tb + dsize as usize].to_vec()));
            }
        }
    }

    #[test]
    fn pvd_magic_and_volume_id() {
        let iso = build(&sample_volume()).unwrap();
        assert_eq!(&iso[16 * SECTOR + 1..16 * SECTOR + 6], b"CD001");
        assert_eq!(iso[16 * SECTOR], 1);
        let vid = &iso[16 * SECTOR + 40..16 * SECTOR + 72];
        assert!(vid.starts_with(b"AXYEVSI_TEST"));
    }

    #[test]
    fn roundtrip_files() {
        let vol = sample_volume();
        let iso = build(&vol).unwrap();
        // корневой каталог из PVD (offset 156)
        let pvd = 16 * SECTOR;
        let root_lba = u32le(&iso, pvd + 156 + 2);
        let root_size = u32le(&iso, pvd + 156 + 10);
        let mut found = Vec::new();
        read_dir(&iso, root_lba, root_size, "", &mut found);
        let mut got: Vec<(String, Vec<u8>)> = found
            .into_iter()
            .map(|(p, d)| (p.to_uppercase(), d))
            .collect();
        got.sort_by(|a, b| a.0.cmp(&b.0));
        let mut want: Vec<(String, Vec<u8>)> = vol
            .entries
            .iter()
            .map(|e| (e.path.to_uppercase(), e.data.clone()))
            .collect();
        want.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(got, want);
    }

    #[test]
    fn boot_record_present_when_boot_given() {
        let mut vol = sample_volume();
        vol.entries.push(Entry {
            path: "boot/eltorito.img".into(),
            data: vec![0x90; 4096],
        });
        vol.boot = Some(BootSpec {
            image_path: "boot/eltorito.img".into(),
            load_segment: 0,
            sector_count: 4,
        });
        let iso = build(&vol).unwrap();
        // Boot Record Volume Descriptor в секторе 17
        let br = 17 * SECTOR;
        assert_eq!(iso[br], 0);
        assert_eq!(&iso[br + 1..br + 6], b"CD001");
        assert_eq!(&iso[br + 7..br + 7 + 23], b"EL TORITO SPECIFICATION");
        // каталог загрузки
        let cat = u32le(&iso, br + 71) as usize * SECTOR;
        assert_eq!(iso[cat], 0x01); // validation entry
        assert_eq!(iso[cat + 30], 0x55);
        assert_eq!(iso[cat + 31], 0xAA);
        // контрольная сумма слов = 0
        let mut sum: u16 = 0;
        for k in 0..16 {
            sum = sum.wrapping_add(u16::from_le_bytes([iso[cat + k * 2], iso[cat + k * 2 + 1]]));
        }
        assert_eq!(sum, 0);
        assert_eq!(iso[cat + 32], 0x88); // загрузочная запись
    }
}
