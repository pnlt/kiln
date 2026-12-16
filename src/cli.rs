use crate::{
    engine::{self, Engine},
    projects::{self, Preferences},
};
use std::{io, path::Path};

const HELP: &str = "Kiln · Unreal project launcher
  kiln                          Open the library
  kiln list [--json]            List projects
  kiln engines [--json]         Show registered engines
  kiln open <name|file>         Open a project
  kiln build <name|file>        Build its Linux editor target
  kiln new <name> [--cpp]       Create a blank project in the first folder
  kiln import [paths...]        Import projects and folders into the GUI
  kiln add <path>               Register a project, folder or engine";

pub fn run(
    args: &[String],
    config: &Path,
    prefs: &Preferences,
    engines: &[Engine],
) -> io::Result<()> {
    let cmd = args[0].as_str();
    let rest = &args[1..];
    match (cmd, rest) {
        ("help" | "--help" | "-h", _) => println!("{HELP}"),
        ("--version", _) => println!("Kiln {}", env!("CARGO_PKG_VERSION")),
        ("engines" | "list", []) => return list(cmd, prefs, engines, false),
        ("engines" | "list", [flag]) if flag == "--json" => return list(cmd, prefs, engines, true),
        ("add", [path]) => {
            let path = Path::new(path).canonicalize()?;
            let mut updated = prefs.clone();
            let kind = if path.ends_with("UnrealEditor")
                || path.join("Engine/Build/Build.version").is_file()
            {
                "engine"
            } else if path.is_dir() {
                "folder"
            } else {
                "project"
            };
            updated.add(kind, &path)?;
            updated.save(config)?;
        }
        ("new", [name]) => return create(name, false, prefs, engines),
        ("new", [name, flag]) if flag == "--cpp" => return create(name, true, prefs, engines),
        ("open" | "build", [name]) => return execute(cmd, name, config, prefs, engines),
        _ => return Err(io::Error::other(HELP)),
    }
    Ok(())
}

fn list(cmd: &str, prefs: &Preferences, engines: &[Engine], json: bool) -> io::Result<()> {
    if cmd == "engines" {
        if json {
            println!("{}", serde_json::to_string(engines)?);
        } else {
            for e in engines {
                println!("UE {}\t{}", e.version, e.root.display());
            }
        }
        return Ok(());
    }
    let (items, skipped) = prefs.scan(&mut vec![]);
    if skipped > 0 {
        eprintln!("{skipped} unreadable projects");
    }
    if json {
        println!("{}", serde_json::to_string(&items)?);
    } else {
        for p in items {
            println!("{}\t{}\t{}", p.name, p.version, p.file.display());
        }
    }
    Ok(())
}

fn create(name: &str, cpp: bool, prefs: &Preferences, engines: &[Engine]) -> io::Result<()> {
    let [engine] = engines else {
        return Err(io::Error::other(
            "Choose an installation in the desktop app",
        ));
    };
    let dir = prefs
        .roots()
        .first()
        .ok_or_else(|| io::Error::other("No project folder"))?;
    let file = projects::create(dir, &engine.root, engine.association(), name, cpp)?;
    println!("{}", file.display());
    Ok(())
}

fn execute(
    cmd: &str,
    name: &str,
    config: &Path,
    prefs: &Preferences,
    engines: &[Engine],
) -> io::Result<()> {
    let path = Path::new(name);
    let p = if path.is_file() {
        projects::read(&path.canonicalize()?)?
    } else {
        let mut matches = prefs
            .scan(&mut vec![])
            .0
            .into_iter()
            .filter(|p| p.name.eq_ignore_ascii_case(name));
        let p = matches
            .next()
            .ok_or_else(|| io::Error::other("Project not found"))?;
        if matches.next().is_some() {
            return Err(io::Error::other("Duplicate name. Pass the .uproject path"));
        }
        p
    };
    let e = engine::resolve(engines, &p, prefs)?;
    if cmd == "build" {
        e.build(config, &p.file, false)?;
    } else {
        e.launch(
            config,
            Some(&p.file),
            prefs.arguments.get(&p.file).map_or("", String::as_str),
        )?;
    }
    Ok(())
}
