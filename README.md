# <img src="assets/icon.png" width="38" align="center" /> StibniteWarp

![Arch Linux](https://shields.io)
![Rust](https://shields.io)
![GTK4](https://shields.io)
![License: MIT](https://shields.io)

Лёгкий нативный десктоп-клиент на **Rust + GTK4** для управления туннелями **AmneziaWG / Cloudflare WARP** в Linux с автоматическим обходом DPI через **zapret**.

---

## Поддерживаемые дистрибутивы

| Дистрибутив | Статус | Способ установки |
| :--- | :--- | :--- |
| **Arch Linux / EndeavourOS / CachyOS / Manjaro** | Полная поддержка | Готовый `PKGBUILD` (`makepkg -si`) |
| **Debian / Ubuntu / Linux Mint** | Сборка из исходников | `cargo build --release` |
| **Fedora / openSUSE** | Сборка из исходников | `cargo build --release` |

---

## Требование: обход DPI (`zapret`)

Для стабильной работы в сетях с DPI-фильтрацией (включая регистрацию новых профилей через Cloudflare API и прохождение трафика WARP) **необходимо заранее установить `zapret`**.

### Как StibniteWarp взаимодействует с `zapret`:
1. **Автопоиск каталога**: приложение само находит установленный `zapret` в домашней директории, `/opt` или `/usr/local/share` (также можно указать папку вручную кнопкой **«Папка...»** в настройках).
2. **Автозапуск перед подключением**: при включённой опции *«DPI-обход (zapret) перед запуском»* служба автоматически поднимается перед стартом туннеля.
3. **Автоподбор стратегии**: во вкладке **«Настройки»** доступна кнопка **«Автоподбор стратегии zapret»** — она один раз запрашивает права администратора, перебирает доступные стратегии, проверяет доступность Cloudflare WARP API и отображает процесс в выезжающем мини-терминале.

---

## Основные возможности

- **Минимальное потребление памяти**: один нативный бинарник (~3 МБ) со вшитыми ресурсами и шрифтом `Tiny5`, ~33 МБ собственной памяти (`RssAnon`).
- **Револьвер профилей**: быстрое переключение между `awg0.conf`, `awg1.conf`, `awg2.conf` кнопками или колёсиком мыши прямо на главном экране.
- **Генератор профилей Cloudflare WARP**: регистрация нового аккаунта в 1 клик с обходом блокировки DNS (через DoH + `--resolve`) и многопоточным поиском самого быстрого Endpoint из пула Cloudflare.
- **Интерфейс**: тёмная и светлая темы, анимированный градиент, автоскрытие верхней панели навигации и нативный D-Bus трей для **Waybar**.
- **Безопасность**: ключи профилей сохраняются с правами `0600`, опасные директивы `PreUp`/`PostUp`/`PreDown`/`PostDown` в конфигах заблокированы, повышение прав выполняется через системный Polkit (`pkexec`) без модификации `/etc/sudoers.d/`.

---

## Установка

### 1. Arch Linux (в одну команду)
```bash
git clone https://github.com/Aethevasar/StibniteWarp.git /tmp/stibnitewarp && cd /tmp/stibnitewarp && makepkg -si && rm -rf /tmp/stibnitewarp
```
*(Примечание: публикация в AUR через `yay -S stibnitewarp` будет добавлена после возобновления регистрации новых аккаунтов на `aur.archlinux.org`; готовые `PKGBUILD` и `.SRCINFO` уже включены в репозиторий).*

### 2. Сборка из исходников (Debian / Ubuntu / Fedora)
Установите системные зависимости (`gtk4`, `pango`, `dbus`, `curl`, `libnotify`, `amneziawg-tools`, `rust`, `cargo`), затем:
```bash
git clone https://github.com/Aethevasar/StibniteWarp.git
cd StibniteWarp
cargo build --release
sudo install -Dm755 target/release/stibnitewarp /usr/bin/stibnitewarp
sudo install -Dm644 assets/icon.png /usr/share/icons/hicolor/512x512/apps/stibnitewarp.png
sudo install -Dm644 stibnitewarp.desktop /usr/share/applications/stibnitewarp.desktop
```

---

## Обновление

Приложение автоматически проверяет наличие новых релизов на GitHub при запуске и отправляет системное уведомление при выходе новой версии.

Обновиться можно двумя способами:
1. **Через интерфейс**: откройте вкладку **«Настройки»** -> нажмите **«Обновить сейчас»** (потребуется подтверждение прав администратора для установки нового бинарника в `/usr/bin/stibnitewarp`).
2. **Вручную из репозитория**:
```bash
git clone https://github.com/Aethevasar/StibniteWarp.git /tmp/stibnitewarp && cd /tmp/stibnitewarp && makepkg -si && rm -rf /tmp/stibnitewarp
```

---

## Настройка Hyprland и Waybar

Для корректного отображения компактного плавающего окна в **Hyprland** добавьте в `~/.config/hypr/hyprland.conf`:
```ini
windowrulev2 = float, title:^(StibniteWarp).*
windowrulev2 = size 540 840, title:^(StibniteWarp).*
```

Для отображения иконки статуса в системном трее **Waybar** убедитесь, что в панели включён модуль `"tray"`.

---

## Лицензия

Распространяется под лицензией [MIT](LICENSE).
