<p align="center">
  <img src="assets/branding/velor-icon.png" alt="Velor" width="112" height="112" />
</p>

<h1 align="center">Velor</h1>

<p align="center">
  <strong>Нативный GPU-док, Dynamic Island и Liquid Glass оболочка для Windows 10/11</strong><br />
  <sub>Native Direct3D 11 Liquid Glass Dock, Dynamic Island &amp; Desktop Shell for Windows 10/11</sub>
</p>

<p align="center">
  <a href="https://github.com/nimalekyt-bit/velor/releases/latest">
    <img src="https://img.shields.io/badge/Release-v0.12.8-38BDF8?style=flat-square&logo=github" alt="Release v0.12.8" />
  </a>
  <a href="https://velor.woodslab.top">
    <img src="https://img.shields.io/badge/Website-velor.woodslab.top-0EA5E9?style=flat-square" alt="Website velor.woodslab.top" />
  </a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?style=flat-square&logo=windows" alt="Windows 10/11 x64" />
  <img src="https://img.shields.io/badge/Render-Direct3D%2011%20%2B%20HLSL-6366F1?style=flat-square" alt="Direct3D 11 + HLSL" />
  <img src="https://img.shields.io/badge/Built%20with-Rust-DEA584?style=flat-square&logo=rust&logoColor=white" alt="Built with Rust" />
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-22C55E?style=flat-square" alt="MIT License" />
  </a>
  <img src="https://img.shields.io/badge/Language-RU%20%7C%20EN-8B5CF6?style=flat-square" alt="RU | EN" />
</p>

<p align="center">
  <a href="https://velor.woodslab.top"><strong>Официальный сайт</strong></a> ·
  <a href="https://github.com/nimalekyt-bit/velor/releases/latest"><strong>Скачать v0.12.8</strong></a> ·
  <a href="https://velor.woodslab.top/checksums"><strong>SHA-256</strong></a> ·
  <a href="https://velor.woodslab.top/about"><strong>О проекте</strong></a> ·
  <a href="https://t.me/woodskilla"><strong>Telegram</strong></a> ·
  <a href="https://woodslab.top/"><strong>Woodslab</strong></a> ·
  <a href="https://me.woodslab.top/"><strong>Портфолио</strong></a>
</p>

<p align="center">
  <a href="https://velor.woodslab.top">
    <img src="assets/readme/og-preview.jpg" alt="Velor — Liquid Glass shell for Windows" width="100%" />
  </a>
  <br />
  <sub>Интерактивное превью, сравнение тёмного и светлого стекла, 12 стилей и живые GPU-обои — на <a href="https://velor.woodslab.top">velor.woodslab.top</a></sub>
</p>

---

<details open>
<summary><strong>🇷🇺 Русский — Полное описание, скриншоты и установка</strong></summary>

<br />

**Velor** заменяет стандартную панель задач Windows плавной, быстрой и глубоко настраиваемой оболочкой с аппаратным рендерингом **Direct3D 11 + DirectComposition + HLSL**. Event-driven цикл удерживает нагрузку в покое около **`~0.0065% CPU`**, а за безопасный возврат родной панели задач следит независимый процесс **`velor-watchdog`**.

### Интерфейс вживую

<table>
  <tr>
    <td width="50%" align="center">
      <img src="assets/readme/v3-cc-dark.webp" alt="Пункт управления — Liquid Glass Dark" width="100%" /><br />
      <sub><strong>Пункт управления · Dark</strong> — аудиомикшер, Wi-Fi/Ethernet, яркость DDC/CI и плеер</sub>
    </td>
    <td width="50%" align="center">
      <img src="assets/readme/v3-cc-light.webp" alt="Пункт управления — Liquid Glass Light" width="100%" /><br />
      <sub><strong>Пункт управления · Light</strong> — адаптивный контраст светлого стекла</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="assets/readme/v3-settings.webp" alt="Настройки Velor и 12 встроенных тем" width="100%" /><br />
      <sub><strong>Настройки и 12 стилей</strong> — темы, живые обои, звуковые сцены и `.velortheme`</sub>
    </td>
    <td width="50%" align="center">
      <img src="assets/readme/v3-quicklook.webp" alt="Quick Look предпросмотр файлов" width="100%" /><br />
      <sub><strong>Quick Look (`Space`)</strong> — мгновенный предпросмотр файлов без запуска программ</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="assets/readme/live_sakura.webp" alt="Живые GPU-обои Сакура" width="100%" /><br />
      <sub><strong>Живые обои · Сакура</strong> — лепестки 4×4, отражения на воде и корона луны</sub>
    </td>
    <td width="50%" align="center">
      <img src="assets/readme/live_aurora.webp" alt="Живые GPU-обои Аврора" width="100%" /><br />
      <sub><strong>Живые обои · Аврора</strong> — фьорд и интерактивные суббури по клику</sub>
    </td>
  </tr>
</table>

<table>
  <tr>
    <td width="25%" align="center">
      <img src="assets/readme/v3-card-media.webp" alt="Dynamic Island — Медиа" width="100%" /><br />
      <sub><strong>Dynamic Island</strong> · Медиа</sub>
    </td>
    <td width="25%" align="center">
      <img src="assets/readme/v3-card-timer.webp" alt="Dynamic Island — Таймер-спутник" width="100%" /><br />
      <sub><strong>Капля-спутник</strong> · Таймер</sub>
    </td>
    <td width="25%" align="center">
      <img src="assets/readme/v4-mixer-card.webp" alt="Микшер громкости по приложениям" width="100%" /><br />
      <sub><strong>Микшер</strong> · По приложениям</sub>
    </td>
    <td width="25%" align="center">
      <img src="assets/readme/v3-stack-fan.webp" alt="Умные стеки — Веер" width="100%" /><br />
      <sub><strong>Умный стек</strong> · Веер</sub>
    </td>
  </tr>
</table>

### Быстрая установка (v0.12.8)

| Сборка | Размер | Назначение |
| :--- | :---: | :--- |
| [**`velor-setup-v0.12.8-x64.exe`**](https://github.com/nimalekyt-bit/velor/releases/download/v0.12.8/velor-setup-v0.12.8-x64.exe) | 17.7 МБ | Установщик (права администратора не требуются) |
| [**`velor-v0.12.8-windows-x64.zip`**](https://github.com/nimalekyt-bit/velor/releases/download/v0.12.8/velor-v0.12.8-windows-x64.zip) | 30.7 МБ | Портативная версия без установки |
| [**`velor-v0.12.8-sha256.txt`**](https://github.com/nimalekyt-bit/velor/releases/download/v0.12.8/velor-v0.12.8-sha256.txt) | 269 Б | Контрольные суммы · [проверить на сайте →](https://velor.woodslab.top/checksums) |

1. Скачайте **`velor-setup-v0.12.8-x64.exe`** или портативный архив из [**Releases**](https://github.com/nimalekyt-bit/velor/releases/latest).
2. При первом запуске откроется мастер настройки: выберите язык (`RU / EN`), стиль стекла и режим панели задач.
3. Обновление с предыдущих версий сохраняет `config.toml`, закреплённые приложения, темы и звуковые сцены.

**Системные требования:** Windows 10 (21H2+) или Windows 11 (x64), видеокарта с поддержкой Direct3D 11 (встроенная или дискретная).

<details>
<summary><strong>SHA-256 контрольные суммы v0.12.8</strong></summary>

```text
6fc9209ee1044de20fd4affdba78708dcdeba28e76efa0178695fb9746717147  velor-setup-v0.12.8-x64.exe
6107af3928294a1ae714779968cb77ecefb5edc777fab1ccca8d241eb1722b2d  velor-v0.12.8-windows-x64.zip
```

Интерактивная проверка хэшей и команды PowerShell доступны на странице [velor.woodslab.top/checksums](https://velor.woodslab.top/checksums).

</details>

### Ключевые возможности

| Модуль | Что внутри |
| :--- | :--- |
| **Dynamic Island / Live Pill** | Стеклянная линза в покое, реальные точки приватности камеры (зелёная) и микрофона (оранжевая), живые уведомления зарядки, отдельное кольцо таймера в капле-спутнике (`smin`), **свайп / клик колёсиком / ПКМ для обмена мест** (Музыка ↔ Таймер с переносом обложки), настраиваемый таймер (`−5/−1/+1/+5 мин`, `HH:MM:SS`), автовозврат в покой и пружины `ProMotion`. |
| **Пункт управления** | Выбор аудиоустройств, микшер по приложениям, автоопределение Ethernet / Wi-Fi, заряд Bluetooth, переключатель прокси, переход к VPN, управление яркостью (DDC/CI) и плеер «Сейчас играет». |
| **Spotlight, `Win+V` и Quick Look** | Мгновенный поиск приложений, окон и команд, калькулятор, конвертер величин, история буфера обмена **`Win+V`** только в оперативной памяти (ОЗУ) и предпросмотр файлов по **`Space`**. |
| **Умные стеки файлов** | Несколько папок (Загрузки, Скриншоты, Рабочий стол и свои пути), виды **«Веер»** и **«Сетка»**, нативное **OLE drag-out** перетаскивание и превью окон при наведении с файлом. |
| **Рабочие столы, Snap и фокус** | Событийная пилюля виртуальных рабочих столов, стеклянное превью зон Snap, адаптивная панель уведомлений Windows / Focus / DND и индикаторы доступа к камере и микрофону — всё независимо отключается. |
| **12 стилей и звук Resonance** | *Liquid Glass Dark/Light*, *Frosted Glass*, *Windows Mica Clean*, *Hypr Minimal*, *OLED Stealth*, *Aura Glow*, *Sunset Amber*, *Emerald Aurora*, *Tahoe Sapphire*, *Cyber Neon*, *Rose Quartz*, 7 звуковых сцен Resonance и импорт / экспорт `.velortheme`. |
| **6 живых GPU-обоев** | **Волны**, **Аврора** (фьорд и суббури по клику), **Дождь**, **Космос** (снимки JWST и линза Эйнштейна), **Сакура** (атлас 4×4 настоящих лепестков) и **Зима** (`3×3` снегопад и протираемый иней). Режим на нескольких мониторах: раздельно или панорамой. |
| **Game Guard и запись экрана** | Фильтрация временных оверлеев (Telegram, утилиты), пауза по мониторам и автобезопасный режим для Ножниц, ShareX и OBS (снятие `WDA_EXCLUDEFROMCAPTURE` и переключение преломления на обои). |
| **Тихое самообновление** | Раздел «Система» проверяет стабильный выпуск GitHub, сверяет SHA-256, скачивает ZIP с прогрессом `0–100%` и обновляется через `velor-updater ApplyDir` с откатом через `.prev`. |
| **Декларативный `plugins-api` v1** | Безопасный контракт без `unsafe`, команд и таймеров + опциональный встроенный мини-виджет «Заметка» в верхней панели. |

### Горячие клавиши

| Сочетание | Действие |
| :--- | :--- |
| `Alt + Space` | Открыть / закрыть Spotlight *(в настройках можно сменить на `Ctrl + Alt + Space` или отключить)* |
| `Win + V` | История буфера обмена в Spotlight *(если включена в настройках)* |
| `Space` | Quick Look предпросмотр выбранного файла |
| `Win + 1..9` | Переключиться на приложение в доке или запустить его *(в режиме замены панели)* |
| `Ctrl + Alt + Shift + Backspace` | Аварийно восстановить панель Windows через `velor-watchdog` |
| `Ctrl + Shift + F12` | Показать / скрыть показатели производительности |
| `Ctrl + Shift + F11` | Показать / скрыть сетку отладки интерфейса |
| `Page Up` / `Page Down` | Переход по страницам результатов Spotlight |
| `Esc` | Закрыть всплывающее окно |

### Безопасность, Watchdog и приватность

- **Независимый `velor-watchdog`:** при выходе, сбое, перезагрузке, удалении или нажатии **`Ctrl + Alt + Shift + Backspace`** родная панель задач Windows и рабочая область экрана автоматически возвращаются.
- **Приватность без телеметрии:** история буфера обмена **`Win+V`** живёт исключительно в оперативной памяти и очищается при выходе или блокировке.
- **Удаление:** через **Параметры → Приложения** или стандартный деинсталлятор в меню «Пуск».

> **Примечание по истории уведомлений Windows:** в портативной / неподписанной сборке Windows ограничивает доступ к `UserNotificationListener` без MSIX package identity — панель уведомлений честно показывает этот статус вместо пустой или фиктивной истории.

<details>
<summary><strong>Сборка из исходников (для разработчиков)</strong></summary>

Требования: Rust (`stable`, MSVC toolchain), Windows SDK и (для `.exe`-установщика) Inno Setup 6.

```powershell
# Проверка форматирования, локализаций, clippy, тестов и лимитов кода
powershell -ExecutionPolicy Bypass -File tools\dev-check.ps1

# Запуск без установки
cargo run --release -p velor-core

# Сборка релизного архива, manifest.json и установщика в dist\
powershell -ExecutionPolicy Bypass -File tools\release-build.ps1
```

</details>

</details>

<details>
<summary><strong>🇬🇧 English — Overview, Installation &amp; Features</strong></summary>

<br />

**Velor** is a native GPU-accelerated Windows 10/11 desktop shell and macOS-inspired dock built in Rust on **Direct3D 11 + DirectComposition + HLSL**. Its event-driven loop keeps idle usage around **`~0.0065% CPU`**, while an independent **`velor-watchdog`** process guarantees instant recovery of the native Windows taskbar.

- **Official website & interactive preview:** [velor.woodslab.top](https://velor.woodslab.top)
- **Download v0.12.8:** [Installer (17.7 MB)](https://github.com/nimalekyt-bit/velor/releases/download/v0.12.8/velor-setup-v0.12.8-x64.exe) · [Portable ZIP (30.7 MB)](https://github.com/nimalekyt-bit/velor/releases/download/v0.12.8/velor-v0.12.8-windows-x64.zip) · [Verify SHA-256](https://velor.woodslab.top/checksums)
- **Requirements:** Windows 10 (21H2+) or Windows 11 (x64) with a Direct3D 11 GPU.

### Highlights

| Feature | Details |
| :--- | :--- |
| **Dynamic Island / Live Pill** | Idle glass lens, live camera/microphone privacy dots, charging alerts, `smin` satellite timer ring, wheel/RMB/swipe slot swap (Media ↔ Timer), ProMotion asymmetric springs. |
| **Tahoe Control Center** | Audio output switcher, per-app volume mixer, Ethernet/Wi-Fi detection, Bluetooth battery, proxy toggle, VPN shortcut, DDC/CI brightness, and Now Playing card. |
| **Spotlight, `Win+V` & Quick Look** | Instant app/window/command search, calculator & unit converter, RAM-only clipboard history (`Win+V`), and `Space` Quick Look file preview. |
| **Smart Stacks** | Multiple folders (Downloads, Screenshots, Desktop, custom) in Fan & Grid layouts with native OLE drag-out and window hover previews. |
| **12 Styles & 6 Live GPU Wallpapers** | *Liquid Glass*, *Frosted*, *Mica Clean*, *OLED Stealth*, *Tahoe Sapphire*, *Cyber Neon* & more; 7 Resonance sound scenes; `.velortheme` import/export; live HLSL wallpapers (**Waves**, **Aurora**, **Rain**, **Space**, **Sakura**, **Winter**). |
| **Game Guard & Watchdog Safety** | Per-monitor fullscreen pause, automatic screenshot/OBS capture compatibility, silent SHA-256 self-updater (`velor-updater ApplyDir`), and emergency taskbar restore via **`Ctrl + Alt + Shift + Backspace`**. |

### Key Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Alt + Space` | Toggle Spotlight *(rebindable to `Ctrl + Alt + Space` or disabled)* |
| `Win + V` | Clipboard history in Spotlight *(opt-in, RAM-only)* |
| `Space` | Quick Look preview for selected file |
| `Win + 1..9` | Focus or launch dock apps *(taskbar replacement mode)* |
| `Ctrl + Alt + Shift + Backspace` | Emergency restore native Windows taskbar (`velor-watchdog`) |
| `Ctrl + Shift + F12` / `F11` | Performance overlay / layout debug grid |

### Build from Source

Requires Rust (`stable`, MSVC toolchain), Windows SDK, and Inno Setup 6 (optional, for the `.exe` installer).

```powershell
powershell -ExecutionPolicy Bypass -File tools\dev-check.ps1
cargo run --release -p velor-core
powershell -ExecutionPolicy Bypass -File tools\release-build.ps1
```

</details>

---

<p align="center">
  <a href="https://velor.woodslab.top">velor.woodslab.top</a> ·
  <a href="https://woodslab.top/">Woodslab</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="LICENSE">MIT License</a>
</p>
