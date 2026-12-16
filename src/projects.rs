use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub engines: Vec<PathBuf>,
    pub roots: Option<Vec<PathBuf>>,
    pub overrides: BTreeMap<PathBuf, PathBuf>,
    pub arguments: BTreeMap<PathBuf, String>,
    pub favorites: Vec<PathBuf>,
    pub imported: Vec<PathBuf>,
    pub list: bool,
    pub alphabetical: bool,
}

#[derive(Debug, Serialize)]
pub struct Project {
    pub file: PathBuf,
    pub name: String,
    pub version: String,
    pub cpp: bool,
    pub last: SystemTime,
}

pub fn read(file: &Path) -> io::Result<Project> {
    if file.extension().is_none_or(|ext| ext != "uproject") || !file.is_file() {
        return Err(io::Error::other("Choose a .uproject file"));
    }
    let bytes = fs::read(file)?;
    let data: Value =
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))?;
    if !data["FileVersion"].is_number() {
        return Err(io::Error::other("Invalid Unreal project"));
    }
    let name = file.file_stem().unwrap().to_string_lossy().into_owned();
    let dir = file.parent().unwrap();
    let last = dir
        .join(format!("Saved/Logs/{name}.log"))
        .metadata()
        .or_else(|_| file.metadata())?
        .modified()?;
    Ok(Project {
        file: file.into(),
        name,
        version: data["EngineAssociation"]
            .as_str()
            .unwrap_or_default()
            .trim_start_matches("UE_")
            .into(),
        cpp: data["Modules"].as_array().is_some_and(|m| !m.is_empty())
            || dir.join("Source").is_dir(),
        last,
    })
}

fn discover(root: &Path, files: &mut Vec<PathBuf>, watches: &mut Vec<PathBuf>) {
    watches.push(root.into());
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    let mut dirs = Vec::new();
    let count = files.len();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with('.')
                && !matches!(
                    name.as_ref(),
                    "target"
                        | "node_modules"
                        | "Binaries"
                        | "Intermediate"
                        | "Saved"
                        | "DerivedDataCache"
                )
            {
                dirs.push(path);
            }
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "uproject") {
            files.push(path)
        }
    }
    if count != files.len() && root.join("Saved").is_dir() {
        watches.push(root.join("Saved"));
    }
    if count == files.len() {
        for dir in dirs {
            discover(&dir, files, watches)
        }
    }
}

impl Preferences {
    pub fn add(&mut self, kind: &str, path: &Path) -> io::Result<()> {
        let (list, path) = match kind {
            "engine" => (&mut self.engines, crate::engine::Engine::read(path)?.root),
            "folder" if path.is_dir() => (self.roots.as_mut().unwrap(), path.to_owned()),
            "project" if path.is_file() => {
                read(path)?;
                (&mut self.imported, path.to_owned())
            }
            _ => return Err(io::Error::other("Choose an existing file or directory")),
        };
        if !list.contains(&path) {
            list.push(path);
        }
        Ok(())
    }

    pub fn load(config: &Path, home: &Path) -> io::Result<(Self, Option<String>)> {
        let file = config.join("settings.json");
        let mut warning = None;
        let mut prefs: Self = match fs::read(&file) {
            Ok(data) => match serde_json::from_slice(&data) {
                Ok(p) => p,
                Err(_) => {
                    let backup = config.join(format!(
                        "settings-{}.broken",
                        SystemTime::now()
                            .duration_since(SystemTime::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_nanos()
                    ));
                    fs::rename(file, &backup)?;
                    warning = Some(format!(
                        "Settings unreadable. Backup at {}",
                        backup.display()
                    ));
                    Self::default()
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e),
        };
        prefs.roots.get_or_insert_with(|| {
            let mut dirs = vec![home.join("Projects")];
            for p in [
                home.join("Unreal Projects"),
                home.join("Documents/Unreal Projects"),
            ] {
                if p.is_dir() {
                    dirs.push(p);
                }
            }
            dirs
        });
        Ok((prefs, warning))
    }
    pub fn roots(&self) -> &[PathBuf] {
        self.roots.as_deref().unwrap_or_default()
    }
    pub fn save(&self, config: &Path) -> io::Result<()> {
        fs::create_dir_all(config)?;
        let tmp = config.join(format!("settings-{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, config.join("settings.json"))
    }
    pub fn scan(&self, dirs: &mut Vec<PathBuf>) -> (Vec<Project>, usize) {
        let mut files = self.imported.clone();
        for root in self.roots() {
            discover(root, &mut files, dirs);
        }
        for file in &self.imported {
            if let Some(dir) = file.parent() {
                dirs.push(dir.into());
            }
        }
        files.sort();
        files.dedup();
        let total = files.len();
        let items: Vec<_> = files.iter().filter_map(|f| read(f).ok()).collect();
        let skipped = total - items.len();
        (items, skipped)
    }
}
fn copy_config(template: &Path, dir: &Path) -> io::Result<()> {
    fs::create_dir(dir.join("Content"))?;
    fs::create_dir(dir.join("Config"))?;
    for ini in [
        "DefaultGame.ini",
        "DefaultEngine.ini",
        "DefaultEditor.ini",
        "DefaultInput.ini",
    ] {
        let rel = Path::new("Config").join(ini);
        fs::write(dir.join(&rel), fs::read(template.join(rel))?)?;
    }
    Ok(())
}

fn copy_cpp(template: &Path, dir: &Path, name: &str) -> io::Result<()> {
    fs::create_dir_all(dir.join("Source").join(name))?;
    for src in [
        "TP_Blank.Target.cs",
        "TP_BlankEditor.Target.cs",
        "TP_Blank/TP_Blank.Build.cs",
        "TP_Blank/TP_Blank.cpp",
        "TP_Blank/TP_Blank.h",
    ] {
        let text = fs::read_to_string(template.join("Source").join(src))?;
        fs::write(
            dir.join("Source").join(src.replace("TP_Blank", name)),
            text.replace("TP_Blank", name),
        )?;
    }
    Ok(())
}

fn template_descriptor(
    template: &Path,
    base: &str,
    version: &str,
    name: &str,
    cpp: bool,
) -> io::Result<Value> {
    let mut desc: Value = serde_json::from_str(&fs::read_to_string(
        template.join(format!("{base}.uproject")),
    )?)?;
    if !desc["FileVersion"].is_number() || (cpp && !desc["Modules"][0]["Name"].is_string()) {
        return Err(io::Error::other(format!("Invalid {base} template")));
    }
    desc["EngineAssociation"] = version.into();
    if cpp {
        desc["Modules"][0]["Name"] = name.into();
    }
    Ok(desc)
}

pub fn create(
    root: &Path,
    engine: &Path,
    version: &str,
    name: &str,
    cpp: bool,
) -> io::Result<PathBuf> {
    if !name.starts_with(|c: char| c.is_ascii_alphabetic())
        || name.len() > 20
        || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return Err(io::Error::other(
            "Use 1–20 letters, digits or underscores. Start with a letter.",
        ));
    }
    let base = if cpp { "TP_Blank" } else { "TP_BlankBP" };
    let template = engine.join("Templates").join(base);
    let dir = root.join(name);
    let file = dir.join(format!("{name}.uproject"));
    let desc = template_descriptor(&template, base, version, name, cpp)?;
    fs::create_dir_all(root)?;
    fs::create_dir(&dir)?;
    let result = (|| {
        copy_config(&template, &dir)?;
        if cpp {
            copy_cpp(&template, &dir, name)?;
        }
        fs::write(&file, serde_json::to_vec_pretty(&desc)?)?;
        Ok(file)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&dir);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_template_is_rejected_before_creation() {
        let root = std::env::temp_dir().join(format!("kiln-template-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let template = root.join("Templates/TP_Blank");
        fs::create_dir_all(&template).unwrap();
        fs::write(
            template.join("TP_Blank.uproject"),
            r#"{"FileVersion":3,"Modules":[]}"#,
        )
        .unwrap();
        assert!(create(&root, &root, "5.9", "Orbit", true).is_err());
        assert!(!root.join("Orbit").exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn discover_projects() {
        let root = std::env::temp_dir().join(format!("kiln-scan-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let dir = root.join("Games/Island");
        fs::create_dir_all(dir.join("Saved")).unwrap();
        let file = dir.join("Island.uproject");
        fs::write(&file, r#"{"FileVersion":3,"EngineAssociation":"5.9"}"#).unwrap();
        fs::write(dir.join("Saved/Backup.uproject"), "{}").unwrap();
        let mut files = vec![];
        discover(&root, &mut files, &mut vec![]);
        assert_eq!(files, std::slice::from_ref(&file));
        assert_eq!(read(&file).unwrap().version, "5.9");
        fs::write(&file, "broken").unwrap();
        assert!(read(&file).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore = "requires Epic's installed Linux templates"]
    fn project_roundtrip() {
        let home = std::env::home_dir().unwrap();
        let install = home.join("Engines/Unreal");
        let version = crate::engine::Engine::read(&install).unwrap().version;
        let root = std::env::temp_dir().join(format!("kiln-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        for (name, cpp) in [("Island", false), ("Sun", true)] {
            let f = create(&root, &install, &version, name, cpp).unwrap();
            assert!(create(&root, &install, &version, name, cpp).is_err());
            let project = read(&f).unwrap();
            assert_eq!(project.cpp, cpp);
            assert_eq!(project.version, version);
        }
        assert!(create(&root, &install, &version, "../Escape", false).is_err());
        let mut files = vec![];
        discover(&root, &mut files, &mut vec![]);
        assert_eq!(files.len(), 2);
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;
    #[test]
    fn settings_roundtrip_and_recovery() {
        let root = std::env::temp_dir().join(format!("kiln-prefs-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("settings.json");
        fs::write(&path, r#"{"favorites":["/game.uproject"],"list":true}"#).unwrap();
        let (mut p, w) = Preferences::load(&root, &root).unwrap();
        assert!(w.is_none() && p.list);
        p.arguments.insert("/game.uproject".into(), "-game".into());
        p.save(&root).unwrap();
        let (p, _) = Preferences::load(&root, &root).unwrap();
        assert_eq!(p.arguments[&p.favorites[0]], "-game");
        fs::write(path, "bad").unwrap();
        let (_, w) = Preferences::load(&root, &root).unwrap();
        assert!(w.is_some());
        assert_eq!(
            fs::read_to_string(root.read_dir().unwrap().next().unwrap().unwrap().path()).unwrap(),
            "bad"
        );
        fs::remove_dir_all(root).unwrap();
    }
}
