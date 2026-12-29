# axyevsi

**axyevsi** — независимый (L3) дистрибутив Linux, написанный на Rust.

Своя пакетная база, свой менеджер пакетов `axy`, свой установщик, свой оконный
менеджер `xyevi` (X11) с собственной оболочкой. Переиспользуется glibc, ядро
Linux, systemd и тулчейн — всё «дистрибутивное» написано нами на Rust.

## Состав репозитория

| Каталог | Назначение |
|---|---|
| `axy/` | Пакетный менеджер `axy` (Rust). Формат `.axy`, репозиторий, зависимости. |
| `axybuild/` | Сборщик пакетов из рецептов `.axyscript` (fetch → build → install → repo-add). |
| `installer/` | Установщик системы (Rust): выбор DE/пакетов, разметка, bootstrap. |
| `recipes/` | Рецепты сборки пакетов (`.axyscript`). |
| `repo/` | Локальное дерево репозитория (индекс + `.axy`). |
| `bootstrap/` | Скрипты/тулчейн для сборки базовой системы в chroot. |
| `iso/` | Сборка ISO-образа. |
| `desktop/xyevi/` | Оконный менеджер `xyevi` (X11, Rust, KDL-конфиг). |
| `desktop/xyevi-shell/` | Оболочка (панель, настройки) для `xyevi` (Slint). |
| `branding/` | Логотип, ASCII-арт для fastfetch, палитра, иконки. |
| `docs/` | Документация: формат пакетов, архитектура. |

## Сборка `axy`

```sh
cargo build --release -p axy       # бинарь: target/release/axy
cargo test  -p axy                 # юнит-тесты
```

## Быстрый старт (локальный репозиторий)

```sh
# собрать пакет из каталога со stage (manifest.json + payload/)
axy repo-add ./stage/mypkg ./repo

# указать репозиторий и корень
export AXY_ROOT=/            # или путь к chroot
export AXY_REPOS=file:///path/to/repo   # или https://repo.axyevsi.org/x86_64

axy sync
axy search foo
axy install foo
axy list
axy remove foo
```

## Статус

- [x] **Фаза 1** — пакетный менеджер `axy`: формат `.axy`, индекс репозитория,
      разрешение зависимостей, установка/удаление, сироты, владение файлами,
      подпись индекса (minisign), e2e-тесты.
- [x] **Фаза 2** — `axybuild` (сборочный движок рецептов), 10 рецептов базовых
      пакетов (glibc, bash, coreutils, systemd, …), `bootstrap/` для сборки
      базовой системы в chroot через собственный `axy`.
- [x] **Фаза 3** — установщик (`axyevsi-installer`): графический мастер на Slint
      (5 шагов: приветствие → диск/ФС → окружение → система → установка) и TUI-визард
      (ratatui); выбор окружения (xyevi/Hyprland/Niri/XFCE), реальная установка на
      диск: GPT (BIOS bios_grub / UEFI ESP) + swap + root (ext4/XFS/BTRFS), установка
      175+ пакетов через `axy`, `dracut`-initramfs, GRUB (BIOS/UEFI), `fstab`,
      пользователь, локаль, часовой пояс, автозапуск графической сессии.
- [x] **Фаза 4** — `xyevi` WM (три режима: оконник/2D-канвас/Niri-scroll) + `xyevi-shell`
      (панель и настройки на Slint, IPC по сокету, KDL-конфиг).
- [x] **Фаза 5** — `axyiso`: сборка ISO (встроенный генератор ISO 9660 + El Torito на Rust,
      либо гибридный BIOS+UEFI через xorriso), конвейер rootfs→squashfs→live→grub→ISO.
- [x] **Фаза 6 (v0.2.0)** — live-ISO грузится сразу в графический установщик на весь экран;
      реальная установка на диск → перезагрузка → установленная axyevsi с xyevi + xyevi-shell.
      Репозиторий `axy`: 441 пакет (офлайн-репозиторий встроен в ISO).

## Что нового в 0.2.2

- **Исправлена кнопка «Перезагрузить»**: `eject` ISO выполняется в фоне с таймаутом, затем
  `systemctl reboot --no-block`, при необходимости — принудительный `reboot -f`/sysrq;
  в карточке прогресса появляется статус «Перезагрузка…».
- **Исправлены клики по всем элементам установщика**: выбор диска, файловой системы
  (ext4/XFS/BTRFS), окружения (xyevi/Hyprland/Niri/XFCE), доп. наборов, переключатель
  «реальная установка» и переходы по шагам в боковой панели (callback'и `InstallerState.*`
  заменены на подключённые `root.*`).
- Порядок загрузки в новых ВМ — диск → DVD; установщик извлекает установочный носитель
  перед перезагрузкой; в меню есть пункт `Boot installed system from hard disk`.

## Что нового в 0.2.1

- **Фирменное меню загрузчика**: `Install axyevsi`, `Live desktop`, `Boot installed
  system from hard disk`, `Safe mode (nomodeset)`; автозапуск установщика через 8 с.
- **`axy install <пакет>` работает без `AXY_REPOS`** — репозиторий по умолчанию
  GitHub-релиз `rolling` (например: `sudo axy sync && sudo axy install fastfetch`).
- **Горячие клавиши xyevi в духе Niri**: `Super+T` — терминал, `Super+D` — меню приложений,
  `Super+Q` — закрыть окно, `Super+J/K` — окна, `Super+Shift+J/K` — переставить окно,
  `Super+1…9` / `Super+Shift+1…9` — рабочие столы, `Super+R/A/S` — тайлинг/холст/прокрутка,
  `Super+Shift+R` — перечитать конфиг, `Super+Shift+E` — выход. Системный
  `/etc/xyevi/config.kdl` читается, если нет пользовательского.
- **Холст (canvas)**: панорама перетаскиванием левой кнопкой мыши по фону; `Super+стрелки/HJKL`
  — панорама, `Super+Shift+…` — двигать окно, `Super+= / −` — масштаб, `Super+O` — обзор.
- **Приветственная карточка «Горячие клавиши»** при входе в рабочий стол (как в Niri):
  по центру, закрывается любой клавишей или кликом мыши.

## Установка axyevsi 0.2.2

1. Скачайте `axyevsi-0.2.2-live.iso` из релиза
   [v0.2.2](https://github.com/axyevsi/axyevsi/releases/tag/v0.2.2) и запишите
   на флешку (`dd`/Rufus/Etcher) или подключите как CD-ROM в QEMU/VirtualBox.
2. Загрузитесь с носителя — в меню выберите `Install axyevsi 0.2.2` (запустится само через
   8 секунд); `Live desktop` — демо-режим без установки, `Boot installed system from hard
   disk` — загрузка уже установленной системы.
3. Выберите диск (данные на нём будут удалены), ФС (ext4/XFS/BTRFS), окружение
   (xyevi / Hyprland / Niri / XFCE), заполните имя компьютера, пользователя, пароль,
   при желании отметьте дополнительные наборы и нажмите «К установке» → «Начать установку».
4. Дождитесь 100% и нажмите «Перезагрузить» — компьютер загрузится с диска в
   установленную axyevsi.

Подробный отчёт о проверке — [`docs/proof/verification.md`](docs/proof/verification.md).

## Поддержка и сотрудничество

Проект открыт для помощи, идей и сотрудничества — буду рад контрибьюторам и партнёрам.

- Почта: ms.trodware@gmail.com
- Telegram: https://t.me/axyevsi

## Сборка ISO (`axyiso`)

```sh
cargo build --release -p axyiso

# файловый ISO (проверка формата, без squashfs)
axyiso build --skip-rootfs --out iso/out/axyevsi.iso

# полноценный live-ISO из подготовленного корня
axyiso build --rootfs /mnt/axyevsi --eltorito boot.img --out iso/out/axyevsi.iso

# гибридный BIOS+UEFI (Linux-хост, нужен xorriso)
axyiso build --rootfs /mnt/axyevsi --backend xorriso --out iso/out/axyevsi.iso
```
