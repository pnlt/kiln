use crate::{
    Kiln, ProjectRow,
    engine::{self, Engine},
    projects::{Preferences, Project},
};
use notify::{EventKind, RecursiveMode, Watcher};
use slint::{ComponentHandle, Image, Model, ModelRc, SharedPixelBuffer, VecModel};
use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc,
    time::Duration,
};

pub struct Library {
    pub home: PathBuf,
    pub config: PathBuf,
    pub prefs: Preferences,
    pub engines: Vec<Engine>,
    pub projects: Vec<Project>,
    pub visible: Vec<usize>,
    rows: Rc<VecModel<ProjectRow>>,
    images: HashMap<PathBuf, Image>,
    loader: mpsc::Sender<Vec<PathBuf>>,
    generation: usize,
    watcher: Option<notify::RecommendedWatcher>,
}

fn watch(dirs: Vec<PathBuf>, signal: slint::Weak<Kiln>) -> Option<notify::RecommendedWatcher> {
    let mut dirty = false;
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let Ok(event) = event else { return };
        if matches!(event.kind, EventKind::Access(_)) {
            return;
        }
        if !matches!(
            event.kind,
            EventKind::Remove(_) | EventKind::Modify(notify::event::ModifyKind::Name(_))
        ) && !event
            .paths
            .iter()
            .any(|p| p.extension().is_some_and(|s| s == "uproject" || s == "png") || p.is_dir())
        {
            return;
        }
        if dirty {
            return;
        }
        dirty = true;
        let _ = signal.upgrade_in_event_loop(|ui| {
            slint::Timer::single_shot(Duration::from_millis(200), move || {
                ui.invoke_action("watch".into())
            })
        });
    })
    .ok()?;
    for dir in dirs.into_iter().collect::<HashSet<_>>() {
        let _ = watcher.watch(&dir, RecursiveMode::NonRecursive);
    }
    Some(watcher)
}

fn preview(file: &Path) -> Option<SharedPixelBuffer<slint::Rgb8Pixel>> {
    let custom = file.with_extension("png");
    let auto = !custom.is_file();
    let path = if auto {
        file.parent()?.join("Saved/AutoScreenshot.png")
    } else {
        custom
    };
    let mut reader = image::ImageReader::open(path).ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(96 * 1024 * 1024);
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    let image = if image.width() > 512 || image.height() > 288 {
        image.thumbnail(512, 288)
    } else {
        image
    }
    .into_rgb8();
    if auto
        && image.as_raw().iter().map(|&b| u64::from(b)).sum::<u64>()
            <= image.as_raw().len() as u64 * 5
    {
        return None;
    }
    Some(SharedPixelBuffer::clone_from_slice(
        image.as_raw(),
        image.width(),
        image.height(),
    ))
}

fn thumbnails(weak: slint::Weak<Kiln>) -> mpsc::Sender<Vec<PathBuf>> {
    let (tx, rx) = mpsc::channel::<Vec<PathBuf>>();
    std::thread::spawn(move || {
        let mut pending = vec![];
        loop {
            if pending.is_empty() {
                let Ok(batch) = rx.recv() else { break };
                pending = batch;
            }
            for newer in rx.try_iter() {
                pending = newer;
            }
            let Some(file) = pending.pop() else { continue };
            let pixels = preview(&file);
            if weak
                .upgrade_in_event_loop(move |ui| {
                    ui.invoke_loaded(
                        file.to_string_lossy().as_ref().into(),
                        pixels.map(Image::from_rgb8).unwrap_or_default(),
                    );
                })
                .is_err()
            {
                break;
            }
        }
    });
    tx
}

pub fn matches(name: &str, query: &str) -> bool {
    let name = name.to_lowercase();
    let mut chars = name.chars();
    query.chars().all(|q| chars.any(|c| c == q))
}

impl Library {
    pub fn new(
        home: PathBuf,
        config: PathBuf,
        prefs: Preferences,
        engines: Vec<Engine>,
        ui: &Kiln,
    ) -> Self {
        let rows = Rc::new(VecModel::default());
        ui.set_rows(ModelRc::from(rows.clone()));
        let loader = thumbnails(ui.as_weak());
        Self {
            home,
            config,
            prefs,
            engines,
            rows,
            loader,
            images: HashMap::new(),
            projects: vec![],
            visible: vec![],
            generation: 0,
            watcher: None,
        }
    }

    pub fn selected(&self, ui: &Kiln) -> Option<&Project> {
        self.visible
            .get(ui.get_current() as usize)
            .map(|&i| &self.projects[i])
    }
    pub fn save(&self) -> io::Result<()> {
        self.prefs.save(&self.config)
    }
    pub fn short(&self, path: &Path) -> String {
        match path.strip_prefix(&self.home) {
            Ok(rel) => format!("~/{}", rel.display()),
            Err(_) => path.display().to_string(),
        }
    }
    pub fn configure(&self, ui: &Kiln) {
        ui.set_engines(
            self.engines
                .iter()
                .map(|e| crate::Entry {
                    label: format!(
                        "UE {}   ·   {}",
                        e.version,
                        if e.source { "Source" } else { "Installed" }
                    )
                    .into(),
                    path: self.short(&e.root).into(),
                    manual: self.prefs.engines.contains(&e.root),
                })
                .collect::<Vec<_>>()
                .as_slice()
                .into(),
        );
        ui.set_folders(
            self.prefs
                .roots()
                .iter()
                .map(|path| crate::Entry {
                    label: path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .as_ref()
                        .into(),
                    path: self.short(path).into(),
                    manual: true,
                })
                .collect::<Vec<_>>()
                .as_slice()
                .into(),
        );
        let mut options: Vec<slint::SharedString> = ui
            .get_engines()
            .iter()
            .map(|e| format!("{}   ·   {}", e.label, e.path).into())
            .collect();
        ui.set_installations(options.as_slice().into());
        options.insert(0, "Automatic matching".into());
        ui.set_launch_options(options.as_slice().into());
        ui.set_locations(
            ui.get_folders()
                .iter()
                .map(|entry| entry.path)
                .collect::<Vec<_>>()
                .as_slice()
                .into(),
        );
        ui.set_chosen(0);
        ui.set_location(0);
    }

    pub fn scan(&mut self, ui: &Kiln) {
        self.generation += 1;
        let ticket = self.generation;
        let prefs = self.prefs.clone();
        let weak = ui.as_weak();
        ui.set_scanning(true);
        std::thread::spawn(move || {
            let mut dirs = vec![];
            let (projects, skipped) = prefs.scan(&mut dirs);
            let watcher = watch(dirs, weak.clone());
            let _ = weak.upgrade_in_event_loop(move |ui| {
                crate::APP.with_borrow_mut(|state| {
                    let Some(app) = state.as_mut() else { return };
                    if ticket != app.generation {
                        return;
                    }
                    let selected = app.selected(&ui).map(|p| p.file.clone());
                    app.projects = projects;
                    app.watcher = watcher;
                    app.images.clear();
                    ui.set_scanning(false);
                    ui.set_skipped(skipped as i32);
                    app.display(&ui);
                    app.restore_selection(&ui, selected);
                });
            });
        });
    }

    fn restore_selection(&self, ui: &Kiln, selected: Option<PathBuf>) {
        if !ui.get_pending().is_empty() {
            self.select(ui, Path::new(ui.get_pending().as_str()));
            ui.set_pending("".into());
        } else if let Some(path) = selected {
            if ui.get_panel() == "launch" && !self.projects.iter().any(|p| p.file == path) {
                ui.set_panel("".into());
                ui.set_error("Project moved or removed".into());
            } else {
                self.select(ui, &path);
            }
        }
    }

    fn select(&self, ui: &Kiln, path: &Path) {
        if let Some(i) = self
            .visible
            .iter()
            .position(|&i| self.projects[i].file == path)
            && i as i32 != ui.get_current()
        {
            ui.invoke_select_row(i as i32);
        }
    }

    pub fn display(&mut self, ui: &Kiln) {
        let query = ui.get_query().to_lowercase();
        self.visible.clear();
        let mut stars = 0;
        for (i, p) in self.projects.iter().enumerate() {
            let favorite = self.prefs.favorites.contains(&p.file);
            stars += i32::from(favorite);
            if (!ui.get_favorites() || favorite) && matches(&p.name, &query) {
                self.visible.push(i);
            }
        }
        if ui.get_alphabetical() {
            self.visible
                .sort_by_cached_key(|&i| self.projects[i].name.to_lowercase());
        } else {
            self.visible
                .sort_by_key(|&i| std::cmp::Reverse(self.projects[i].last));
        }
        if !query.is_empty() {
            self.visible
                .sort_by_key(|&i| !self.projects[i].name.to_lowercase().starts_with(&query));
        }
        let rows = self
            .visible
            .iter()
            .map(|&i| {
                let p = &self.projects[i];
                let engine = engine::resolve(&self.engines, p, &self.prefs);
                let version = match &engine {
                    Ok(e) => format!("UE {}", e.version),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => "Choose engine".into(),
                    Err(_) if self.prefs.overrides.contains_key(&p.file) => {
                        "Selected engine missing".into()
                    }
                    Err(_) if p.version.len() <= 6 && !p.version.is_empty() => {
                        format!("UE {} unavailable", p.version)
                    }
                    Err(_) => "Choose engine".into(),
                };
                ProjectRow {
                    name: p.name.as_str().into(),
                    detail: format!(
                        "{version}   ·   {}",
                        if p.cpp { "C++" } else { "Blueprint" }
                    )
                    .into(),
                    path: self.short(p.file.parent().unwrap()).into(),
                    favorite: self.prefs.favorites.contains(&p.file),
                    preview: self.images.get(&p.file).cloned().unwrap_or_default(),
                    missing: engine.is_err(),
                    imported: self.prefs.imported.contains(&p.file),
                }
            })
            .collect::<Vec<_>>();
        ui.set_total(self.projects.len() as i32);
        ui.set_stars(stars);
        ui.set_current(ui.get_current().min(rows.len().saturating_sub(1) as i32));
        self.rows.set_vec(rows);
        self.request_images(ui);
    }
    pub fn request_images(&mut self, ui: &Kiln) {
        let start = ui.get_first().max(0) as usize;
        let take = ui.get_capacity().max(1) as usize;
        let range = start.min(self.visible.len())..(start + take).min(self.visible.len());
        let files: Vec<_> = self.visible[range]
            .iter()
            .map(|&i| self.projects[i].file.clone())
            .collect();
        if self.images.len() > 64.max(take * 2) {
            self.images.retain(|file, _| files.contains(file));
            for (i, &index) in self.visible.iter().enumerate() {
                if !self.images.contains_key(&self.projects[index].file)
                    && let Some(mut row) = self.rows.row_data(i)
                    && row.preview.size().width > 0
                {
                    row.preview = Image::default();
                    self.rows.set_row_data(i, row);
                }
            }
        }
        let _ = self.loader.send(
            files
                .into_iter()
                .rev()
                .filter(|f| !self.images.contains_key(f))
                .collect(),
        );
    }
    pub fn loaded(&mut self, path: &Path, image: Image) {
        if let Some(i) = self
            .visible
            .iter()
            .position(|&i| self.projects[i].file == path)
            && let Some(mut row) = self.rows.row_data(i)
        {
            self.images.insert(path.into(), image.clone());
            row.preview = image;
            self.rows.set_row_data(i, row);
        }
    }
}
