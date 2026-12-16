# Installing Kiln

Choose the [Linux archive](#linux-archive), [Nix](#nix) or a [source build](#from-source). Once Kiln opens, [connect your projects and engines](#first-run).

Kiln runs on x86-64 Linux with Wayland or X11. It uses your existing Unreal Engine 5 installation. Kiln doesn’t bundle Unreal binaries, templates or assets.

## Linux archive

Download [kiln-linux-x86_64.tar.gz](https://github.com/pnlt/kiln/releases/download/v0.2.0/kiln-linux-x86_64.tar.gz) and [SHA256SUMS](https://github.com/pnlt/kiln/releases/download/v0.2.0/SHA256SUMS) into the same directory. Open a terminal there and verify the archive before extracting it.

```sh
sha256sum -c --ignore-missing SHA256SUMS &&
tar -xzf kiln-linux-x86_64.tar.gz &&
./kiln-linux-x86_64/kiln
```

The desktop app needs Fontconfig (`libfontconfig1` on Ubuntu), EGL/OpenGL, xkbcommon and the Wayland or X11 client libraries. Install Zenity for a file chooser, or type paths directly.

### Add Kiln to your desktop menu

Make sure your desktop session includes `~/.local/bin` in `PATH`. Run these commands from the download directory.

```sh
install -Dm755 kiln-linux-x86_64/kiln "$HOME/.local/bin/kiln"
install -Dm644 kiln-linux-x86_64/kiln.svg "$HOME/.local/share/icons/hicolor/scalable/apps/kiln.svg"
install -Dm644 kiln-linux-x86_64/kiln.desktop "$HOME/.local/share/applications/kiln.desktop"
```

## Nix

With flakes enabled, try Kiln without installing it.

```sh
nix run github:pnlt/kiln/v0.2.0
```

To add Kiln to your desktop menu, install it in your user profile.

```sh
nix profile add github:pnlt/kiln/v0.2.0
```

If Unreal itself needs an FHS environment on NixOS, see [Custom runtimes](#custom-runtimes).

## From source

Use a checkout of this repository or extract [kiln-source.tar.gz](https://github.com/pnlt/kiln/releases/download/v0.2.0/kiln-source.tar.gz). Open a terminal in the source directory.

With Nix, run `nix run .` to launch Kiln or `nix profile add .` to install it.

For Cargo, install a current stable Rust toolchain with 2024 edition support, a C/C++ toolchain, pkg-config and the Fontconfig development files.

```sh
cargo run --locked --release
```

## First run

If your project already appears, select it and press **Enter**. Otherwise, open **Library settings** with the sliders button or **Ctrl+,**.

- **Engines** — Add the folder containing `Engine/Binaries/Linux/UnrealEditor`. Kiln checks Epic’s Linux installation registry, `~/Engines`, `~/UnrealEngine`, `/opt`, `UE_ROOT` and `PATH` automatically.
- **Project folders** — Add a directory to scan. Kiln starts with `~/Projects` and includes `~/Unreal Projects` and `~/Documents/Unreal Projects` if they exist.
- **Import project** — Pick a single `.uproject` file to leave the rest of its folder out of the library.

If several engines match, [choose a build for this project](usage.md#launch-settings). For C++ projects, check that your engine has a working Linux UnrealBuildTool and SDK.

## Custom runtimes

If you normally launch Unreal through a wrapper, place an executable named `ue-run` beside Kiln’s [settings file](usage.md#settings), usually at `~/.config/kiln/ue-run`.

Kiln passes the absolute path of the engine tool as the first argument, followed by the tool’s arguments. Forward them all to your runtime, preserving spaces in paths. With a systemd user manager and `systemd-run` available, Kiln starts the editor in a transient service. Other sessions launch it directly.

## Tested configurations

| System | What was tested |
| --- | --- |
| NixOS with UE 5.9 | Native Wayland, XWayland, editor launch, blank Blueprint and C++ project creation, C++ editor build |
| Ubuntu 24.04 and Fedora 44 | Linux archive, project discovery, keyboard import and clean exit on virtual X11 |

Editor launches on other distributions, source builds of Unreal and other engine versions still need testing. [Share your results](https://github.com/pnlt/kiln/issues/new).
