# Maintainer: Aethevasar <Aethevasar@://github.com>
pkgname=stibnitewarp
pkgver=0.7.3
pkgrel=1
pkgdesc="Lightweight GTK4 & Rust client for AmneziaWG / Cloudflare WARP with Zapret DPI bypass"
arch=("x86_64")
url="https://github.com/Aethevasar/StibniteWarp"
license=("MIT")
depends=("gtk4" "pango" "dbus" "amneziawg-tools" "curl" "libnotify")
makedepends=("rust" "cargo" "pkgconf")
optdepends=("zapret: DPI bypass before tunnel startup")
install=stibnitewarp.install
source=("$pkgname-$pkgver.tar.gz::https://github.com/Aethevasar/StibniteWarp/archive/refs/tags/v$pkgver.tar.gz")
sha256sums=('8ff90fdcd2fb8b50bc818e0d612eaa45641f7bb2f0163d98619b43c6787edbe9')

build() {
    cd "$srcdir/StibniteWarp-$pkgver"
    cargo build --release --locked
}

package() {
    cd "$srcdir/StibniteWarp-$pkgver"
    install -Dm755 "target/release/stibnitewarp" "$pkgdir/usr/bin/stibnitewarp"
    install -Dm644 "assets/icon.png" "$pkgdir/usr/share/icons/hicolor/512x512/apps/stibnitewarp.png"
    install -Dm644 "stibnitewarp.desktop" "$pkgdir/usr/share/applications/stibnitewarp.desktop"
    install -Dm644 "LICENSE" "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
