# Maintainer: Aethevasar <Aethevasar@://github.com>
pkgname=stibnitewarp
pkgver=0.7.7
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
sha256sums=('ab371ee50326365bf936eb8e9b172feee7c81c519416b4d60b83662fcd56ab29')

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
