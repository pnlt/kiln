# Kiln

**Open Unreal Engine 5 projects directly from your Linux desktop.** Press `/`, type part of a project name and hit Enter. Kiln finds the matching engine, starts the editor and exits.

Kiln is a small Rust and Slint app for Wayland and X11. It works offline with your existing Unreal installations. Your project library stays on your machine.

[Download for Linux x86-64](https://github.com/pnlt/kiln/releases/latest) · [Report a bug](https://github.com/pnlt/kiln/issues/new?template=bug.yml) · [Suggest an improvement](https://github.com/pnlt/kiln/issues/new)

![Kiln showing six sample projects, two favorites and one project with a missing engine](docs/library.png)

## Try it

### NixOS

With flakes enabled, launch Kiln directly from GitHub.

```sh
nix run github:pnlt/kiln/v0.2.0
```

### Linux x86-64 archive

Download [the archive](https://github.com/pnlt/kiln/releases/download/v0.2.0/kiln-linux-x86_64.tar.gz) and [SHA256SUMS](https://github.com/pnlt/kiln/releases/download/v0.2.0/SHA256SUMS) to the same directory. The optional `kiln-source.tar.gz` contains the corresponding source and build instructions.

```sh
sha256sum -c --ignore-missing SHA256SUMS
tar -xzf kiln-linux-x86_64.tar.gz
./kiln-linux-x86_64/kiln
```

Kiln needs a graphical session, Fontconfig, EGL/OpenGL, xkbcommon and the Wayland or X11 client libraries. On Ubuntu, the Fontconfig runtime package is `libfontconfig1`. Zenity provides the optional file chooser. You can also type paths directly.

To add Kiln to your desktop menu, run the following from the extracted folder. Make sure `~/.local/bin` is in your desktop session’s `PATH`.

```sh
install -Dm755 kiln "$HOME/.local/bin/kiln"
install -Dm644 kiln.svg "$HOME/.local/share/icons/hicolor/scalable/apps/kiln.svg"
install -Dm644 kiln.desktop "$HOME/.local/share/applications/kiln.desktop"
```

### From source

Run either command from the source directory.

```sh
nix run .
```

```sh
cargo run --locked --release
```

For Cargo builds, install a current stable Rust toolchain with the 2024 edition, a C/C++ toolchain, pkg-config and Fontconfig development files.

On NixOS, install the desktop entry and icon with `nix profile install .` if you use a user profile. Unreal itself may need an FHS environment. See [Custom runtimes](#custom-runtimes).

## First run

1. Open **Library settings** with the sliders button or **Ctrl+,**. Kiln looks in Epic’s Linux installation registry, `~/Engines`, `~/UnrealEngine`, `/opt`, `UE_ROOT` and the executable search path.
2. If your build is missing, add its root folder under **Engines**. Look for the directory containing `Engine/Binaries/Linux/UnrealEditor`.
3. Under **Project folders**, add the directories you work in. Kiln starts with `~/Projects` and existing Unreal Projects folders in your home directory and Documents. Use **Import project** to add an individual file.
4. Select a project and press **Enter**. In list view you can distinguish projects with the same name by their folder paths.

## Choosing an engine

Kiln matches the project’s engine version or registered build ID. If two builds match, press **F2** and pick the installation by its path. Kiln remembers your choice without rewriting the `.uproject` file. Back up your project before opening it with another engine version.

![Launch settings for a sample project with source and installed UE 5.9 builds](docs/launch-settings.png)

You can also save launch arguments here. Use quotes around values that contain spaces, such as `-Log="Orbit Test.log"`.

Right-click a card to build the editor target, generate project files, run a standalone game, open the latest log or choose a development tool.

**New project** creates Blank Blueprint or C++ projects from local UE5 templates. The GUI builds new C++ projects before opening them. C++ requires a working Linux UnrealBuildTool and SDK. Kiln includes no Unreal binaries, templates or assets.

## Keyboard

| Key | Action |
| --- | --- |
| / or Ctrl+F | Search by project name |
| Arrow keys, Enter | Select and open |
| F | Toggle favorite |
| F2 | Set project engine and launch arguments |
| F5 | Refresh projects and engines |
| Ctrl+N | Create a project |
| Ctrl+O | Import a project |
| Ctrl+, | Manage engines and folders |
| Esc | Close the dialog, clear search or quit |

## Command line

```sh
kiln engines --json
kiln add "/mnt/games/My Projects"
kiln list --json
kiln open Orbit
kiln open "/mnt/games/My Projects/Orbit/Orbit.uproject"
kiln new Island --cpp
kiln build Island
```

Commands work without a display except for the GUI, import and opening the editor. Use full paths when names collide. `new` writes to the first project folder and requires one detected engine. Use the GUI to choose among multiple engines. `kiln add` accepts an engine root, a project folder or an individual project file.

## Custom runtimes

Kiln reads `$XDG_CONFIG_HOME/kiln/settings.json` (normally `~/.config/kiln/settings.json`). This stores library paths, favorites, view preferences and per-project launch settings. Removing a folder from Kiln leaves the files on disk.

An optional executable named `ue-run` beside the settings file can start engine tools inside a custom runtime. Its first argument is the absolute tool path, followed by the project and flags. It must forward all arguments. With a user systemd manager available, the GUI starts the editor in its own transient service. Other sessions launch it directly.

Set `KILN_IDE` or `TERMINAL` to an executable to override tool detection. A PNG named after the project beside the .uproject file takes precedence over Unreal’s automatic screenshot.

## Status

| Environment | Verified locally |
| --- | --- |
| NixOS, UE 5.9 | Native Wayland, XWayland, editor launch, Blank Blueprint and C++ creation, C++ editor build |
| Ubuntu 24.04 and Fedora 44 | Same x86-64 archive, project discovery, keyboard import and clean exit on virtual X11 |

Unreal itself was tested only on NixOS. Source builds and other engine versions still need testing.

Project creation currently supports Blank templates only. Kiln watches local project folders while running. Press F5 after reconnecting a drive or changing an engine installation.

See [Contributing](CONTRIBUTING.md) and the [changelog](CHANGELOG.md). Licensed under [GPL-3.0-only](LICENSE). Kiln is independent of Epic Games.
