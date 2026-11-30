# StibniteWarp
Лёгкий нативный десктоп-клиент на **Rust + GTK4** для управления туннелями **AmneziaWG / Cloudflare WARP** в Linux с автоматическим обходом DPI через **zapret**.
## Поддерживаемые дистрибутивы: Arch Linux, Debian/Ubuntu, Fedora/openSUSE.
## Требование: обход DPI (`zapret`) должен быть установлен заранее для работы с Cloudflare API и туннелями.
## Основные возможности
- Минимальное потребление памяти (~33 МБ), револьвер профилей, автоподбор стратегий zapret.
## Установка
### Arch Linux
sudo pacman -S --needed git base-devel rust gtk4 pango dbus amneziawg-tools curl libnotify && git clone https://github.com /tmp/stibnitewarp && cd /tmp/stibnitewarp && makepkg -si
### Debian / Ubuntu / Linux Mint
sudo apt update && sudo apt install -y git curl build-essential pkg-config libgtk-4-dev libpango1.0-dev libdbus-1-dev libnotify-bin amneziawg-tools && cargo build --release
### Fedora
sudo dnf install -y git gcc pkgconf-pkg-config gtk4-devel pango-devel dbus-devel libnotify amneziawg-tools rust cargo && cargo build --release
## Обновление и настройка
Поддерживается автопроверка обновлений, настройка правил для Hyprland и интеграция с Waybar. Распространяется под лицензией MIT.
