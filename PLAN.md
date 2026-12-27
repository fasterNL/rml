# Серверы с модами и плагинами

Пункт отмечается только после проверки.

## Этап А. Ядра (ветка `feat/server-cores`)
- [x] rmlib: Fabric, Quilt, NeoForge, Paper, Purpur, Folia — установка, запуск, смена ядра и версии
- [x] rmlib: бэкапы с Нижним миром и Краем в отдельных папках
- [x] rmlib: ревью и исправления (Log4Shell в Paper 1.7.10, бэкап во время другого сохранения)
- [x] rmlib: живой запуск каждого ядра на Linux
- [x] rmlib: документация, все тесты, CI
- [x] rml: `--core`, `--core-version`, `--update-core`
- [x] rml: ядро в формах TUI и на вкладке настроек сервера
- [x] rml: документация
- [x] rml: ревью, живой запуск Fabric, Quilt и NeoForge через команды
- [x] rml: `make check`
- [x] PR rmlib вмёржен в `dev` ([#33](https://github.com/musdev13/rmlib/pull/33))
- [x] PR rml вмёржен в `dev`, ветки удалены

## Этап Б. Моды и плагины (ветка `feat/server-content`)
- [x] rmlib: `resman-plugins` — список, сведения, включение, выключение, удаление
- [x] rmlib: установка с Modrinth под версию и ядро сервера, с зависимостями; клиентские моды отклоняются
- [x] rmlib: обновление модов и плагинов сервера с откатом при сбое
- [x] rmlib: сервер из `.mrpack`
- [x] rml: `--server` в `modrinth install`, `resman mods`, `resman plugins`; `server install`
- [x] TUI: вкладка «Mods» или «Plugins» у сервера
- [x] TUI: сервер как цель на экране Modrinth
- [x] Живая проверка: один сервер с модом и один с плагином
- [x] Документация, ревью, `make check`
- [x] PR rmlib и rml вмёржены в `dev`, ветки удалены

## Этап В. Своё ядро и старые версии (ветка `feat/custom-core`)
- [x] rmlib: ядро `custom`, поиск и подключение готовых папок, угадывание версии
- [x] rmlib: бэкап работающего сервера старше 1.7.2 ждёт, пока мир допишется
- [x] rml: `server create --jar`, `server adopt`, `server edit --jar`, папки в `server list`
- [x] TUI: папки, которые ещё не настроены
- [x] GUI: своё ядро и настройка папок
- [x] Переводы
- [ ] Живой запуск настоящего b1.7.3
- [x] `make check`
- [x] PR в `dev`: [rmlib](https://github.com/musdev13/rmlib/pull/45), [rml](https://github.com/musdev13/rml/pull/45)
- [x] Моды и плагины для своего jar: определение по jar и папкам, `--loads`, TUI и GUI

## Известные ограничения
- Бэкап работающей Folia невозможен: у неё нет `save-all`.
- Миры, созданные плагинами, в бэкап не входят; при смене версии rml о них предупреждает.
- Запуск ядер под Windows и вход настоящего игрока не проверены.
