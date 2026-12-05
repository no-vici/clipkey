# Maintainer: Clipkey Contributors
pkgname=clipkey
pkgver=0.1.0
pkgrel=1
pkgdesc="Minimal, keyboard-first clipboard manager with Vim keybindings"
arch=('x86_64' 'aarch64')
url="https://github.com/no-vici/clipkey"
license=('Apache-2.0')
depends=('gcc-libs' 'wl-clipboard')
optdepends=('wtype: auto-paste support (--paste / P)')
makedepends=('cargo')
source=("$pkgname-$pkgver.tar.gz")
sha256sums=('SKIP')

build() {
  cd "$srcdir/$pkgname-$pkgver"
  export RUSTUP_TOOLCHAIN=stable
  export CARGO_TARGET_DIR=target
  cargo build --release --locked 2>/dev/null || cargo build --release
}

package() {
  cd "$srcdir/$pkgname-$pkgver"
  install -Dm755 "target/release/$pkgname" "$pkgdir/usr/bin/$pkgname"
  install -Dm644 "README.md" "$pkgdir/usr/share/doc/$pkgname/README.md"
  install -Dm644 "docs/clipkey-manual.pdf" "$pkgdir/usr/share/doc/$pkgname/clipkey-manual.pdf"
}
