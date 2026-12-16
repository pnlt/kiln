# Using Kiln

[Set up your library](installation.md#first-run), then press **/** and type part of a project name. Press **Enter** to open the selection. If two projects share a name, switch to list view to see their paths.

Kiln watches your project folders while it’s open. Press **F5** after reconnecting a drive or changing an engine installation.

## Launch settings

Kiln matches a project’s engine version or registered build ID. If you have both a source build and an installed build of UE 5.9, for example, select the project and press **F2**. Choose the path you want and click **Save settings**.

![Launch settings showing two UE 5.9 builds in different folders](launch-settings.png)

The choice stays local to Kiln. Choose **Automatic matching** to follow the project’s engine association again. Back up your project before opening it in a different engine version.

You can also save launch arguments here. Quote values with spaces, such as `-Log="Orbit Test.log"`.

## Project actions

Right-click a project or use the **…** button to build the editor target, generate project files, run a standalone game or open the latest log. The same menu opens the project folder, IDE or terminal.

**New project** uses your engine’s local Blank Blueprint or C++ template. The desktop app builds a new C++ project before opening it. C++ requires a working Linux UnrealBuildTool and SDK.

## Keyboard shortcuts

| Key | Action |
| --- | --- |
| / or Ctrl+F | Search by project name |
| Arrow keys | Select a project |
| Enter | Open the selection |
| F | Toggle favorite |
| F2 | Choose an engine and edit launch arguments |
| F5 | Refresh projects and engines |
| Ctrl+N | Create a project |
| Ctrl+O | Import a project |
| Ctrl+, | Manage engines and folders |
| Esc | Close the dialog, clear search or quit |

## Command line

Use `kiln add` to register an engine root, project folder or individual `.uproject` file. The library and engine lists also support JSON output.

```sh
kiln engines --json
kiln add "/mnt/games/My Projects"
kiln list --json
kiln open Orbit
```

When names collide, pass the full path.

```sh
kiln open "/mnt/games/My Projects/Orbit/Orbit.uproject"
```

With exactly one detected engine, `kiln new` creates a blank project in the first project folder. Omit `--cpp` for Blueprint. Use the desktop app to choose between multiple engines.

```sh
kiln new Island --cpp
kiln build Island
```

Listing, registering, creating and building work without a display. The library window, `kiln import` and opening the editor require a graphical session.

## Settings

Kiln saves library paths, favorites, view preferences and launch settings in `$XDG_CONFIG_HOME/kiln/settings.json`, normally `~/.config/kiln/settings.json`. Removing a folder from the library leaves its files on disk.

- Set `KILN_IDE` or `TERMINAL` to an executable to override tool detection.
- To use your own thumbnail, put `Orbit.png` beside `Orbit.uproject`. Kiln prefers it over Unreal’s automatic screenshot.
- If your engine needs a wrapper, [configure a custom runtime](installation.md#custom-runtimes).
