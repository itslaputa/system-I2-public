# System-I2 1.7.2 · Публичная бета для Windows, macOS и Linux

Выберите **x64** для процессоров Intel или AMD и **arm64** для Apple Silicon или Snapdragon.

| Система | x64 | ARM64 |
| --- | --- | --- |
| Windows | [Установщик EXE](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-Windows-x64-setup.exe) | [Установщик EXE](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-Windows-arm64-setup.exe) |
| macOS | [ZIP для Intel](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-macOS-x64.zip) | [ZIP для Apple Silicon](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-macOS-arm64.zip) |
| Linux, Debian и Ubuntu | [DEB](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-Linux-x64.deb) | [DEB](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-Linux-arm64.deb) |
| Linux, Fedora | [RPM](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-Linux-x64.rpm) | [RPM](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/System-I2-1.7.2-Linux-arm64.rpm) |

[Установка через ИИ-агента](https://github.com/itslaputa/system-I2-public/blob/v1.7.2/docs/INSTALL_AGENT.md) · [Манифест для агентов](https://github.com/itslaputa/system-I2-public/releases/download/v1.7.2/agent-install.json)

## Первый запуск

Нажмите **Создать в папке приложения** для пустого журнала или выберите ZIP резервной копии. Для перехода на другой компьютер создайте архив в **Настройки → Копии**. После переноса обновите параметры MCP в клиенте. Путь к исполняемому файлу зависит от системы.

## Что входит

- Журнал, проекты, аналитика времени, цели, планы и версии отчётов.
- Разбивка встреч по составу участников без двойного подсчёта времени.
- Точный предпросмотр числового результата с учётом порядка событий, включая ввод задним числом.
- Автоматический проверяемый ZIP перед обновлением схемы и восстановление в отдельную папку.
- Встроенный локальный MCP. В настройках можно скопировать параметры подключения. По умолчанию доступно только чтение.

## Перед обновлением

Хранилище публичной версии отделено от прежних профилей. Для переноса используйте резервную копию. Если подключить прежнюю папку напрямую, её схема может обновиться. Архив содержит всю выбранную папку. Храните его отдельно от публичных файлов.

Выпуск без сертификатов издателя Windows и Apple и без нотариализации. При первом запуске возможны предупреждения или блокировка. В Linux требуется WebKitGTK 4.1. Контрольные суммы файлов приведены в `SHA256SUMS`.
