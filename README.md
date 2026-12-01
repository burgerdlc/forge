# Forge

Java IDE на Rust: редактор кода, сборка и запуск проектов, диагностика ошибок и локальная история файлов.

> **Откуда взят интерфейс**
>
> Интерфейс, редактор и часть возможностей Forge основаны на **[Ferrite IDE / intelij-idea-rust](https://github.com/dp-krestov/intelij-idea-rust)** автора **[dp-krestov](https://github.com/dp-krestov)**. Спасибо автору за открытый исходный код. Его лицензия и уведомления об авторских правах сохранены.
>
> В этой версии Forge доработаны запуск и обработка Gradle, диагностика, локальная история файлов, уведомления, прокрутка и интеграция с рабочим столом Linux.

**[Скачать Forge 1.0.0](https://github.com/burgerdlc/forge/releases/tag/v1.0.0)**

## Что есть

- Редактор Java с подсветкой, автодополнением, поиском и заменой, мультикурсорами и undo/redo.
- Дерево проекта, создание файлов и классов, настройка JDK и библиотек.
- Сборка и запуск Java/Gradle, консоль, остановка процессов и переход к ошибкам.
- Локальная история: исходный вариант и версии при сохранении остаются между запусками IDE. Правый клик по вкладке → **История файла…** → просмотр и восстановление. Перед откатом сохраняются и несохранённые правки.
- Темы и настройки шрифта, компактные уведомления, ускоренная прокрутка.

Проект ещё развивается; часть возможностей унаследована от исходной IDE. Это самостоятельное приложение на egui/OpenGL, без платформы и плагинов IntelliJ.

## Снимки текущего интерфейса

Редактор Java:

![Редактор Forge с демонстрационным Java-проектом](docs/screenshots/forge-editor.png)

История файла с просмотром версии:

![История файла в Forge](docs/screenshots/forge-history.png)

Снимки получены из текущего кода Forge встроенным headless-рендерером egui на отдельном демонстрационном проекте. Повторить: `./scripts/capture-readme.sh`.

## Скачать

**[Готовые сборки в Releases](https://github.com/burgerdlc/forge/releases/latest)**.

Linux x86_64: распакуйте архив, откройте его папку и запустите `./Forge`. Для иконки и ярлыка выполните `./scripts/install-linux-desktop.sh`.

Готовый Linux-файл требует **glibc 2.43+**, OpenGL и X11/Wayland. На более старом дистрибутиве собирайте из исходников. Для разработки Java установите JDK нужной вашему проекту версии.

## Собрать самостоятельно

Нужны Rust stable и системный C/C++-линкер. Для Java-проектов — JDK, для сети и загрузки шаблонов — `curl`.

```bash
git clone https://github.com/burgerdlc/forge.git
cd forge
cargo build --release --locked -p ferrite-app
./target/release/forge
```

Windows: Visual Studio C++ Build Tools и Windows SDK **10.0.26100.0** (этот путь к `rc.exe` сейчас задан в `crates/ferrite-app/build.rs`). Команда сборки та же, результат — `target\release\forge.exe`.

Проверки: `cargo test --locked --workspace`. Тесты, которым нужны отдельный Minecraft/Gradle-проект или рендер снимков, запускаются отдельно.

## Contributors

- **[Claude](https://github.com/claude)** — AI-ассистент Anthropic; профиль GitHub: **[@claude](https://github.com/claude)**.

## Лицензии и авторство

Код — [MIT](LICENSE). Исходная IDE — **[dp-krestov/intelij-idea-rust](https://github.com/dp-krestov/intelij-idea-rust)**. Иконки и темы IntelliJ Community — Apache 2.0; шрифты JetBrains Mono и Inter — OFL. Полный список и тексты лицензий: [NOTICE](NOTICE) и [assets/licenses](crates/ferrite-app/assets/licenses).

Forge не связан с JetBrains и не является официальным продуктом IntelliJ IDEA.
