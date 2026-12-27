# Собственное ядро axyevsi — доказательство

Дистрибутив **axyevsi** грузится на **своём ядре**, собранном из upstream-исходников
kernel.org (не пакет чужого дистрибутива).

## Что сделано

- Исходники: `linux-7.3.11.tar.xz` с `cdn.kernel.org` (прямая загрузка, не Arch-пакет).
- Конфиг: наш `recipes/config-axyevsi` (на базе рабочего конфига) +
  `CONFIG_LOCALVERSION="-axyevsi"` → версия ядра `7.3.11-axyevsi`.
- Сборка: `make -j4 bzImage modules`; модули установлены в корень ФС;
  `System.map` и `config-7.3.11-axyevsi` сохранены в `/boot`.
- initramfs: сгенерирован нашим `dracut` (`--add dmsquash-live`) под `7.3.11-axyevsi`.
- squashfs корня + ISO — нашим пайплайном (`mksquashfs` + `xorriso` BIOS El Torito,
  isohybrid, `-boot-info-table`).
- Ядро оформлено как пакет `recipes/linux.axyscript` для пакетного менеджера **axy**
  (ставится нашим пакетным менеджером, а не pacman).

## Проверка на живой загрузке (VirtualBox, BIOS, CD)

```
axyevsi login: root
[root@axyevsi ~]# uname -r
7.3.11-axyevsi
[root@axyevsi ~]# uname -a
Linux axyevsi 7.3.11-axyevsi #1 SMP PREEMPT_DYNAMIC Sun Dec 27 09:09:08 UTC 2026 x86_64 GNU/Linux
[root@axyevsi ~]# cat /etc/os-release
NAME="axyevsi"
PRETTY_NAME="axyevsi Linux 0.1 (wine)"
ID=axyevsi
ID_LIKE=arch
VERSION="0.1"
HOME_URL="https://axyevsi.org"
[root@axyevsi ~]# axy --version
axy 0.1.0
[root@axyevsi ~]# ls /usr/lib/modules
7.3.11-axyevsi
```

## Скриншоты

- `docs/proof/own-kernel-uname.png` — `uname -r` = `7.3.11-axyevsi`
- `docs/proof/own-kernel-identity.png` — `uname -a`, `/etc/os-release`, `axy --version`, модули
- `docs/proof/own-kernel-login.png` — вход root/axyevsi
- `docs/proof/boot-logo.png` — ASCII-логотип и приглашение входа

## Вывод

`uname -r` = **`7.3.11-axyevsi`** доказывает: система загружена на **нашем** ядре,
собранном из исходников нами, с нашим именем/конфигом. В связке со своим пакетным
менеджером `axy` (вшит в образ), своим brand-ом и своим ISO-пайплайном это —
независимый дистрибутив уровня L3 с собственным ядром.

## Оптимизация образа и логотип (обновление)

- **Логотип в консоли** заменён на настоящий ASCII-арт из `branding/axyevsi-ascii.txt`
  (ровный ребристый «A/X», тот же, что на PNG/превью), без кривого figlet-текста и кириллицы.
- **Размер ISO уменьшен с 3.3 ГБ до 996 МБ**: причина раздувания — `CONFIG_DEBUG_INFO=y`
  (DWARF5) в модулях ядра; выполнен `strip --strip-debug` всех 6575 `.ko.zst`
  → модули 2.3 ГБ → 121 МБ.
- Повторная загрузка в VirtualBox подтвердила: логотип на экране входа корректный,
  `uname -r` = `7.3.11-axyevsi`, `/proc/modules` = 58 загруженных модулей (сжатые грузятся),
  `axy --version` = `axy 0.1.0`.

### Новые скриншоты
- `docs/proof/login-logo-ascii.png` — правильный ASCII-логотип на экране входа
- `docs/proof/verify-modules-axy.png` — uname/модули/axy после загрузки
