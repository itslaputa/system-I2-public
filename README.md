<p align="center">
  <img src="docs/assets/header.svg" width="100%" alt="System-I2 — локальный журнал времени">
</p>

<p align="center">
  <a href="https://github.com/itslaputa/system-I2-public/releases/latest"><img alt="Скачать 1.7.2" src="https://img.shields.io/badge/Скачать-v1.7.2-7863E8?style=for-the-badge"></a>
  <a href="docs/LOCAL_MCP_API.md"><img alt="Встроенный MCP" src="https://img.shields.io/badge/MCP-stdio-30B69C?style=for-the-badge"></a>
  <a href="LICENSE"><img alt="Лицензия MIT" src="https://img.shields.io/badge/Лицензия-MIT-5268C7?style=for-the-badge"></a>
</p>

**System-I2** показывает, куда уходит время. Записывайте занятия, связывайте их с проектами и целями, сравнивайте план с фактом. Журнал хранится на вашем компьютере. Регистрация и подключение ИИ не нужны.

## 🤖 Установка через ИИ-агента

Скопируйте сообщение в Codex, Claude Code или другой ИИ-клиент с доступом к компьютеру.

```text
Установи System-I2 Public с GitHub. Определи мою ОС и архитектуру,
скачай подходящий пакет, проверь SHA-256 и запусти приложение.
Сохрани существующие данные. Не читай журнал и не подключай MCP.
Следуй инструкции по установке
https://raw.githubusercontent.com/itslaputa/system-I2-public/main/docs/INSTALL_AGENT.md
```

[Инструкция для агента](docs/INSTALL_AGENT.md) · [Пакеты и контрольные суммы в JSON](https://github.com/itslaputa/system-I2-public/releases/latest/download/agent-install.json)

## 📥 Скачать вручную

Для Intel и AMD выберите **x64**. Для Apple Silicon и Snapdragon — **ARM64**.

| Система | x64 | ARM64 |
| --- | --- | --- |
| Windows | [Установщик EXE](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-Windows-x64-setup.exe) | [Установщик EXE](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-Windows-arm64-setup.exe) |
| macOS | [ZIP для Intel](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-macOS-x64.zip) | [ZIP для Apple Silicon](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-macOS-arm64.zip) |
| Linux, Debian и Ubuntu | [DEB](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-Linux-x64.deb) | [DEB](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-Linux-arm64.deb) |
| Linux, Fedora | [RPM](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-Linux-x64.rpm) | [RPM](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-Linux-arm64.rpm) |

- **Windows** — запустите установщик. Приложение использует WebView2. Установщик может запросить доступ в интернет.
- **macOS** — распакуйте ZIP и перенесите **System-I2 Public.app** в «Программы».
- **Linux** — откройте DEB или RPM в менеджере пакетов своего дистрибутива. Для работы нужен WebKitGTK 4.1.

Бета распространяется без сертификатов издателя Windows и Apple и без нотариализации. Система может предупредить о неизвестном издателе или заблокировать запуск. Для проверки загрузки опубликованы [контрольные суммы SHA-256](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/SHA256SUMS).

<details>
<summary><strong>Первый запуск и расположение журнала</strong></summary>

Нажмите **Создать в папке приложения**, чтобы начать с пустого журнала. Для переноса используйте ZIP своей резервной копии на экране первого запуска. При выборе существующей папки программа может обновить её базу на месте.

| Система | Папка профиля |
| --- | --- |
| Windows | `%APPDATA%\System-I2-Public` |
| macOS | `~/Library/Application Support/System-I2-Public/` |
| Linux | `$XDG_CONFIG_HOME/System-I2-Public/` или `~/.config/System-I2-Public/` |

Журнал по умолчанию находится в подпапке `Data`. Можно выбрать отдельную папку вручную. Не выбирайте домашнюю папку или общий каталог с личными документами.

</details>

## 🗓️ Один день в System-I2

<p align="center">
  <img src="docs/assets/journal.png" width="800" alt="Пример журнала с тремя записями за день общей длительностью 2 часа 45 минут">
</p>

На снимке показаны вымышленные записи. Попробуйте добавить первую запись и откройте аналитику за сегодня.

- **Журнал.** Выберите дату, категорию и длительность. Записи `90` и `1.30` означают полтора часа. Новые записи не могут в сумме превысить 24 часа за день.
- **Проекты.** Создайте проект и укажите категории, в которых он доступен. Затем выберите его в журнале.
- **Отношения.** Добавьте людей в настройках. Время общей встречи учитывается в категории один раз, а у каждого участника видно полное время. В аналитике раскройте **Доли категорий → Отношения → По участникам**.
- **Планирование.** Цель может измеряться временем, числом или шагами. Для числовой цели выберите точность. При вводе результата доступны точка и запятая. Поздний замер может перекрыть изменение задним числом. До сохранения форма показывает итог с учётом этого замера.
- **Аналитика.** В блоке **Разбивка времени** выберите фильтры и раскройте **Записи выборки**, чтобы увидеть и записи без комментариев.

## 🧩 Подключить ИИ через MCP

Сервер встроен в приложение. ИИ-клиент сам запускает его через stdio, даже когда окно журнала закрыто.

1. В **Настройки → MCP** выберите **Только чтение** и нажмите **Скопировать JSON**.
2. Добавьте сервер в настройки клиента. Если раздел `mcpServers` уже есть, добавьте только запись `system-i2`. Перезапустите подключение.
3. Попросите агента вызвать `i2_get_status`. Сверьте `runtimeId` с ID в приложении и убедитесь, что `readOnly` равен `true`.

> **Пример запроса**
>
> «На какие три проекта ушло больше всего времени за неделю? Покажи часы и долю каждого проекта».

> [!IMPORTANT]
> Даже в режиме чтения клиент может передавать записи своему провайдеру. Режим **Чтение и запись** дополнительно позволяет изменять и удалять данные, создавать копии и экспортировать файлы.

[Все команды MCP и примеры запросов →](docs/LOCAL_MCP_API.md)

## 💾 Резервные копии

Перед переходом на новую версию схемы существующей базы приложение создаёт ZIP всей папки данных, проверяет распаковку, справочники, целостность SQLite и внешние ключи. Ошибка останавливает миграцию. При открытии актуальной схемы такой архив не создаётся.

**Настройки → Копии** позволяет создать проверенный архив, выбрать сохранённый или открыть ZIP из другой папки. При восстановлении приложение распаковывает копию в новую подпапку `Recovered`, проверяет её и переключает профиль. Старая папка остаётся на диске. Перед подтверждением сохраните черновики и закройте другие окна приложения. После восстановления перезапустите подключённые клиенты MCP.

Архивы в `Backups` не удаляются автоматически. Для защиты от потери диска храните ещё одну копию на отдельном носителе. ZIP не зашифрован и включает дополнительные файлы из выбранной папки. Не публикуйте его вместе с исходниками. Для восстановления подходят архивы, созданные самим System-I2. Excel предназначен для просмотра данных.

## 🛠️ Для разработчиков

<details>
<summary><strong>Как собрать проект и запустить тесты</strong></summary>

Установите [системные зависимости Tauri](https://v2.tauri.app/start/prerequisites/) для своей ОС, Node.js с npm, стабильный Rust с Cargo и Python 3 для проверок. Используются Tauri 2, SolidJS, TypeScript, SQLite и Chart.js.

```bash
npm ci
npm run tauri dev -- --config src-tauri/tauri.dev.conf.json
```

Debug-профиль использует отдельный каталог `System-I2-Public-Dev`. Для сборки выполните `npm run tauri build -- --bundles app` на macOS. Для Windows укажите `--bundles nsis`, для Linux — `--bundles deb,rpm`. Результаты появятся в `src-tauri/target/release/bundle/`. [Сценарий выпуска](.github/workflows/desktop.yml) собирает пакеты на каждой ОС и запускает проверку встроенного MCP.

### Проверки

```bash
npm run test:frontend
npx tsc --noEmit --pretty false
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo check --locked --manifest-path src-tauri/Cargo.toml
cargo build --locked --manifest-path src-tauri/Cargo.toml --bins
python3 scripts/check_mcp.py
python3 scripts/check_planning_schema.py
```

Сценарий `check_mcp.py` рассчитан на macOS и Linux и запускает debug-сборку с временными данными. Для всех шести сборок GitHub Actions отдельно проверяет запуск MCP с пустой базой. Для проверки восстановления используйте `cargo test --manifest-path src-tauri/Cargo.toml --lib runtime::recovery`.

Когда все восемь пакетов и ZIP исходников собраны в одном каталоге, выполните `python3 scripts/release_manifest.py КАТАЛОГ`. Скрипт создаёт `agent-install.json` и `SHA256SUMS`.

</details>

[Сообщить об ошибке](https://github.com/itslaputa/system-I2-public/issues/new) · [Все выпуски](https://github.com/itslaputa/system-I2-public/releases) · [Лицензия MIT](LICENSE)
