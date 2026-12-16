use crate::projects::{Preferences, Project};
use serde::Serialize;
use std::{
    env, fs, io,
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
};

const EDITOR: &str = "Engine/Binaries/Linux/UnrealEditor";
const BUILD: &str = "Engine/Build/BatchFiles/Linux/Build.sh";

#[derive(Clone, Debug, Serialize)]
pub struct Engine {
    pub root: PathBuf,
    pub version: String,
    pub source: bool,
    pub ids: Vec<String>,
}

fn normalize(id: &str) -> String {
    id.trim()
        .trim_start_matches("UE_")
        .trim_matches(['{', '}'])
        .to_ascii_lowercase()
}

fn executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

pub fn on_path(name: &str) -> bool {
    env::var_os("PATH")
        .is_some_and(|paths| env::split_paths(&paths).any(|dir| executable(&dir.join(name))))
}

impl Engine {
    pub fn read(path: &Path) -> io::Result<Self> {
        let mut root = path.canonicalize()?;
        if root.ends_with(EDITOR) {
            root = root.ancestors().nth(4).unwrap().to_owned();
        }
        if root.ends_with("Engine") && root.join("Build/Build.version").is_file() {
            root.pop();
        }
        if !executable(&root.join(EDITOR)) {
            return Err(io::Error::other(
                "Select a UE5 folder containing Engine/Binaries/Linux/UnrealEditor",
            ));
        }
        let v: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("Engine/Build/Build.version"))?)?;
        let (Some(5), Some(minor)) = (v["MajorVersion"].as_u64(), v["MinorVersion"].as_u64())
        else {
            return Err(io::Error::other("Invalid UE5 Build.version"));
        };
        let marker = root.join("Engine/Build/InstalledBuild.txt");
        let id = fs::read_to_string(&marker).unwrap_or_default();
        let mut ids = vec![];
        if !id.trim().is_empty() {
            ids.push(id.trim().into());
        }
        Ok(Self {
            root,
            version: format!("5.{minor}"),
            source: !marker.is_file(),
            ids,
        })
    }

    pub fn association(&self) -> &str {
        self.ids
            .iter()
            .find(|id| !id.starts_with("UE_"))
            .map(String::as_str)
            .unwrap_or(&self.version)
    }

    fn command(&self, config: &Path, tool: &str) -> io::Result<Command> {
        let path = self.root.join(tool);
        if !executable(&path) {
            return Err(io::Error::other(format!(
                "Missing executable {}",
                path.display()
            )));
        }
        let runner = config.join("ue-run");
        if runner.exists() {
            let mut cmd = Command::new(runner);
            cmd.arg(path);
            Ok(cmd)
        } else {
            Ok(Command::new(path))
        }
    }

    pub fn launch(&self, config: &Path, project: Option<&Path>, args: &str) -> io::Result<()> {
        let mut cmd = self.command(config, EDITOR)?;
        if let Some(p) = project {
            cmd.arg(p);
        }
        cmd.args(arguments(args)?);
        // A desktop launcher may terminate children in its own service when it exits.
        if env::var_os("XDG_RUNTIME_DIR")
            .is_some_and(|p| Path::new(&p).join("systemd/private").exists())
            && on_path("systemd-run")
        {
            let status = Command::new("systemd-run")
                .args([
                    "--user",
                    "--collect",
                    "--quiet",
                    "--service-type=exec",
                    "--",
                ])
                .arg(cmd.get_program())
                .args(cmd.get_args())
                .status()?;
            if !status.success() {
                return Err(io::Error::other(
                    "Could not start editor. Check the user journal.",
                ));
            }
        } else {
            cmd.process_group(0).spawn()?;
        }
        Ok(())
    }

    pub fn build(&self, config: &Path, file: &Path, generate: bool) -> io::Result<()> {
        let mut cmd = self.command(config, BUILD)?;
        if generate {
            cmd.args(["-ProjectFiles", "-Game", "-Engine"]);
        } else {
            cmd.arg(format!(
                "{}Editor",
                file.file_stem().unwrap().to_string_lossy()
            ))
            .args(["Linux", "Development"]);
        }
        let mut arg = std::ffi::OsString::from("-Project=");
        arg.push(file);
        let status = cmd.arg(arg).status()?;
        if !status.success() {
            return Err(io::Error::other(
                "Build failed. See UnrealBuildTool/Log.txt",
            ));
        }
        Ok(())
    }
}

pub fn arguments(args: &str) -> io::Result<Vec<String>> {
    shlex::split(args).ok_or_else(|| io::Error::other("Check quotation marks in launch arguments"))
}

fn read_registry(base: &Path, mut add: impl FnMut(&Path, &str)) {
    let ini = fs::read_to_string(base.join("Epic/UnrealEngine/Install.ini")).unwrap_or_default();
    let mut section = false;
    for line in ini.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line == "[Installations]";
        }
        if section && let Some((id, path)) = line.split_once('=') {
            let path = Path::new(path.trim().trim_matches('"'));
            if path.is_absolute() {
                add(path, id.trim());
            }
        }
    }
}

fn add_engine(engines: &mut Vec<Engine>, path: &Path, id: &str) {
    let Ok(mut engine) = Engine::read(path) else {
        return;
    };
    let existing = engines.iter_mut().find(|old| old.root == engine.root);
    let is_new = existing.is_none();
    let entry = existing.unwrap_or(&mut engine);
    if !id.is_empty() && !entry.ids.iter().any(|s| s == id) {
        entry.ids.push(id.into());
    }
    if is_new {
        engines.push(engine);
    }
}

pub fn discover(home: &Path, config: &Path, prefs: &Preferences) -> Vec<Engine> {
    let mut engines: Vec<Engine> = vec![];
    let mut add = |path: &Path, id: &str| add_engine(&mut engines, path, id);
    for base in [config.to_owned(), home.join(".config")] {
        read_registry(&base, &mut add);
    }
    for p in &prefs.engines {
        add(p, "");
    }
    for dir in [
        home.join("Engines"),
        home.join("UnrealEngine"),
        PathBuf::from("/opt"),
    ] {
        add(&dir, "");
        if let Ok(entries) = dir.read_dir() {
            for entry in entries.flatten() {
                add(&entry.path(), "");
            }
        }
    }
    if let Some(root) = env::var_os("UE_ROOT") {
        add(Path::new(&root), "");
    }
    if let Some(paths) = env::var_os("PATH") {
        for path in env::split_paths(&paths) {
            add(&path.join("UnrealEditor"), "");
        }
    }
    engines.sort_by_key(|e| {
        (
            std::cmp::Reverse(e.version[2..].parse::<u64>().unwrap_or_default()),
            e.root.clone(),
        )
    });
    engines
}

pub fn resolve<'a>(
    engines: &'a [Engine],
    p: &Project,
    prefs: &Preferences,
) -> io::Result<&'a Engine> {
    if let Some(root) = prefs.overrides.get(&p.file) {
        return engines
            .iter()
            .find(|e| &e.root == root)
            .ok_or_else(|| io::Error::other("Selected engine missing. Choose another engine."));
    }
    let id = normalize(&p.version);
    let choose = |matches: Vec<&'a Engine>| match matches.as_slice() {
        [one] => Ok(*one),
        [] => Err(io::Error::other(format!(
            "No matching engine for {}. Choose an engine.",
            p.name
        ))),
        _ => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Multiple engines match. Choose one for this project.",
        )),
    };
    if id.is_empty() {
        if let Some(engine) = engines.iter().find(|e| p.file.starts_with(&e.root)) {
            return Ok(engine);
        }
        return choose(engines.iter().collect());
    }
    let registered: Vec<_> = engines
        .iter()
        .filter(|e| e.ids.iter().any(|v| normalize(v) == id))
        .collect();
    if !registered.is_empty() {
        return choose(registered);
    }
    choose(engines.iter().filter(|e| e.version == id).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_and_selection() {
        let home = env::temp_dir().join(format!("kiln-engines-{}", std::process::id()));
        fs::create_dir(&home).unwrap();
        let config = home.join(".config");
        let dir = config.join("Epic/UnrealEngine");
        fs::create_dir_all(&dir).unwrap();
        let source = home.join("Custom UE");
        let binary = home.join("Engines/UE_5.9");
        for root in [&source, &binary] {
            fs::create_dir_all(root.join("Engine/Build")).unwrap();
            fs::create_dir_all(root.join(EDITOR).parent().unwrap()).unwrap();
            fs::write(
                root.join("Engine/Build/Build.version"),
                r#"{"MajorVersion":5,"MinorVersion":9}"#,
            )
            .unwrap();
            fs::write(root.join(EDITOR), "").unwrap();
            fs::set_permissions(root.join(EDITOR), fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::write(binary.join("Engine/Build/InstalledBuild.txt"), "UE_5.9").unwrap();
        fs::write(
            dir.join("Install.ini"),
            format!(
                "[Installations]\n{{ABCD-0123}}={}\nUE_5.9={}\n[Other]\n5.6={}\n",
                source.display(),
                binary.display(),
                source.display()
            ),
        )
        .unwrap();
        let mut prefs = Preferences::default();
        let mut all = discover(&home, &config, &prefs);
        all.retain(|e| e.root.starts_with(&home));
        assert_eq!(all.len(), 2);
        let file = home.join("Game.uproject");
        fs::write(&file, r#"{"FileVersion":3,"EngineAssociation":"5.9"}"#).unwrap();
        let mut project = crate::projects::read(&file).unwrap();
        assert_eq!(resolve(&all, &project, &prefs).unwrap().root, binary);
        project.version = "abcd-0123".into();
        assert_eq!(resolve(&all, &project, &prefs).unwrap().root, source);
        project.version = "5.6".into();
        assert!(resolve(&all, &project, &prefs).is_err());
        project.version.clear();
        assert_eq!(
            resolve(&all, &project, &prefs).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        project.version = "5.9".into();
        for engine in &mut all {
            engine.ids.clear();
        }
        assert_eq!(
            resolve(&all, &project, &prefs).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        prefs.overrides.insert(file.clone(), source.clone());
        assert_eq!(resolve(&all, &project, &prefs).unwrap().root, source);
        assert_eq!(Engine::read(&binary.join(EDITOR)).unwrap().root, binary);
        fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn launch_arguments_preserve_spaces() {
        assert_eq!(
            arguments(r#"-game -Log="a b.log""#).unwrap(),
            ["-game", "-Log=a b.log"]
        );
        assert!(arguments("-log='").is_err());
    }
}
