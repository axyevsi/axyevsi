# Bootstrap базовой системы axyevsi

Сборка минимальной рабочей системы axyevsi из исходников в chroot-каталог,
с установкой всего через собственный пакетный менеджер `axy`.

## Требования

- Linux-хост (или VM) с правами **root**.
- Тулчейн: `gcc`, `make`, `tar`, `xz`, `bzip2`, `meson`, `ninja`, `patch`, `perl`.
- Собранные `axy` и `axybuild`:

```sh
cargo build --release -p axy -p axybuild
```

## Сборка

```sh
sudo ./bootstrap/build-base.sh /mnt/axyevsi
```

Порядок сборки базового набора (зависимости — раньше зависимых):

1. `linux-libc-headers` — заголовки ядра
2. `glibc` — C-библиотека
3. `zlib` — сжатие
4. `ncurses` — терминальные библиотеки
5. `bash` — оболочка
6. `coreutils` — базовые утилиты

Скрипт собирает каждый пакет `axybuild`, кладёт `.axy` в `./repo`, затем
выполняет `axy install` в `$ROOT` с `AXY_ROOT=$ROOT`.

## Вход в систему

```sh
sudo ./bootstrap/chroot-enter.sh /mnt/axyevsi
```

## Дальнейшее (Фаза 3+)

- `systemd`, `util-linux`, `kmod` — для загрузки и сервисов.
- Ядро `linux` + initramfs.
- `xyevi` + `xyevi-shell` + Xorg — рабочий стол.
- Загрузчик (GRUB/systemd-boot) — в установщике.

## Принципы (L3)

Переиспользуем glibc/ядро/GCC как основу, но пакетирование, рецепты,
сборка, установка и вся «дистрибутивная» логика — наши, на Rust.
