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
- [ ] **Фаза 3** — установщик (TUI/GUI, выбор DE).
- [ ] **Фаза 4** — `xyevi` WM (три режима) + `xyevi-shell`.
- [ ] **Фаза 5** — ISO.
