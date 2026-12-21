# Installation & Distribution

## 1. Cargo Install (Recommended)

From a local checkout:

```sh
cargo install --path . --locked
```

Directly from GitHub:

```sh
cargo install --git https://github.com/aditya-nv-06/dvim.git --locked
```

Ensure `~/.cargo/bin` is on your `PATH`.

---

## 2. Source Install

Using the included installer script:

```sh
./scripts/install.sh
```

Or manually:

```sh
git clone https://github.com/aditya-nv-06/dvim.git
cd dvim
cargo build --release --locked
sudo install -Dm755 target/release/dvim /usr/local/bin/dvim
```

---

## 3. Per-Distro Prerequisites & Packaging Configs

Dvim compiles Tree-sitter C/C++ grammars during build, so a C compiler (`gcc` or `clang`) and Rust (`cargo`) are required when building from source.

### Arch Linux / Manjaro / EndeavourOS

Install prerequisites:

```sh
sudo pacman -S --needed base-devel rust git
```

Build and install the package using [packaging/arch/PKGBUILD](../packaging/arch/PKGBUILD):

```sh
cd packaging/arch
makepkg -si
```

### Debian / Ubuntu / Pop!_OS / Linux Mint

Install prerequisites:

```sh
sudo apt-get update
sudo apt-get install -y build-essential curl git pkg-config
```

Package metadata is provided in [packaging/debian/control](../packaging/debian/control). You can also build a `.deb` with `cargo-deb` or install via `cargo install --path . --locked`.

### Fedora / RHEL / Rocky / AlmaLinux

Install prerequisites:

```sh
sudo dnf install -y gcc cargo rust git
```

An RPM spec file is provided at [packaging/rpm/dvim.spec](../packaging/rpm/dvim.spec):

```sh
rpmbuild -ba packaging/rpm/dvim.spec
```

### openSUSE

```sh
sudo zypper install -y gcc cargo rust git
cargo install --git https://github.com/aditya-nv-06/dvim.git --locked
```

### Alpine Linux

```sh
apk add build-base cargo rust git
cargo install --git https://github.com/aditya-nv-06/dvim.git --locked
```

### Nix / NixOS

A Nix derivation is provided at [packaging/nix/default.nix](../packaging/nix/default.nix):

```sh
nix-build packaging/nix/default.nix
```

### macOS (Homebrew)

A Homebrew formula is provided at [packaging/homebrew/dvim.rb](../packaging/homebrew/dvim.rb):

```sh
brew install --build-from-source ./packaging/homebrew/dvim.rb
```

---

## 4. Optional Runtime Dependencies

- **Clipboard**: `wl-copy`/`wl-paste` (Wayland) or `xclip`/`xsel` (X11)
- **Git UI**: `git`
- **Language Servers**: run `:toolbox` inside Dvim to inspect and install LSP servers
