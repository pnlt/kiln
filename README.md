<p align="center">
  <img src="ui/kiln.svg" width="96" height="96" alt="">
</p>

<h1 align="center">Kiln</h1>

<p align="center">A small Unreal Engine 5 project launcher for Linux.</p>

<p align="center">
  <a href="https://github.com/pnlt/kiln/releases/latest">Download</a> ·
  <a href="docs/installation.md">Installation</a> ·
  <a href="docs/usage.md">Using Kiln</a>
</p>

## Why Kiln?

Unreal Editor ran smoothly on my NixOS desktop, but scrolling through the news in the Project Browser felt choppy. Most days I just wanted to reopen yesterday’s project.

That’s why Kiln opens straight to your projects. Press <kbd>/</kbd>, type a few letters and hit <kbd>Enter</kbd>. Kiln starts the matching editor and closes.

![Kiln’s library with two favorites and one project missing its engine](docs/library.png)

## One library, several engines

Kiln finds `.uproject` files across your folders and matches each one to a local engine. In the library above, you can open **CinderPass** right away. **DriftLab** needs UE 5.7, so Kiln flags the missing version before you try to open it.

Have two builds of the same version? Press <kbd>F2</kbd> to pick one by path. Kiln remembers your choice locally and leaves the project’s `.uproject` file alone.

You can also create a blank Blueprint or C++ project, build an editor target or run a standalone game. See [project actions, shortcuts and CLI commands](docs/usage.md).

## Installation

[Download Kiln for Linux x86-64](https://github.com/pnlt/kiln/releases/latest) or try it with Nix.

```sh
nix run github:pnlt/kiln/v0.2.0
```

Kiln works offline on Wayland and X11. You’ll need your own Linux build of Unreal Engine. The [installation guide](docs/installation.md) covers desktop integration, source builds and finding your first project.

## Feedback

I’ve tested editor launches with UE 5.9 on NixOS. If you use another engine version, a source build or a different distribution, I’d love to hear [how it went](https://github.com/pnlt/kiln/issues/new).

[Report a bug](https://github.com/pnlt/kiln/issues/new?template=bug.yml) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)

Kiln is an independent project built with Rust and Slint, licensed under [GPL-3.0-only](LICENSE). It has no affiliation with Epic Games.
