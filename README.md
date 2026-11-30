# StibniteWarp

Лёгкий нативный десктоп-клиент на **Rust + GTK4** для управления туннелями **AmneziaWG / Cloudflare WARP** в Linux с автоматическим обходом DPI через **zapret**.

## Основные возможности

- **Минимальное потребление ресурсов**: нативный бинарник (~3 МБ), потребление оперативной памяти около 33 МБ.
- **Револьвер профилей**: переключение между конфигурациями с помощью кнопок или колёсика мыши.
- **Генератор Cloudflare WARP**: создание нового аккаунта в 1 клик с обходом DNS-блокировок и поиском оптимального Endpoint.
- **Интерфейс и безопасность**: тёмная/светлая темы, Waybar-трей, права `0600` на ключи и безопасное повышение привилегий через Polkit (`pkexec`).

## Требование: обход DPI (`zapret`)

Для работы в сетях с DPI-фильтрацией перед запуском туннелей **рекомендуется установить `zapret`**. Приложение умеет автоматически находить его каталог, запускать службу перед стартом соединения и подбирать оптимальную стратегию через встроенную утилиту в настройках.

## Установка

Скачать StibniteWarp-x86_64.AppImage со страницы Releases, выдать права chmod +x StibniteWarp-x86_64.AppImage и запустить ./StibniteWarp-x86_64.AppImage (для поднятия туннеля в системе должен быть установлен пакет amneziawg-tools).

### Arch Linux / EndeavourOS / CachyOS / Manjaro

**Способ 1 — Готовый пакет без компиляции (рекомендуется):**
Скачайте файл `stibnitewarp-*-x86_64.pkg.tar.zst` со страницы [Releases](https://github.com/Aethevasar/StibniteWarp) и установите его одной командой (зависимости подтянутся автоматически):

~~~bash
sudo pacman -U stibnitewarp-*-x86_64.pkg.tar.zst
~~~

**Способ 2 — Сборка из исходников:**

~~~bash
sudo pacman -S --needed git base-devel rust gtk4 pango dbus curl libnotify
yay -S --needed amneziawg-tools amneziawg-go
git clone https://github.com/Aethevasar/StibniteWarp /tmp/stibnitewarp && cd /tmp/stibnitewarp && makepkg -si && rm -rf /tmp/stibnitewarp
~~~

### Debian / Ubuntu / Linux Mint

Можно скачать готовый бинарник `stibnitewarp` со страницы [Releases](https://github.com/Aethevasar/StibniteWarp) (`chmod +x stibnitewarp && sudo mv stibnitewarp /usr/bin/`) или собрать из исходников:

~~~bash
sudo add-apt-repository -y ppa:amnezia/ppa
sudo apt update && sudo apt install -y git curl build-essential pkg-config libgtk-4-dev libpango1.0-dev libdbus-1-dev libnotify-bin amneziawg-tools amneziawg-dkms cargo
git clone https://github.com/Aethevasar/StibniteWarp /tmp/stibnitewarp && cd /tmp/stibnitewarp
cargo build --release
sudo install -Dm755 target/release/stibnitewarp /usr/bin/stibnitewarp
sudo install -Dm644 assets/icon.png /usr/share/icons/hicolor/512x512/apps/stibnitewarp.png
sudo install -Dm644 stibnitewarp.desktop /usr/share/applications/stibnitewarp.desktop
rm -rf /tmp/stibnitewarp
~~~

### Fedora

~~~bash
sudo dnf copr enable -y amnezia/amneziawg
sudo dnf install -y git gcc pkgconf-pkg-config gtk4-devel pango-devel dbus-devel libnotify amneziawg-tools amneziawg-dkms rust cargo
git clone https://github.com/Aethevasar/StibniteWarp /tmp/stibnitewarp && cd /tmp/stibnitewarp
cargo build --release
sudo install -Dm755 target/release/stibnitewarp /usr/bin/stibnitewarp
sudo install -Dm644 assets/icon.png /usr/share/icons/hicolor/512x512/apps/stibnitewarp.png
sudo install -Dm644 stibnitewarp.desktop /usr/share/applications/stibnitewarp.desktop
rm -rf /tmp/stibnitewarp
~~~

## Настройка Hyprland и Waybar

Для компактного плавающего окна в `~/.config/hypr/hyprland.conf` добавьте:

~~~ini
windowrulev2 = float, title:^(StibniteWarp).*
windowrulev2 = size 540 840, title:^(StibniteWarp).*
~~~

Для отображения иконки статуса в **Waybar** убедитесь, что в панели включён модуль `"tray"`.

## Лицензия

Распространяется под лицензией [MIT](LICENSE).
