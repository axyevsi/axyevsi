# Установщик axyevsi

`axyevsi-installer` — установщик системы, написанный на Rust (ratatui + crossterm).
Ставит систему **через собственный пакетный менеджер `axy`** (через `AXY_ROOT`),
а не через pacman. Поддерживает 5 вариантов окружения/сессии:
**xyevi, Hyprland, Niri, vxwm, XFCE**.

## Режимы запуска

| Команда | Назначение |
|---|---|
| `axyevsi-installer` (или `tui`) | Интерактивный TUI-мастер |
| `axyevsi-installer tui --real` | TUI с реальными изменениями на диске (root) |
| `axyevsi-installer desktops` | Список доступных DE/WM |
| `axyevsi-installer plan <de>` | План установки для DE (без изменений) |
| `axyevsi-installer install ...` | Неинтерактивная установка из флагов |

По умолчанию везде **dry-run**. Реальные операции — только с `--real` и под root.

## Шаги TUI-мастера (7 шагов)

1. **Диск** — выбор целевого диска (из `/sys/block`, с именем и размером).
2. **Файловая система** — `ext4` / `xfs` / `btrfs`.
3. **Окружение / WM** — xyevi / Hyprland / Niri / vxwm / XFCE.
4. **Доп. пакеты** — multiselect групп (приложения, сеть, звук, шрифты, dev, браузер).
5. **Параметры системы** — hostname, timezone, locale, keymap.
6. **Пользователь** — имя и пароль (группы wheel, video, audio).
7. **Подтверждение** — сводка и запуск установки.

## Что делает установка (трейт `Installer`)

Порядок операций над целевым корнем:

1. `partition_and_format` — GPT: ESP(512M, fat32) + swap(4G) + root; `mkfs` по ФС.
   Поддержка именования разделов SATA (`sda3`) и nvme/mmcblk (`nvme0n1p3`).
2. `mount_target` — монтирует root и ESP в `/boot/efi`.
3. `bootstrap_packages` — `AXY_ROOT=<root> axy sync` + `axy install <пакеты>`.
4. `write_os_release` — `/etc/os-release`.
5. `configure_system` — hostname/hosts/locale.conf/locale.gen/vconsole.conf,
   `localtime`-симлинк, `locale-gen` в chroot.
6. `create_user` — `useradd` + `chpasswd`.
7. `install_bootloader` — GRUB: EFI (`x86_64-efi`) при наличии `/sys/firmware/efi`,
   иначе BIOS (`i386-pc`) на диск; затем `grub-mkconfig`.
8. `finalize` — `genfstab` в `/etc/fstab`.

Все операции абстрагированы трейтом: `RealSystem` (реально) и `DryRun`
(записывает шаги в лог) — это позволяет прогонять и тестировать мастер
без изменений на диске.

## Неинтерактивная установка

```sh
axyevsi-installer install \
  --disk /dev/sda --de xyevi --fs btrfs \
  --root /mnt/axyevsi --user demo --password secret \
  --hostname axy --timezone Europe/Moscow \
  --locale ru_RU.UTF-8 --keymap ru --real
```

Без `--real` — печатает полный план и выполняет dry-run.

## Тесты

`cargo test -p axyevsi-installer`:
- именование разделов SATA/nvme/mmcblk;
- `DryRun` фиксирует все 8 шагов;
- дефолтный `SystemConfig` корректен.

## Покрытие пакетов (проверено)

Установщик ставит систему из нашего репозитория через `axy`. Минимальный
проверенный набор — **14 пакетов** (см. `docs/proof/verification.md`):
`linux-libc-headers, glibc, zlib, ncurses, bash, coreutils, readline, sqlite,
util-linux, kmod, systemd, xyevi, xyevi-shell, axyevsi-artwork`.

Эти пакеты собираются нашими рецептами, ставятся нашим `axy` и дают **загружаемую
систему** на своём ядре `7.3.11-axyevsi` (bash, mount, modprobe, sqlite3,
systemd — проверено на живой загрузке).

> **Известный разрыв:** каталог DE в `installer/src/desktops.rs` пока ссылается
> на пакеты X-стека (`xorg-server`, `xorg-xinit`, `makedepend`), которых в
> репозитории ещё нет. Полный графический X-стек (~15 X-библиотек) — следующий
> milestone; сейчас в репозитории есть лёгкий Rust-DE (xyevi + xyevi-shell +
> artwork). Установка `--de xyevi` на минимальном наборе проходит, но рисует WM
> только после добавления X-стека.

## Файлы

- `installer/src/main.rs` — CLI (tui/desktops/plan/install).
- `installer/src/tui.rs` — TUI-мастер (7 шагов).
- `installer/src/system.rs` — трейт `Installer`, `RealSystem`, `DryRun`, `SystemConfig`, определение дисков.
- `installer/src/desktops.rs` — каталог 5 DE/WM, базовые пакеты, доп. группы.
