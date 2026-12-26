# axyiso — сборщик ISO для axyevsi

Генератор загрузочных образов `axyevsi`. Встроенный писатель ISO 9660 Level 2 + El Torito
(BIOS, no-emulation) реализован **на чистом Rust** — не требует `mkisofs`/`xorriso`, поэтому
собирается и тестируется на любой ОС. Для гибридного BIOS+UEFI есть бэкенд `xorriso`
(нужен Linux-хост).

## Возможности

- ISO 9660 Level 2, таблицы путей L и M, дерево каталогов, El Torito BIOS.
- Конвейер: `rootfs → squashfs → live/ (ядро, initramfs) → grub.cfg → ISO`.
- Два бэкенда упаковки: `rust` (встроенный) и `xorriso` (гибрид BIOS+UEFI).
- Полное покрытие юнит-тестами (PVD, обход дерева, El Torito) + внешний верификатор.

## Использование

```sh
cargo build --release -p axyiso

# 1. Быстрый файловый ISO (без squashfs) — проверка формата
axyiso build --skip-rootfs --out iso/out/axyevsi.iso

# 2. Только подготовить staging-дерево
axyiso build --skip-rootfs --skip-iso --out iso/out/axyevsi.iso

# 3. Полноценный live-ISO из подготовленного корня системы
#    (нужен mksquashfs из squashfs-tools; ядро берётся из <rootfs>/boot/vmlinuz*)
axyiso build --rootfs /mnt/axyevsi --out iso/out/axyevsi.iso

# 4. Загрузочный ISO: указать готовый El Torito BIOS-образ (grub i386-pc-eltorito)
grub-mkstandalone -O i386-pc-eltorito -o boot.img \
    "boot/grub/grub.cfg=/path/grub.cfg"
axyiso build --rootfs /mnt/axyevsi --eltorito boot.img --out iso/out/axyevsi.iso

# 5. Гибридный BIOS+UEFI (Linux-хост, xorriso)
axyiso build --rootfs /mnt/axyevsi --backend xorriso --out iso/out/axyevsi.iso
```

## Проверка образа

```sh
python iso/tools/verify_iso.py iso/out/axyevsi.iso   # независимый разбор PVD/дерева/El Torito
```

Образ также монтируется штатным CDFS-драйвером ОС (Windows `Mount-DiskImage`, Linux `mount -o loop`).

## Структура

| Файл | Назначение |
|---|---|
| `src/iso9660.rs` | Встроенный генератор ISO 9660 + El Torito (ядро, с тестами). |
| `src/pipeline.rs` | Конвейер сборки: squashfs → live → grub → ISO. |
| `src/platform.rs` | Поиск/запуск утилит, обход дерева, mksquashfs. |
| `src/xorriso.rs` | Бэкенд гибридного BIOS+UEFI через xorriso. |
| `tools/verify_iso.py` | Внешний верификатор образа. |

## Ограничения

Встроенный бэкенд — ISO 9660 Level 2 без Rock Ridge/Joliet: имена в верхнем регистре.
Для POSIX-прав/длинных имён и UEFI используйте `--backend xorriso`.
