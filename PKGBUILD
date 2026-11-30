# Maintainer: Aethevasar <Aethevasar@://github.com>
pkgname=stibnitewarp
pkgver=0.7.4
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
sha256sums=('144c614e49f6df2b468d6a3905a7887f4482cbab3072f25cc4610718397a6cbf')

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
