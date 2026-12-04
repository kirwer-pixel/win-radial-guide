# Win Radial Guide

![Win Radial Guide](docs/screenshot.png)

An animated radial overlay for Windows designed to **help you learn and memorize `Win + A–Z` keyboard shortcuts**.

Hold the `Win` key (default `400 ms`) to reveal a sleek circular menu around a central `WIN` key. Quick combinations like `Win + E` or `Win + D` work normally without triggering the overlay.

## Features
- **Portable `.exe` (no installation required)**: just run the executable! You can also enable **Start with Windows** in settings.
- **Shortcut learning aid**: clear visual layout with color-coded sectors, icons, and live center preview on hover.
- **Smart `Win` key hook**: triggers only on long press (`150–1500 ms` configurable); normal shortcuts are never interrupted.
- **Customizable appearance**: Light & Dark themes, 5 color palettes (*Colorful*, *Gray*, *Warm Amber*, *Ocean*, *Emerald*), colored or monochrome icons.
- **Windows 11 / 10 aware**: automatically dims Windows 11–only shortcuts (`J`, `N`, `W`, `Z`) when running on older Windows builds.
- **Draggable & persistent**: drag anywhere by the center key or background; position is saved automatically.
- **Multi-language**: English (`EN`), Russian (`RU`), German (`DE`), Spanish (`ES`).
- **System tray & Autostart**: runs quietly in the tray with optional Windows startup toggle.

## Development
```bash
npm install
npm run tauri dev
```

## Build
```bash
npm run tauri build
```

---

# Win Radial Guide (Русский)

Анимированное круговое радиальное меню для Windows, созданное **для помощи в запоминании горячих клавиш `Win + A–Z`**.

Удерживайте клавишу `Win` (по умолчанию `400 мс`), чтобы открыть круглое меню вокруг центральной клавиши `WIN`. Быстрые комбинации вроде `Win + E` или `Win + D` срабатывают как обычно и не вызывают оверлей.

## Возможности
- **Не требует установки (Portable `.exe`)**: просто запустите файл! При желании можно включить **автозапуск вместе с Windows** в настройках.
- **Помощь в запоминании**: наглядная круговая схема с цветовыми секторами, иконками и живым превью в центре при наведении.
- **Умный перехват `Win`**: срабатывает только при долгом удержании (`150–1500 мс`, настраивается в меню), не мешая обычным сочетаниям клавиш.
- **Гибкое оформление**: светлая и тёмная темы, 5 цветовых схем (*Разноцветная*, *Серая*, *Тёплый жёлтый*, *Океан*, *Изумруд*), цветные или одноцветные иконки.
- **Проверка версии Windows**: на Windows 10 комбинации, доступные только в Windows 11 (`J`, `N`, `W`, `Z`), автоматически выделяются серым.
- **Перетаскивание и память позиции**: окно можно перетаскивать мышкой, а его положение сохраняется автоматически.
- **Локализации**: Русский (`RU`), English (`EN`), Deutsch (`DE`), Español (`ES`).
- **Системный трей и автозапуск**: работа в фоне из трея и быстрое включение автозапуска с Windows.
