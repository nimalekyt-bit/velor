# Velor

**Silky-Smooth Native Taskbar & Dock for Windows 10/11**

Нативная кастомная панель задач и док для Windows, написанные на **Rust + Direct3D 11 + DirectComposition + Direct2D/DirectWrite + HLSL**:
- **Visual-First:** модульный движок материалов (*Flat Minimal*, *Native Mica/Acrylic*, *Frosted Glass*, *Liquid Glass*, *Aura Glow*, пользовательские HLSL-шейдеры), SDF-геометрия (`squircle`), адаптивный контраст.
- **Пружинная физика:** анимации на нативной герцовке каждого монитора (60–480 Гц) и режим сна `0 FPS / 0% GPU` в простое.
- **Zero-Impact Game Guard:** 0 DLL-инжектов, мгновенная заморозка рендера и захвата экрана на игровом мониторе.
- **Zero-Mock Production Rule:** никаких заглушек — все окна, иконки, мониторы и метрики берутся в реальном времени из Windows API.

## Требования
- Windows 10 (21H2+) / Windows 11 (включая 24H2+)
- Rust (`stable`, MSVC toolchain) + Visual Studio Build Tools / Windows SDK

## Команды разработки
```powershell
# Проверка локализаций
powershell -ExecutionPolicy Bypass -File tools\check-locales.ps1

# Полный контроль качества (fmt, clippy, unit/integration/shader/WARP-тесты, лимит 500 строк)
powershell -ExecutionPolicy Bypass -File tools\dev-check.ps1

# Smoke-тест живого GPU-пайплайна с отладочным слоем DirectX
cargo run -p velor-core -- --smoke-test --gpu-debug

# Запуск живого прототипа Фазы 0
cargo run -p velor-core
```
