# Forge

Интерфейс, редактор и часть возможностей основаны на
[dp-krestov/intelij-idea-rust](https://github.com/dp-krestov/intelij-idea-rust)
(Ferrite IDE, MIT). В Forge они адаптированы и дополнены локальной историей
файлов, изменениями уведомлений, прокрутки и интеграцией с Linux.
Основное описание и снимки текущего интерфейса: [README.md](README.md).

Из Forge подключены Gradle Wrapper, обработка аргументов с кавычками,
конфигурации запуска, выбор JAVA_HOME, Stop для дерева процессов и диагностика
компилятора. Мост находится в ferrite-core/src/launcher.rs и runner.rs;
сам движок — forge_gradle.rs и forge_diagnostics.rs.

## Запуск

Linux: `cargo build --release --locked -p ferrite-app`, затем `./target/release/forge`.
Готовая Linux-сборка: `releases/Forge`.

Иконка в меню приложений и панели задач KDE/GNOME: `./scripts/install-linux-desktop.sh`.
Для другого расположения сборки передайте путь первым аргументом.
После установки перезапустите Forge; приложение можно закрепить на панели задач.

Готовый файл рядом с исходниками: forge.exe.
Open-furry-Full.lnk открывает furry и получает список задач Gradle.

```powershell
cargo build --release --locked -p ferrite-app
cargo run --release -p ferrite-app -- "C:\Users\mai\Desktop\furry" --sync
```

Собранная программа: target/release/forge.exe.
Для Windows нужны Rust и Visual Studio C++ Build Tools.

## Gradle и запуск

- В панели Gradle нажмите обновление для получения настоящего списка задач.
- Выберите конфигурацию сверху, затем Run / Shift+F10.
- Edit Configurations позволяет менять имя, задачи, аргументы и Gradle JVM.
- Для furry используйте runClient или runServer.
- Build: Ctrl+F9; Rebuild: Ctrl+Shift+F9 / меню Сборка → Пересобрать проект.
- Stop: Ctrl+F2, останавливает приватный процесс Gradle с дочерними процессами.
- Поддерживаются `clean build`, `run --args="hello world"`, префикс gradlew.bat.
- Перед сборкой открытые изменённые файлы сохраняются.
- Ошибки сборки передаются в исходный редактор и кликабельную консоль.

Все Gradle-команды исполняются с --console=plain --no-daemon.
Редактор, горячие клавиши, мультикурсоры, undo/redo, поиск/замена,
автодополнение, миникарта, подсветка и навигация — исходные Ferrite.
Это не IntelliJ Platform и не реализация её плагинов.

Настройки интерфейса: %APPDATA%/forge-ide-full/config.txt.
Конфигурации Gradle совместимы с предыдущей Forge:
%LOCALAPPDATA%/ForgeIDE/projects/. Настройки проекта используют исходный
формат Ferrite (.ferrite) и импорт из .idea.

## Проверки

```powershell
cargo test --release --locked --workspace
```

Интеграционные проверки в crates/ferrite-core/tests/forge_gradle.rs помечены
ignored и запускаются явно. FORGE_TEST_EXISTING_PROJECT задаёт furry:
проверяются список задач, clean build, настоящий запуск клиента и Stop.
FORGE_TEST_PROJECT задаёт специально подготовленный временный проект:
в нём тест меняет Main.java и проверяет ошибки, исправление и аргументы с пробелами.
Эти тесты запускать с --test-threads=1: runner options общие внутри процесса.

Предпросмотр: app::preview::full_editor_preview, переменные
FORGE_TEST_EXISTING_PROJECT и FORGE_PREVIEW_PATH. Он рендерит полный исходный
UI и редактор без окна ОС. Снимок не подменяет реальный интерфейс приложения.

## Лицензии

Исходный Ferrite: MIT (LICENSE, NOTICE). Темы и иконки IntelliJ Community:
Apache 2.0. Inter и JetBrains Mono: SIL OFL.
Тексты лицензий сохранены в crates/ferrite-app/assets/licenses/.
Исходная документация: README.md и README.ru.md.

## Локальная история файлов

Forge записывает исходный вариант при открытии файла и версии при сохранении.
История доступна через «История файла…» в меню приложения, шестерёнке,
меню вкладок ⋮ или по правому клику на вкладке. Выберите версию, просмотрите
код и нажмите «Восстановить выбранную…». Перед восстановлением сохраняются
текущее содержимое на диске и несохранённые правки редактора.

Снимки переживают перезапуск IDE и хранятся отдельно от проекта:
Linux — `${XDG_DATA_HOME:-~/.local/share}/forge-ide-full/history`,
Windows — `%LOCALAPPDATA%/forge-ide-full/history`.
История начинается с первого открытия файла в этой версии Forge;
более ранние варианты восстановить из неё нельзя. Снимки не удаляются автоматически.
