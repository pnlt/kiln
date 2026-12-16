mod cli;
mod engine;
mod library;
mod projects;
use engine::Engine;
use library::Library;
use projects::Preferences;
use slint::ComponentHandle;
use std::{
    cell::RefCell,
    env, io,
    path::{Path, PathBuf},
    process::Command,
};
slint::include_modules!();

thread_local! {
 static APP:RefCell<Option<Library>> = const {RefCell::new(None)};
}

fn open(
    ui: &Kiln,
    engine: &Engine,
    config: &Path,
    file: Option<&Path>,
    args: &str,
) -> io::Result<()> {
    engine.launch(config, file, args)?;
    ui.hide().map_err(io::Error::other)
}

fn build(ui: &Kiln, engine: Engine, config: PathBuf, file: PathBuf, action: &str) {
    let launch = action == "create";
    let generate = action == "generate";
    ui.set_busy(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = engine.build(&config, &file, generate);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.set_busy(false);
            match result {
                Ok(()) if launch => {
                    if let Err(e) = open(&ui, &engine, &config, Some(&file), "") {
                        ui.set_error(e.to_string().into())
                    }
                }
                Ok(()) => ui.set_notice(
                    if generate {
                        "Project files generated"
                    } else {
                        "Build succeeded"
                    }
                    .into(),
                ),
                Err(e) => ui.set_error(e.to_string().into()),
            }
        });
    });
}

impl Library {
    fn add_path(&mut self, ui: &Kiln, kind: &str, path: &Path) -> io::Result<()> {
        let path = path.canonicalize()?;
        self.prefs.add(kind, &path)?;
        if kind == "project" {
            ui.set_favorites(false);
            ui.set_query("".into());
            ui.set_panel("".into());
            ui.set_pending(path.to_string_lossy().as_ref().into());
        }
        self.save()?;
        self.reload(ui);
        Ok(())
    }
    fn reload(&mut self, ui: &Kiln) {
        self.engines = engine::discover(&self.home, self.config.parent().unwrap(), &self.prefs);
        self.configure(ui);
        self.scan(ui);
    }

    fn engine(&self, index: i32) -> io::Result<&Engine> {
        self.engines
            .get(index as usize)
            .ok_or_else(|| io::Error::other("Add an Unreal Engine installation first"))
    }

    fn action(&mut self, ui: &Kiln, action: &str) -> io::Result<()> {
        if action == "watch" {
            self.scan(ui);
            return Ok(());
        }
        ui.set_error("".into());
        ui.set_notice("".into());
        match action {
            "refresh" => {
                if self.prefs.list != ui.get_list_mode()
                    || self.prefs.alphabetical != ui.get_alphabetical()
                {
                    self.prefs.list = ui.get_list_mode();
                    self.prefs.alphabetical = ui.get_alphabetical();
                    self.save()?;
                }
            }
            "rescan" => {
                self.reload(ui);
                return Ok(());
            }

            "browse" | "add" => return self.add_entry(ui, action),
            "remove" => return self.remove_entry(ui),
            "editor" => return open(ui, self.engine(ui.get_entry())?, &self.config, None, ""),
            "create" => return self.create_project(ui),
            _ => return self.project_action(ui, action),
        }
        self.display(ui);
        Ok(())
    }

    fn add_entry(&mut self, ui: &Kiln, action: &str) -> io::Result<()> {
        let kind = ui.get_kind();
        let path = if action == "browse" {
            let mut cmd = Command::new("zenity");
            cmd.arg("--file-selection");
            if kind == "project" {
                cmd.args([
                    "--title=Import Unreal project",
                    "--file-filter=Unreal projects | *.uproject",
                ]);
            } else {
                cmd.args(["--directory", "--title=Choose folder"]);
            }
            let out = cmd
                .output()
                .map_err(|_| io::Error::other("Enter a path below or install Zenity to browse"))?;
            if out.status.code() == Some(1) {
                return Ok(());
            }
            if !out.status.success() {
                return Err(io::Error::other(
                    "File chooser failed. Enter the path manually.",
                ));
            }
            PathBuf::from(
                String::from_utf8(out.stdout)
                    .map_err(io::Error::other)?
                    .trim_end_matches('\n'),
            )
        } else {
            let path = ui.get_input_path();
            if path.is_empty() {
                return Err(io::Error::other("Enter a path first"));
            }
            if let Some(rel) = path.strip_prefix("~/") {
                self.home.join(rel)
            } else {
                PathBuf::from(path.as_str())
            }
        };
        self.add_path(ui, &kind, &path)?;
        ui.set_input_path("".into());
        Ok(())
    }

    fn remove_entry(&mut self, ui: &Kiln) -> io::Result<()> {
        let index = ui.get_entry() as usize;
        if ui.get_kind() == "folder" {
            if let Some(roots) = &mut self.prefs.roots
                && index < roots.len()
            {
                roots.remove(index);
            }
        } else {
            let root = self.engine(ui.get_entry())?.root.clone();
            self.prefs.engines.retain(|p| p != &root);
        }
        self.save()?;
        self.reload(ui);
        Ok(())
    }

    fn create_project(&mut self, ui: &Kiln) -> io::Result<()> {
        let e = self.engine(ui.get_chosen())?.clone();
        let root = self
            .prefs
            .roots()
            .get(ui.get_location() as usize)
            .ok_or_else(|| io::Error::other("Add a project folder first"))?;
        let file = projects::create(
            root,
            &e.root,
            e.association(),
            &ui.get_project_name(),
            ui.get_cpp(),
        )?;
        ui.set_panel("".into());
        ui.set_project_name("".into());
        if self.engines.len() > 1 {
            self.prefs.overrides.insert(file.clone(), e.root.clone());
            self.save()?;
        }
        if ui.get_cpp() {
            build(ui, e, self.config.clone(), file, "create");
            self.scan(ui);
        } else {
            open(ui, &e, &self.config, Some(&file), "")?;
        }
        Ok(())
    }

    fn project_action(&mut self, ui: &Kiln, action: &str) -> io::Result<()> {
        let Some(p) = self.selected(ui) else {
            return Ok(());
        };
        let file = p.file.clone();
        let args = self.prefs.arguments.get(&file).cloned().unwrap_or_default();
        match action {
            "star" => {
                if self.prefs.favorites.contains(&file) {
                    self.prefs.favorites.retain(|f| f != &file);
                } else {
                    self.prefs.favorites.push(file);
                }
                self.save()?;
            }
            "forget" => {
                self.prefs.imported.retain(|f| f != &file);
                self.save()?;
                self.scan(ui);
                return Ok(());
            }
            "options" => {
                ui.set_arguments(args.into());
                ui.set_chosen(
                    self.engines
                        .iter()
                        .position(|e| Some(&e.root) == self.prefs.overrides.get(&file))
                        .map_or(-1, |i| i as i32),
                );
                ui.set_panel("launch".into());
                return Ok(());
            }
            "apply" => self.apply_options(ui, file)?,
            "open" | "game" | "build" | "generate" => {
                return self.run_project(ui, action, file, args);
            }
            _ => open_tool(action, p)?,
        }
        self.display(ui);
        Ok(())
    }

    fn apply_options(&mut self, ui: &Kiln, file: PathBuf) -> io::Result<()> {
        let args = ui.get_arguments().to_string();
        engine::arguments(&args)?;
        if ui.get_chosen() < 0 {
            self.prefs.overrides.remove(&file);
        } else {
            let path = self.engine(ui.get_chosen())?.root.clone();
            self.prefs.overrides.insert(file.clone(), path);
        }
        if args.is_empty() {
            self.prefs.arguments.remove(&file);
        } else {
            self.prefs.arguments.insert(file, args);
        }
        self.save()?;
        ui.set_panel("".into());
        Ok(())
    }

    fn run_project(
        &mut self,
        ui: &Kiln,
        action: &str,
        file: PathBuf,
        args: String,
    ) -> io::Result<()> {
        let actual = projects::read(&file)?;
        let e = match engine::resolve(&self.engines, &actual, &self.prefs) {
            Ok(e) => e,
            Err(error) => {
                if self.engines.is_empty() {
                    ui.invoke_manage("engine".into());
                } else {
                    self.action(ui, "options")?;
                }
                return Err(error);
            }
        };
        if matches!(action, "build" | "generate") {
            build(ui, e.clone(), self.config.clone(), file, action);
            return Ok(());
        }
        let flags = if action == "game" {
            format!("-game {args}")
        } else {
            args
        };
        open(ui, e, &self.config, Some(&file), &flags)
    }
}

fn open_tool(action: &str, p: &projects::Project) -> io::Result<()> {
    let dir = p.file.parent().unwrap();
    match action {
        "folder" | "log" => {
            let target = if action == "log" {
                dir.join(format!("Saved/Logs/{}.log", p.name))
            } else {
                dir.to_owned()
            };
            if !target.exists() {
                return Err(io::Error::other("No log available for this project"));
            }
            Command::new("xdg-open").arg(target).spawn()?;
        }
        "ide" => {
            let ide = env::var_os("KILN_IDE")
                .or_else(|| {
                    ["rider", "code", "codium", "zed"]
                        .into_iter()
                        .find(|s| engine::on_path(s))
                        .map(Into::into)
                })
                .ok_or_else(|| io::Error::other("Set KILN_IDE to your IDE executable"))?;
            Command::new(&ide)
                .arg(if ide.to_string_lossy().contains("rider") {
                    &p.file
                } else {
                    dir
                })
                .spawn()?;
        }
        "terminal" => {
            let terminal = env::var_os("TERMINAL")
                .or_else(|| {
                    [
                        "xdg-terminal-exec",
                        "ghostty",
                        "kitty",
                        "konsole",
                        "gnome-terminal",
                        "xterm",
                    ]
                    .into_iter()
                    .find(|s| engine::on_path(s))
                    .map(Into::into)
                })
                .ok_or_else(|| io::Error::other("Set TERMINAL to your terminal executable"))?;
            Command::new(terminal).current_dir(dir).spawn()?;
        }
        _ => return Err(io::Error::other("Unknown action")),
    }
    Ok(())
}

fn import(paths: &[String], prefs: &mut Preferences, config: &Path) -> io::Result<String> {
    let mut pending = String::new();
    for value in paths {
        let path = Path::new(value).canonicalize()?;
        if path.is_dir() {
            prefs.add("folder", &path)?;
        } else {
            prefs.add("project", &path)?;
            pending = path.to_string_lossy().into_owned();
        }
    }
    if !paths.is_empty() {
        prefs.save(config)?;
    }
    Ok(pending)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = env::home_dir().ok_or(io::Error::other("No home directory"))?;
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    let config = base.join("kiln");
    let (mut prefs, warning) = Preferences::load(&config, &home)?;
    let engines = engine::discover(&home, &base, &prefs);
    let args: Vec<_> = env::args().skip(1).collect();
    let mut pending = String::new();
    if args.first().is_some_and(|s| s == "import") {
        pending = import(&args[1..], &mut prefs, &config)?;
    } else if !args.is_empty() {
        if let Some(msg) = warning {
            eprintln!("{msg}");
        }
        cli::run(&args, &config, &prefs, &engines)?;
        return Ok(());
    }
    let ui = Kiln::new()?;
    slint::set_xdg_app_id("kiln")?;
    ui.set_pending(pending.into());
    ui.set_list_mode(prefs.list);
    ui.set_alphabetical(prefs.alphabetical);
    if let Some(msg) = warning {
        ui.set_error(msg.into());
    }
    let mut library = Library::new(home, config, prefs, engines, &ui);
    library.configure(&ui);
    library.scan(&ui);
    APP.set(Some(library));
    let weak = ui.as_weak();
    ui.on_dismiss(|| {
        let _ = slint::quit_event_loop();
    });
    ui.on_action(move |action| {
        let ui = weak.unwrap();
        APP.with_borrow_mut(|app| {
            if let Err(e) = app.as_mut().unwrap().action(&ui, &action) {
                ui.set_error(e.to_string().into());
            }
        });
    });
    let weak = ui.as_weak();
    ui.on_viewport(move || {
        APP.with_borrow_mut(|app| app.as_mut().unwrap().request_images(&weak.unwrap()))
    });
    ui.on_loaded(|path, image| {
        APP.with_borrow_mut(|app| {
            app.as_mut()
                .unwrap()
                .loaded(Path::new(path.as_str()), image)
        })
    });
    ui.run()?;
    APP.set(None);
    Ok(())
}
