<p align="center">
  <img src="packaging/io.github.phantom.Studio.svg" width="56" alt="Phantom Studio logo" />
</p>

# PhantomTKL Tri-Mode Gasket Driver For Linux


[Link of The Keyboard](https://www.thecosmicbyte.com/product/cosmic-byte-phantom-tkl-tri-mode-gasket-hot-swappable-mechanical-switch-keyboard/)

The Driver Was Built from Scratch For Linux and MacOS


# Installation

Install or update automatically on Linux (Arch, Ubuntu/Debian, Fedora, or AppImage fallback) and macOS (Apple Silicon):

```sh
curl -fsSL https://raw.githubusercontent.com/Nirusaki-Malaal/phantom-tkl-driver/main/install.sh | sh
```

# How To Build Your Own Binary
## For MacOS
```sh
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install Dependencies 
brew install gtk4 librsvg pkg-config

# Build
git clone https://github.com/Nirusaki-Malaal/phantom-tkl-driver.git
cd phantom-tkl-driver
cargo build --release -p phantom-tkl-gui

# Run
./target/release/phantom-tkl-gui
```
## For Linux
```sh
# 1. Install dependencies (pick your distro)
# Arch / CachyOS / EndeavourOS
sudo pacman -S gtk4 hidapi pkgconf librsvg

# Ubuntu / Debian
sudo apt install libgtk-4-dev libhidapi-dev libudev-dev pkg-config librsvg2-dev build-essential

# Fedora
sudo dnf install gtk4-devel hidapi-devel systemd-devel pkgconf-pkg-config librsvg2-devel

# 2. Build
git clone https://github.com/Nirusaki-Malaal/phantom-tkl-driver.git
cd phantom-tkl-driver
cargo build --release -p phantom-tkl-gui

# 3. Allow non-root USB/uinput access
sudo tee /etc/udev/rules.d/99-phantom-tkl.rules >/dev/null <<'EOF'
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="320f", ATTRS{idProduct}=="505b", MODE="0660", TAG+="uaccess"
KERNEL=="uinput", MODE="0660", GROUP="input", TAG+="uaccess"
EOF
sudo udevadm control --reload-rules && sudo udevadm trigger

# 4. Run
./target/release/phantom-tkl-gui
```
*(Optional: for global background macro recording and virtual-keyboard macro playback, run `sudo usermod -aG input $USER` and log out/in.)*



## Features
- All 18 Effects + Custom Mode Made Working , with 10 in-memory slots for custom Mode 
- Super Lock, WASD Swap, N-Key Anti Ghosting Enable , Polling Rate Settings
- Macros , Custom Profiles, Keyboard Assignments
- Frosted Background, Clean UI

# AI usage disclosure
The Frontend Was Built Using Deepseek v4.1 Flash , The Testing , Reverse Engineering (Packet Capturing), The Backend Protocol was implemented and Handcoded Manually.

# Screenshots

| Lighting | Keymap |
| :---: | :---: |
| ![Lighting](docs/screenshots/lighting.png) | ![Keymap](docs/screenshots/keymap.png) |

| Macros | Profiles |
| :---: | :---: |
| ![Macros](docs/screenshots/macros.png) | ![Profiles](docs/screenshots/profiles.png) |

| Device |
| :---: |
| ![Device](docs/screenshots/device.png) |

# License

Licensed under the [MIT License](LICENSE).
