# Формат пакета и репозитория axy

## Пакет `.axy`

`.axy` — это `tar.zst` со следующей структурой:

```
manifest.json        # манифест пакета
payload/             # дерево файлов, которые ставятся в корень (/)
  usr/bin/foo
  usr/share/doc/foo/README
  ...
```

При установке содержимое `payload/` копируется поверх `$AXY_ROOT` (в реальной
системе — `/`). Симлинки и права сохраняются.

### manifest.json

```json
{
  "name": "hello",
  "version": "2.1.0",
  "release": 1,
  "description": "Привет из axyevsi",
  "arch": "x86_64",
  "license": "MIT",
  "url": "https://example.org/hello",
  "depends": ["libfoo>=1.0", "glibc>=2.38"],
  "provides": ["hello-impl=2.1"],
  "conflicts": ["hello-classic"],
  "files": ["/usr/bin/hello", "/usr/share/doc/hello/README"],
  "size": 12345,
  "sha256": "…"
}
```

Поля `size` и `sha256` заполняет `axy repo-add` при сборке.

## Репозиторий

Статический каталог (раздаётся по HTTPS или `file://`):

```
repo/
  index.json           # объединённый индекс всех пакетов
  index.json.minisig   # подпись индекса (minisign), опционально
  foo-1.2.3-1.axy
  bar-2.0.0-1.axy
  ...
```

`index.json`:

```json
{
  "format": 1,
  "name": "axyevsi-core",
  "packages": [ { манифест пакета }, ... ]
}
```

### Проверка целостности

- При `--pubkey` (env `AXY_PUBKEY` или конфиг) индекс проверяется подписью
  minisign (`index.json.minisig`).
- Каждый `.axy` проверяется по `sha256` из индекса перед распаковкой.

## Переменные окружения

| Переменная | Назначение | По умолчанию |
|---|---|---|
| `AXY_ROOT` | корень установки (chroot) | `/` |
| `AXY_REPOS` | список URL репозиториев через запятую | `https://repo.axyevsi.org/x86_64` |
| `AXY_PUBKEY` | base64 публичный ключ minisign | — |

## Состояние системы

- `$AXY_ROOT/var/lib/axy/db.json` — установленные пакеты (манифесты).
- `$AXY_ROOT/var/lib/axy/world` — явно установленные пакеты (не удаляются как сироты).
- `$AXY_ROOT/var/cache/axy/pkgs/` — кэш `.axy`.
- `$AXY_ROOT/var/cache/axy/index.json` — кэш индекса.
