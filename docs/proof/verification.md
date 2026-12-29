# Проверка системы axyevsi — отчёт

Документ фиксирует сквозную проверку: **14 пакетов собраны из наших рецептов →
установлены нашим `axy` в целевой корень → система грузится на своём ядре
`7.3.11-axyevsi` → весь базовый userland работает.**

## 1. Набор пакетов (14 шт.) — собран нашими рецептами

Каждый пакет собран нашим `axybuild` из `recipes/*.axyscript` в `.axy`-пакеты
и сложен в наш репозиторий (`axy repo-add`).

| Пакет | Версия | Роль |
|---|---|---|
| linux-libc-headers | 6.10 | заголовки ядра для glibc |
| glibc | 2.40 | libc (переиспользование разрешено) |
| zlib | 1.3.1 | сжатие |
| ncurses | 6.5 | терминал |
| bash | 5.2.37 | shell |
| coreutils | 9.5 | базовые утилиты |
| readline | 8.2 | редактирование строки |
| sqlite | 3.46.1 | БД (зависимость systemd) |
| util-linux | 2.40.2 | mount/umount/lsblk/blkid |
| kmod | 33 | modprobe/insmod/lsmod |
| systemd | 256 | init/менеджер сервисов |
| xyevi | 0.1.0 | оконный менеджер (Rust) |
| xyevi-shell | 0.1.0 | оболочка/панель (Slint) |
| axyevsi-artwork | 0.1.0 | брендинг/палитра |

Проверка репозитория:

```
$ axy sync
Synchronized repository index: 14 package(s) available.
```

## 2. Установка на целевой корень нашим пакетным менеджером

Установка идёт **не** копированием файлов, а нашим `axy` с `AXY_ROOT`:

```sh
export AXY_ROOT=/opt/inst-root AXY_REPOS="file:///opt/axysrc2/repo"
axy sync
axy install linux-libc-headers glibc zlib ncurses bash coreutils \
            readline sqlite util-linux kmod systemd \
            xyevi-shell axyevsi-artwork xyevi
```

```
$ axy list
axyevsi-artwork          0.1.0
bash                     5.2.37
coreutils                9.5
glibc                    2.40
kmod                     33
linux-libc-headers       6.10
ncurses                  6.5
readline                 8.2
sqlite                   3.46.1
systemd                  256
util-linux               2.40.2
xyevi                    0.1.0
xyevi-shell              0.1.0
zlib                     1.3.1
```

## 3. Загрузка на своём ядре (QEMU, virtio-диск, BIOS)

Корень собран в ext4-образ (`mkfs.ext4 -d`), грузится нашим ядром
`/opt/axystage/live/vmlinuz` (собственный билд из linux-7.3.11 + `-axyevsi`),
`init=/init` (статический smoke-тест), диск подключён как `/dev/vda`.

Реальный лог загрузки:

```
#  axyevsi FULL SYSTEM BOOT (14 pkgs via own axy)      #
[axyevsi] kernel : 7.3.11-axyevsi  (own build)
[axyevsi] rootfs : ext4 on /dev/vda, installed by axy

=== axyevsi userspace smoke test ===
bash         : GNU bash, version 5.2.37(1)-release (x86_64-pc-linux-gnu)
uname -r     : 7.3.11-axyevsi
os-release   : PRETTY_NAME="axyevsi Linux (wine)"
/usr/bin cnt : 290
mount(tmpfs) : OK / umounted
modprobe ver : kmod version 33
sqlite3      : 42
systemd ver  : systemd 256 (256)
systemctl    : systemd 256 (256)
identity     : uid=0(root) gid=0(root) groups=0(root)
=== ALL GOOD ===

[axyevsi] smoke exit=0
[axyevsi] ***** SYSTEM PROOF COMPLETE *****
```

Что доказано:
- ядро — **наше** (`uname -r` = `7.3.11-axyevsi`);
- `/etc/os-release` — `PRETTY_NAME="axyevsi Linux (wine)"`;
- **290** бинарников в `/usr/bin`;
- **mount/umount** (util-linux) реально монтируют и размонтируют tmpfs;
- **modprobe/lsmod** (kmod 33) работают;
- **sqlite3** выполняет SQL (`SELECT` вернул `42`);
- **systemd 256** запускается (`systemd --version`, `systemctl --version`);
- `xyevi` и `xyevi-shell` присутствуют в `/usr/bin`;
- работа под root.

## 4. Графическая X-сессия: Xorg + xyevi + xyevi-shell (QEMU)

X11-стек (Xorg 26.1.0, modesetting, libinput, xterm 414, шрифты, xkeyboard-config
и библиотеки X11/XCB) перепакован из бинарных пакетов Arch в формат `.axy`
скриптами из `docs/proof/gfx/` (`resolve3.py`, `importer.py`, `import4.py`) и
установлен нашим `axy` в корень `/opt/gfxroot` — **129 пакетов**, в репозитории
**140 `.axy`** (138 X-пакетов + `fastfetch` и `yyjson`). Для winit/Slint
дополнительно добавлены `libxkbcommon`,
`libxkbcommon-x11`, `libxi`, `libxcursor`, `libxinerama`, `libxfixes`: winit
загружает Xlib через `dlopen`, поэтому обычные зависимости pacman их не тянут.

Загрузка на своём ядре `7.3.11-axyevsi` (QEMU, `-vga std`, virtio-диск,
статический `/init` → `/tmp/gfxboot.sh`, 1024×768):

```
#  axyevsi FULL GRAPHICAL BOOT PROOF (Xorg + xyevi + xyevi-shell)
[axyevsi] kernel : 7.3.11-axyevsi
[axyevsi] rootfs : axyevsi ext4 on /dev/vda
[gfxboot] modprobe bochs
bochs loaded
[gfxboot] /dev/dri: card0
[gfxboot] /dev/input: event0 event1
[gfxboot] setxkbmap test:
rules:      evdev
model:      pc105
layout:     us
SETXKBMAP_OK
[gfxboot] xyevi log:
xyevi: запущен, режим = tiling (gaps 8/12, border 2)
[gfxboot] shell log:
Error watching for xdg desktop settings: ... (некритично: нет /run/user/0/bus)
```

Скриншот, снятый из QEMU через monitor `screendump` (PPM → PNG):

![Xorg + xyevi + xyevi-shell в QEMU](xyevi-graphical-desktop.png)

На скриншоте: слева окно `xterm` (`XTERM_RUN_OK`), справа панель
**xyevi-shell** (Slint): индикатор режима `tiling`, рабочие столы 1–9,
подпись `xyevi-panel`.

Что доказано:
- Xorg 1.26.1 (modesetting) работает на `/dev/dri/card0` в QEMU;
- `xyevi` — наш тайловый WM — запускается и управляет окнами;
- `xyevi-shell` (Slint/winit) рендерит панель поверх X11;
- `xterm` запускается как X-клиент, `setxkbmap` настраивает раскладку;
- всё это работает на нашем ядре `7.3.11-axyevsi` с rootfs, установленным
  нашим `axy`.

## 5. Live-ISO с графикой: Xorg + xyevi + xyevi-shell + fastfetch

X11-стек (118 пакетов из нашего репозитория, включая `xorg-server 26.1.0`,
`xf86-input-libinput`, `xterm`, `ttf-dejavu`, `fastfetch 2.73.1` и `yyjson`)
установлен нашим `axy` в корень live-ISO `/opt/axyroot`. Автозапуск —
systemd-юнит `xyevi-session.service` (`/usr/bin/xyevi-session-launch`,
см. `docs/proof/gfx/live-xyevi-session.*`): `modprobe bochs` → `Xorg :0`
(modesetting, 1280×800) → `xyevi` → `xyevi-shell` → `xterm`, в котором сразу
выполняется `fastfetch --logo /usr/share/axyevsi/ascii/logo-ansi.txt`;
`getty@tty1` замаскирован (`→ /dev/null`), логи лаунчера идут в `/dev/kmsg`.

Лог загрузки ISO в QEMU (`-cdrom axyevsi.iso -boot d -vga std`):

```
[xyevi-session] unit starting
[launch] start v10 (modprobe bochs + direct Xorg)
[launch] dri: card0
[launch] xorg pid 711
[launch] after loop socket=X0
[launch] xorg alive
[launch] rules:      evdev
[launch] model:      pc105
[launch] layout:     us
[launch] clients spawned
[launch] xyevi: запущен, режим = tiling (gaps 8/12, border 2)
[launch] Output Virtual-1 using initial mode 1280x800 +0+0
```

Скриншот загруженного live-ISO (QEMU monitor `screendump` → PNG):

![Live-ISO: xterm с fastfetch и панель xyevi-shell](iso-graphical-live.png)

На скриншоте (обычный вид):
- сверху — панель **xyevi-shell**: логотип axyevsi, часы/дата, воркспейсы 1–9,
  CPU/RAM/звук/сеть/батарея, кнопки `i` и `⚙`;
- по центру — тёмный **xterm** с **fastfetch**: `OS: axyevsi Linux 0.1 (wine)`
  `x86_64`, `Kernel: Linux 7.3.11-axyevsi`, `Display: 1280x800`, `xterm 414`,
  `QEMU`, в цветах палитры `axyevsi-wine`;
- снизу — мини-док **xyevi-dock** с запущенным приложением (`>_`), индикатором
  активного окна, разделителем и кнопкой «все приложения» (сетка 2×2);
- вокруг окна видны обои `xyevi-wallpaper` (отступ 16 px, рамка `#D98A9B`).

Демо-режим (`axy.demo=1`): обои, верхняя панель, открытый лаунчер всех
приложений и карточка «О системе» поверх него, нижний док:

![Рабочий стол axyevsi: лаунчер, «О системе», панель и док](desktop-launcher.png)

Центр управления (правая выезжающая панель, кнопка `≡` в верхней панели):

![Центр управления xyevi-shell: плитки, календарь, RAM/диск, действия](desktop-sidebar.png)

Окно настроек (вкладки слева, содержимое и контролы выровнены по левому краю):

![Настройки xyevi-shell: окна и рабочий стол](desktop-settings.png)

### Оформление рабочего стола (xyevi + xyevi-shell 0.1.1)

- **Типографика и иконки**: основной шрифт всех окон — **Infinix Display**
  (подключён в `.slint` как `ui/fonts/InfinixDisplay-Regular.ttf`, продублирован
  в ISO `/usr/share/fonts/truetype/infinix/`); иконки панели, дока, сайдбара и
  лаунчера — векторные SVG-пути (`ui/icons.slint`, `VIcon`/`FIcon`), не зависят
  от символов шрифта.
- **Верхняя панель — плавающий «остров»** (`xyevi-shell`, окно `xyevi-shell`,
  1160×42, скруглённая 21 px, блик по кромке): настоящий логотип axyevsi (PNG),
  часы и дата, по центру круглые воркспейсы 1–9 (клик — переключение), справа
  пилюли CPU/RAM/звук/сеть/батарея и векторные кнопки `i`, `≡`, настройки,
  питание; hover-анимации и плавная смена активного воркспейса. `xyevi`
  центрирует панель с отступом 6 px и резервирует верхнюю полосу, не тайля её.
- **Меню питания** (`xyevi-shell power`, кнопка ⏻ в панели): плавающая карточка
  с кнопками «Перезагрузить», «Выключить» (`systemctl`), «Отмена» и slide-in
  анимацией.
- **Бесконечный 2D-холст (DriftWM-style)** — режим `canvas` (включён по
  умолчанию в live-конфиге): у окон мировые координаты, новые окна
  раскладываются спиралью вокруг начала координат; камера и зум:
  `Super+стрелки`/`Super+HJKL` — панорама (200 px), `Super+Shift+стрелки` —
  двигать активное окно (90 px), `Super+=`/`Super+-` — зум 0.25×…1.6×,
  `Super+O` — обзор всех окон (fit-to-view, повторно — возврат камеры).
  Проверено в QEMU: `sendkey meta_l-right` ×3 сдвигает окно на 600 px,
  `meta_l-o` возвращает обзор/центрирование. Цифры воркспейсов — моноширинный
  `DejaVu Sans Mono`.
- **Обои** `xyevi-wallpaper`: градиентные «винные горы», звёзды, брендинг и
  плавно дрейфующие световые пятна (анимация Slint 5 с); окно-фон всегда внизу.
- **Нижний мини-док** `xyevi-shell dock` (окно `xyevi-dock`, ширина
  `101 + 56 × N` px, высота 66, плавает по центру снизу, выезжает с анимацией):
  три закреплённых приложения всегда на месте — терминал, настройки, «О системе»
  (клик запускает, если не открыто, и фокусирует окно, если открыто), плюс
  остальные запущенные окна текущего воркспейса (из `tasks` в IPC-статусе WM),
  индикатор активного/запущенного; вертикальная чёрточка-разделитель и кнопка
  «сетка» — открывает меню всех установленных приложений. WM резервирует низ
  экрана и обновляет X Shape при изменении ширины дока.
- **Лаунчер** `xyevi-shell launcher` (rofi-подобный): поиск по приложениям
  (`.desktop` + встроенные), поле с плейсхолдером «Поиск приложений», превью с
  прозрачным логотипом, список с подсветкой, slide-in анимация; окно плавающее
  по центру.
- **«О системе»** `xyevi-shell info`: карточка в стиле fastfetch (Distro, Kernel,
  CPU, GPU, Uptime, Shell, Host) со slide-in анимацией; плавает справа снизу
  поверх лаунчера и над доком.
- **Центр управления** `xyevi-shell sidebar` (кнопка `≡` в панели, окно
  `xyevi-sidebar`, 360×648, выезжает справа): шапка с логотипом и uptime,
  плитки Сеть/Звук/Терминал/Лаунчер, часы + календарь текущего месяца
  (Пн–Вс, генерируется в Rust), плитки RAM/диск с барами, кнопки действий
  (Лаунчер, О системе, Терминал, Reload WM) и сводка (Ядро, Сеть, Батарея).
  WM позиционирует её справа под верхней панелью поверх остальных окон.
- **Док**: цветные градиентные иконки приложений (терминал — янтарный,
  настройки — фиолетовый, инфо — синий), при наведении плавно увеличиваются
  (46→54 px, скругление 14→16 px), как в macOS; ширина дока подстраивается под
  число элементов (закреплённые + запущенные приложения).
- **Настройки** (`xyevi-shell settings`): все вкладки, заголовки секций, строки
  и элементы управления выровнены по левому краю и центрированы по вертикали;
  окно заполняет рабочую область WM, карточки секций тянутся на всю ширину,
  подписи строк — фиксированная левая колонка, контролы (NumField, слайдер,
  чекбокс, значения) начинаются на одной вертикали.
- **xterm** — тёмная тема wine (`#1B0710`/`#F2D9E0`), fastfetch в цветах
  палитры; конфиг `xyevi` с `gaps_outer 16`, `smart_gaps false` и рамкой
  `#D98A9B` показывают обои вокруг окна.
- Демо-режим для скриншотов: параметр ядра `axy.demo=1` (`SLINT_BACKEND=winit-software`).

## 6. Установщик v0.2.0: ISO → установка на диск → axyevsi

Релиз **v0.2.0 (wine)**: live-ISO (2 034 827 264 байт, SHA-256
`aaa64eb60341d7dc020c045c9ecb8afeafac6605484147d6d77dd5101f25a757`)
загружается **сразу в графический установщик на весь экран** — без рабочего
стола, панели, дока и терминала. В меню загрузчика:

- **«Установка axyevsi»** (по умолчанию) — Xorg + `xyevi` (tiling) + обои +
  `axyevsi-installer gui --real`; реальный режим включён, переключателем можно
  выключить (демо без изменения диска);
- **«axyevsi live (рабочий стол)»** — обычный live-десктоп xyevi;
- **«axyevsi live (safe mode)»** — `nomodeset`.

### Репозиторий `axy`: 441 пакет

К 409 пакетам v13 добавлены `grub`, `efibootmgr`, `dosfstools`, `xfsprogs`,
`btrfs-progs`, `sudo`, `parted`, `arch-install-scripts`, `dracut`, `cpio`,
`systemd-sysvcompat` и собственный пакет **`axyevsi-session` 0.2.0**
(`/usr/bin/axyevsi-session`, systemd-юнит `axyevsi-session.service`,
`/etc/X11/xorg.conf`, `/etc/axyevsi/session`). Устаревшие базовые пакеты
собственной сборки заменены актуальными версиями Arch: `glibc 2.44`,
`systemd 263`, `bash 5.3`, `coreutils 9.12`, `util-linux 2.42`, `kmod 34.4`,
`ncurses 6.6`, `readline 8.3`, `sqlite 3.55`, `zlib 1.4` — теперь целевая
система и наши бинарники (`axy`, `xyevi`, `xyevi-shell`, установщик) работают
с одной glibc. В `axy` исправлена установка usrmerge-симлинков (`usr/sbin`,
`usr/lib64`): каталог, созданный предыдущими пакетами, переносится в цель
ссылки и заменяется симлинком. Цикл `gdk-pixbuf2 → glycin → librsvg` разорван
(у `gdk-pixbuf2` убрана необязательная runtime-зависимость `glycin`).

### Реальная установка на диск (`RealSystem`)

- **Разметка GPT**: BIOS — `bios_grub` 2 MiB + swap 4 GiB + root (остальное);
  UEFI — ESP 512 MiB FAT32 + swap + root. `wipefs`, `parted`, `mkswap`/`swapon`,
  `mkfs.ext4` / `mkfs.xfs` / `mkfs.btrfs`.
- **Пакеты**: `AXY_ROOT=/mnt/axyevsi AXY_REPOS=file:///run/initramfs/live/repo axy
  install ...` — офлайн-репозиторий (441 пакет) лежит прямо на ISO; если его нет
  — используется GitHub-релиз. Базовый набор: glibc, systemd, linux 7.3.11,
  axy, bash, coreutils, util-linux, kmod, filesystem, shadow, sudo, grub,
  efibootmgr, dosfstools, e2fsprogs, xfsprogs, btrfs-progs, dracut,
  systemd-sysvcompat, axyevsi-session + выбранное окружение (xyevi / Hyprland /
  Niri / XFCE) + доп. наборы.
- **Настройка в chroot** (bind `/dev`, `/proc`, `/sys`, `/run`, `/dev/pts`):
  `locale-gen`, `ldconfig`, `dracut --force --kver 7.3.11-axyevsi
  /boot/initramfs-7.3.11-axyevsi.img`, группы `users/wheel/video/audio/render/input`,
  `useradd` + `chpasswd`, `sudoers.d/10-wheel`, hostname/hosts/locale/vconsole/
  localtime, `/etc/axyevsi/session`, `default.target → graphical.target`,
  включение `axyevsi-session.service`, маскирование `getty@tty1`, `machine-id`.
- **Загрузчик**: `grub-install --target=i386-pc` (BIOS) или
  `--target=x86_64-efi --efi-directory=/boot/efi` (UEFI), `grub-mkconfig`.
- **Финал**: `genfstab -U → /etc/fstab`, `sync`, `umount -R /mnt/axyevsi`,
  `swapoff -a`.
- В GUI после 100% в реальном режиме кнопка **«Перезагрузить»**
  (`systemctl reboot`), в демо-режиме — «Готово».

### Сквозные проверки в QEMU

1. **CLI-установка** (тестовый ISO с `axy.autotest=1`):
   `axyevsi-installer install --real --disk /dev/vda --de xyevi --fs ext4
   --user user --password axyevsi --repo file:///run/initramfs/live/repo` →
   `Done. 175 package(s) installed.`, `dracut`, `grub-install` (i386-pc, GPT
   bios_grub), `grub-mkconfig` (нашёл `vmlinuz-7.3.11-axyevsi` и initramfs),
   `genfstab`, `== готово ==`, **`AUTOTEST_RC=0`**. Загрузка этого же диска
   (`-boot c`, virtio, BIOS) → systemd → `axyevsi-session` → рабочий стол
   **xyevi + xyevi-shell** (панель, док, обои).

   ![Установленная axyevsi загрузилась с диска (CLI-установка)](installed-desktop.png)

2. **Полная GUI-установка финального ISO** (QEMU 1280×800, virtio-диск 20 GiB,
   мышь USB-tablet через QMP): шаги 1–5, пароль, «Начать установку» →
   прогресс 70% / 84% → **100%** («Установка завершена») и кнопка
   **«Перезагрузить»** (`systemctl reboot`). Затем этот же диск запущен
   отдельно (`-boot c`) → загрузка с диска → рабочий стол axyevsi.

| Шаг 1: приветствие (реальный режим) | Шаг 2: диск /dev/vda, ext4 | Шаг 3: окружение |
|---|---|---|
| ![Шаг 1](installer-v020-step1.png) | ![Шаг 2](installer-v020-step2.png) | ![Шаг 3](installer-v020-step3.png) |

| Шаг 4: система и доп. компоненты | Шаг 5: к установке | Прогресс установки |
|---|---|---|
| ![Шаг 4](installer-v020-step4.png) | ![Шаг 5](installer-v020-step5.png) | ![Прогресс](installer-v020-progress.png) |

![Установка завершена — кнопка «Перезагрузить»](installer-v020-done.png)

![Рабочий стол axyevsi после перезагрузки в установленную систему](installed-desktop-reboot.png)

### Что отложено / ограничения

- **UEFI-загрузка** реализована (GPT ESP + `grub-install x86_64-efi`), но
  сквозной прогон выполнялся в QEMU с BIOS (SeaBIOS); UEFI/OVMF не проверялся.
- **Графические сессии Hyprland / Niri / XFCE** устанавливаются через `axy`
  (пакеты и зависимости проверены), но автозапуск на установленной системе
  сквозным прогоном проверен для **xyevi**; для Wayland-композиторов может
  потребоваться настройка окружения (dbus/seatd).
- Автозапуск сессии выполняется от root (как в live-ISO); пользователь из
  установщика создаётся с группами wheel/video/audio/render/input и sudo.
- **vxwm** в списке нет: пакета и исходников не существует; предлагаются
  xyevi, Hyprland, Niri, XFCE.

### Поддержка и сотрудничество

Проект открыт для помощи, идей и сотрудничества.

- Почта: ms.trodware@gmail.com
- Telegram: https://t.me/axyevsi

## 7. Вывод

axyevsi прошёл путь от набора пакетов до **устанавливаемого дистрибутива**:
live-ISO загружается в собственный графический установщик, установщик
размечает диск, ставит 175+ пакетов через собственный `axy`, генерирует
initramfs и GRUB, а после перезагрузки компьютер грузится с диска в
установленную **axyevsi** с рабочим столом **xyevi + xyevi-shell** на
собственном ядре `7.3.11-axyevsi`. В репозитории **441 пакет** (Hyprland,
Niri, XFCE, xyevi, Xorg, ядро, загрузчик, наборы приложений). Это подтверждает
уровень L3: свой пакетный менеджер, свой репозиторий, свои рецепты, свой
установщик, собственное ядро и своя графика.

## 8. v0.2.1: загрузчик, перезагрузка после установки, горячие клавиши и холст

**ISO:** `axyevsi-0.2.1-live.iso` (2 034 827 264 байт, SHA-256
`fdcbd6a201c3e713af2280ace48d76f7e32383a93607469f322fae662e33197c`).
**Релиз:** https://github.com/axyevsi/axyevsi/releases/tag/v0.2.1

### Причина возврата в загрузчик после перезагрузки

В VirtualBox у ВМ была очередь загрузки **DVD → диск**, а установочный ISO оставался в
приводе — после `systemctl reboot` прошивка снова загружала ISO и показывала меню
установщика (хотя система на диске была установлена корректно: при смене порядка на
**диск → DVD** та же ВМ загрузилась в рабочий стол xyevi + xyevi-shell).

Исправления:
- установщик перед перезагрузкой извлекает установочный носитель
  (`eject /dev/sr0…`), затем `systemctl reboot`;
- в новых ВМ (v0.2.0 после исправления, v0.2.1) порядок загрузки — **диск, затем DVD**
  (пустой диск пропускается, свежая ВМ грузится с ISO; после установки — с диска);
- в меню загрузчика добавлен пункт **Boot installed system from hard disk**
  (`LOCALBOOT 0x80`).

### Новое меню загрузчика

Фирменный фон в палитре wine (1024×768, логотип и подписи), выделение цвета `#A83D5A`,
автозапуск установщика через 8 секунд, пункты:

- `Install axyevsi 0.2.1` (по умолчанию) — графический установщик на весь экран;
- `Live desktop (try without installing)` — live-рабочий стол;
- `Boot installed system from hard disk` — загрузить установленную систему;
- `Safe mode (nomodeset)`.

![Меню загрузчика axyevsi 0.2.1](boot-menu-v021.png)

### Репозиторий по умолчанию в `axy`

`axy 0.2.1`: репозиторий по умолчанию —
`https://github.com/axyevsi/axyevsi-repo/releases/download/rolling` (раньше был
несуществующий `repo.axyevsi.org`, из-за чего требовалась переменная `AXY_REPOS`).
Проверено без переменных окружения: `axy sync` → `Synchronized repository index: 441
package(s) available.`, `axy install fastfetch` → `Done. 2 package(s) installed.`
(`fastfetch 2.73.1` + `yyjson`), бинарь `/usr/bin/fastfetch` на месте.

### Рабочий стол `xyevi` / `xyevi-shell` 0.2.1

- **Конфиг**: `xyevi` читает `~/.config/xyevi/config.kdl`, а если его нет —
  системный `/etc/xyevi/config.kdl` (пакет `xyevi` + `axyevsi-session`).
- **Бинды в духе Niri**: `Super+T` — терминал (`xfce4-terminal`, иначе `xterm` в wine-теме),
  `Super+D` — меню приложений (`xyevi-shell launcher`), `Super+Q` — закрыть окно,
  `Super+J/K` — окна, `Super+Shift+J/K` — переставить окно, `Super+1…9` /
  `Super+Shift+1…9` — рабочие столы, `Super+R/A/S` — тайлинг/холст/прокрутка,
  `Super+Shift+R` — перечитать конфиг, `Super+Shift+E` — выход.
- **Холст (canvas) — панорама мышью**: зажать ЛКМ на фоне (окно обоев сделано
  input-transparent через X Shape, клик проходит к корню), тянуть — камера следует за
  курсором с учётом зума; указатель захватывается (`grab_pointer`), поэтому движение
  доходит до WM даже над окнами клиентов. Проверено в Xvfb: окно настроек сдвинулось на
  −150 px / −50 px за один жест; `Super+A` включает холст.
- **Приветственная карточка «Горячие клавиши»** (`xyevi-shell hotkeys`, запускается
  сессией при входе в рабочий стол): по центру экрана, две колонки — основные бинды и
  холст, закрывается **любой клавишей или кликом мыши** (как в Niri).

![Карточка горячих клавиш при входе в рабочий стол](hotkeys-card.png)

![Панорама холста перетаскиванием мыши](canvas-drag.png)

Проверено в Xvfb (`:97`): карточка появилась и закрылась по клавише; `Super+D` открыл
лаунчер (`xyevi-launcher`); `Super+T` запустил терминал; `Super+A` переключил режим на
`canvas`; перетаскивание ЛКМ сдвинуло окно настроек.

Версии пакетов: `xyevi 0.2.1`, `xyevi-shell 0.2.1`, `axyevsi-session 0.2.1`,
`axy 0.2.1`, `axyevsi-installer 0.2.1`; `os-release` — `0.2.1 (wine)`.

## 9. v0.2.2: исправления установщика (перезагрузка и все выборы)

**ISO:** `axyevsi-0.2.2-live.iso` (2 034 827 264 байт, SHA-256
`7e00d94e9efe59f15156f44b034e5818a01d39d6bd43e21f0897eeeeecc87b11`).

### Кнопка «Перезагрузить»

Причина «мёртвой» кнопки: обработчик запускал синхронный `sh -c "eject …; systemctl
reboot"`; `eject` установочного ISO мог зависнуть на занятом приводе, поэтому до
`systemctl reboot` дело не доходило. Теперь:

- `eject /dev/sr0…` запускается **в фоне** с `timeout 2` и не блокирует перезагрузку;
- затем `systemctl reboot --no-block`;
- если systemd не перезагрузил — через 4 с принудительный `reboot -f` / sysrq;
- в карточке прогресса сразу отображается статус «Перезагрузка…».

Проверено в **VirtualBox (VM v0.2.2)**: после 100% нажата «Перезагрузить» → компьютер
загрузился с диска в установленную axyevsi (рабочий стол xyevi + xyevi-shell, терминалы):

![Установленная axyevsi 0.2.2 после кнопки «Перезагрузить» (VirtualBox)](installed-desktop-v022.png)

В QEMU установка также дошла до 100% (кнопка «Перезагрузить»):

![Установка v0.2.2 завершена — кнопка «Перезагрузить»](installer-v022-done.png)

### Клики по всем элементам установщика

В `installer.slint` обработчики диска, ФС, окружения, доп. наборов, переключателя
реального режима и переходов по шагам вызывали callback'и глобального `InstallerState`,
к которым Rust не был подключён (работали только `root.next-step/prev-step/start-install`,
поэтому дефолтные значения выглядели «рабочими», а изменить их было нельзя). Все вызовы
переведены на `root.*`, подключённые в `gui.rs`.

Проверено в Xvfb (финальный ISO):

- шаг 2: выбран **XFS** вместо ext4; шаг 5 показывает `/dev/sda · XFS`;
- шаг 3: поочерёдно выбраны Hyprland, Niri, **XFCE**; шаг 5 показывает «XFCE»;
- шаг 4: включён доп. набор «Для разработки» (счётчик пакетов меняется);
- переключатель «реальная установка» → «демо» и обратно;
- переход назад по шагам кликом в боковой панели;
- демо-установка до 100%, кнопка «Готово» закрывает установщик (0 окон).

### Меню загрузчика v0.2.2

![Меню загрузчика axyevsi 0.2.2](boot-menu-v022.png)

### Замечание про fastfetch

В установленную систему `fastfetch` не входит по умолчанию (есть в live-ISO). Установка:

```bash
sudo axy sync
sudo axy install fastfetch
```
