//! The launcher window.
use crate::config::{Account, Config};
use crate::game::{self, Manifest};
use crate::net::Progress;
use crate::{auth, open};
use anyhow::{Context, Result, anyhow};
use eframe::egui::{
    self, Align, Align2, Button, Color32, ComboBox, CornerRadius, FontFamily, FontId, Layout, Margin, Mesh, Painter,
    Pos2, Rect, RichText, Sense, Shape, Stroke, TextEdit, Ui, Vec2, ViewportCommand, pos2, vec2,
};
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const NIGHT: Color32 = Color32::from_rgb(16, 28, 42);
const FIELD: Color32 = Color32::from_rgb(30, 46, 66);
const FIELD_HOVER: Color32 = Color32::from_rgb(42, 62, 87);
const LINE: Color32 = Color32::from_rgb(62, 86, 114);
const MINT: Color32 = Color32::from_rgb(93, 242, 189);
const TEXT: Color32 = Color32::from_rgb(233, 241, 247);
const SOFT: Color32 = Color32::from_rgb(166, 186, 205);
const ERROR: Color32 = Color32::from_rgb(255, 158, 148);
const CARD: f32 = 380.0;

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Home,
    Accounts,
    Settings,
}

enum Event {
    Versions(Result<Manifest>),
    SignedIn(Result<Account>),
    /// The session may have been renewed.
    Session(Account),
    Started(Option<String>),
    Closed(Result<()>),
}

enum Job {
    SignIn(Arc<AtomicBool>),
    Prepare(Arc<Progress>),
    Playing,
}

struct App {
    root: PathBuf,
    config: Config,
    saved: Config,
    manifest: Manifest,
    local: Vec<String>,
    screen: Screen,
    job: Option<Job>,
    message: Option<(String, Color32)>,
    log: Option<PathBuf>,
    verify: bool,
    new_name: String,
    filter: String,
    auto_start: Option<Instant>,
    sender: Sender<Event>,
    events: Receiver<Event>,
}

pub fn run(root: PathBuf) -> Result<()> {
    std::fs::create_dir_all(&root).with_context(|| format!("Klasöre yazılamıyor: {}", root.display()))?;
    // Two windows would overwrite each other's settings. Windows releases the file with the process.
    let _lock = std::fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(root.join("umtlauncher.lock"))
        .context("Launcher zaten açık ya da klasörüne yazılamıyor")?;
    let mut message = None;
    let config = match Config::load(&root) {
        Ok(config) => config,
        Err(error) => {
            // Keep the unreadable file so that no account is lost by the next save.
            std::fs::rename(root.join("umtlauncher.json"), root.join("umtlauncher.json.bozuk"))?;
            message = Some((format!("{error:#}. Yedeği umtlauncher.json.bozuk adıyla saklandı."), ERROR));
            Config::default()
        }
    };
    let icon = Arc::new(icon());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 600.0])
            .with_min_inner_size([460.0, 560.0])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "UMTLAUNCHER",
        options,
        Box::new(|cc| Ok(Box::new(App::new(root, config, message, &cc.egui_ctx)))),
    )
    .map_err(|error| anyhow!("{error}"))
}

impl App {
    fn new(root: PathBuf, config: Config, message: Option<(String, Color32)>, ctx: &egui::Context) -> Self {
        style(ctx);
        let (sender, events) = channel();
        let game = root.join("game");
        let manifest = Manifest::cached(&game).unwrap_or_default();
        let mut app = Self {
            local: game::local_versions(&game, &manifest),
            screen: if config.accounts.is_empty() { Screen::Accounts } else { Screen::Home },
            auto_start: (config.auto_start && !config.accounts.is_empty())
                .then(|| Instant::now() + Duration::from_secs(3)),
            saved: config.clone(),
            root,
            config,
            manifest,
            job: None,
            message,
            log: None,
            verify: false,
            new_name: String::new(),
            filter: String::new(),
            sender,
            events,
        };
        app.background(ctx, move |_| Event::Versions(Manifest::load(&game)));
        app
    }

    fn background(&mut self, ctx: &egui::Context, work: impl FnOnce(&Sender<Event>) -> Event + Send + 'static) {
        let (sender, ctx) = (self.sender.clone(), ctx.clone());
        std::thread::spawn(move || {
            let event = work(&sender);
            let _ = sender.send(event);
            ctx.request_repaint();
        });
    }

    fn fail(&mut self, error: anyhow::Error) {
        self.message = Some((format!("{error:#}"), ERROR));
    }

    fn handle(&mut self, event: Event, ctx: &egui::Context) {
        match event {
            Event::Versions(Ok(manifest)) => {
                self.local = game::local_versions(&self.root.join("game"), &manifest);
                self.manifest = manifest;
            }
            Event::Versions(Err(error)) => self.fail(error),
            Event::SignedIn(result) => {
                self.job = None;
                match result {
                    Ok(account) => self.add_account(account),
                    Err(error) => self.fail(error),
                }
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            Event::Session(account) => {
                if let Some(old) = self.config.accounts.iter_mut().find(|a| a.uuid == account.uuid) {
                    *old = account;
                }
            }
            Event::Started(notice) => {
                self.job = Some(Job::Playing);
                self.verify = false;
                self.message = notice.map(|text| (text, SOFT));
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
            Event::Closed(result) => {
                self.job = None;
                self.local = game::local_versions(&self.root.join("game"), &self.manifest);
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                if let Err(error) = result {
                    self.fail(error);
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
            }
        }
    }

    fn add_account(&mut self, account: Account) {
        self.message = None;
        self.config.put_account(account);
        self.new_name.clear();
        self.screen = Screen::Home;
    }

    fn play(&mut self, ctx: &egui::Context) {
        self.auto_start = None;
        let Some(mut account) = self.config.account().cloned() else {
            self.screen = Screen::Accounts;
            return;
        };
        self.message = None;
        let progress = Arc::new(Progress::default());
        self.job = Some(Job::Prepare(progress.clone()));
        self.log = Some(self.root.join("son-oyun.log"));
        let (root, mut manifest, config, verify) =
            (self.root.clone(), self.manifest.clone(), self.config.clone(), self.verify);
        let repaint = ctx.clone();
        self.background(ctx, move |sender| {
            progress.step("Oturum hazırlanıyor");
            let prepared = auth::access_token(&mut account).and_then(|token| {
                // Saved before the downloads: the old session may no longer work.
                let _ = sender.send(Event::Session(account.clone()));
                repaint.request_repaint();
                if manifest.versions.is_empty() {
                    manifest = Manifest::load(&root.join("game"))?;
                    let _ = sender.send(Event::Versions(Ok(manifest.clone())));
                }
                let request =
                    game::Request { root: &root, manifest: &manifest, config: &config, verify, game_args: &[] };
                game::launch(&request, &account, &token, &progress)
            });
            let mut launch = match prepared {
                Ok(launch) => launch,
                Err(error) => return Event::Closed(Err(error)),
            };
            let _ = sender.send(Event::Started(launch.notice.take()));
            repaint.request_repaint();
            Event::Closed(match launch.child.wait() {
                Ok(status) if status.success() => Ok(()),
                Ok(status) => Err(anyhow!("Oyun beklenmedik şekilde kapandı ({status}).")),
                Err(error) => Err(error.into()),
            })
        });
    }

    fn home(&mut self, ui: &mut Ui) {
        let busy = self.job.is_some();
        ui.add_enabled_ui(!busy, |ui| {
            let label = ui.label("Hesap").id;
            let name = self.config.account().map_or("Hesap ekle", |a| &a.name).to_owned();
            let mut add = false;
            ComboBox::from_id_salt("account")
                .selected_text(RichText::new(name).size(16.0))
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for (index, account) in self.config.accounts.iter().enumerate() {
                        let kind = if account.microsoft.is_some() { "Microsoft" } else { "çevrimdışı" };
                        ui.selectable_value(&mut self.config.selected, index, format!("{} ({kind})", account.name));
                    }
                    add = ui.selectable_label(false, "Hesapları düzenle…").clicked();
                })
                .response
                .labelled_by(label);
            if add {
                self.screen = Screen::Accounts;
            }
            ui.add_space(8.0);
            self.version_picker(ui);
            ui.add_space(8.0);
            ui.checkbox(&mut self.config.performance, "Performans modu (Sodium)")
                .on_hover_text("Fabric ile Sodium, Lithium, FerriteCore, ImmediatelyFast ve Entity Culling kurulur. Kendi mods klasörün değişmez.");
            ui.checkbox(&mut self.config.auto_start, "Açılınca oyunu başlat");
        });
        ui.add_space(10.0);
        self.play_area(ui);
        ui.add_space(8.0);
        ui.columns(2, |columns| {
            if wide_button(&mut columns[0], "Oyun klasörü").clicked() {
                let folder = self.root.join("game");
                let result = std::fs::create_dir_all(&folder).map_err(Into::into);
                if let Err(error) = result.and_then(|()| open(&folder.display().to_string())) {
                    self.fail(error);
                }
            }
            if columns[1].add_enabled_ui(!busy, |ui| wide_button(ui, "Ayarlar").clicked()).inner {
                self.auto_start = None;
                self.screen = Screen::Settings;
            }
        });
    }

    fn version_picker(&mut self, ui: &mut Ui) {
        let label = ui.label("Sürüm").id;
        let latest = format!("Son sürüm ({})", self.manifest.latest.release);
        let chosen = if self.config.version.is_empty() { &latest } else { &self.config.version };
        ComboBox::from_id_salt("version")
            .selected_text(RichText::new(chosen).size(16.0))
            .width(ui.available_width())
            .height(280.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                let search = TextEdit::singleline(&mut self.filter).hint_text("Sürüm ara").desired_width(f32::INFINITY);
                let search = ui.add(search).id;
                // Screen readers do not get the hint text.
                ui.ctx().accesskit_node_builder(search, |node| node.set_label("Sürüm ara"));
                ui.checkbox(&mut self.config.snapshots, "Deneme ve çok eski sürümleri göster");
                let filter = self.filter.trim().to_lowercase();
                let remote = self.manifest.versions.iter();
                let listed = remote.filter(|v| v.kind == "release" || self.config.snapshots).map(|v| &v.id);
                let mut picked = None;
                if filter.is_empty() && ui.selectable_label(self.config.version.is_empty(), &latest).clicked() {
                    picked = Some(String::new());
                }
                for id in self.local.iter().chain(listed).filter(|id| id.to_lowercase().contains(&filter)) {
                    if ui.selectable_label(self.config.version == *id, id).clicked() {
                        picked = Some(id.clone());
                    }
                }
                if let Some(id) = picked {
                    self.config.version = id;
                    self.filter.clear();
                    ui.close();
                }
            })
            .response
            .labelled_by(label);
    }

    fn play_area(&mut self, ui: &mut Ui) {
        let size = vec2(ui.available_width(), 52.0);
        match &self.job {
            Some(Job::Prepare(progress)) => {
                let (done, total) = (progress.done.load(Relaxed), progress.total.load(Relaxed));
                let label = progress.label.lock().unwrap().clone();
                let fraction = if total > 0 { (done as f32 / total as f32).min(1.0) } else { 0.0 };
                let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
                let text =
                    if total > 0 { format!("{label}  {} / {} MB", done >> 20, (total >> 20).max(1)) } else { label };
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, &text));
                ui.painter().rect_filled(rect, 8, FIELD);
                let filled = Rect::from_min_size(rect.min, vec2(rect.width() * fraction, rect.height()));
                ui.painter().rect_filled(filled, 8, Color32::from_rgb(33, 105, 92));
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(14.0), TEXT);
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
            Some(Job::Playing) => {
                ui.add_enabled_ui(false, |ui| ui.add_sized(size, Button::new(RichText::new("Oyun açık").size(18.0))));
            }
            _ => {
                let waiting = self.auto_start.is_some();
                let text = if waiting { "Birazdan başlıyor. Vazgeç" } else { "Oyuna Gir" };
                let text = RichText::new(text).font(FontId::new(19.0, bold())).color(NIGHT);
                if ui.add_sized(size, Button::new(text).fill(MINT)).clicked() {
                    if waiting { self.auto_start = None } else { self.play(ui.ctx()) }
                }
            }
        }
    }

    fn accounts(&mut self, ui: &mut Ui) {
        title(ui, "Hesaplar");
        let signing_in = matches!(self.job, Some(Job::SignIn(_)));
        let mut removed = None;
        egui::ScrollArea::vertical().max_height(130.0).show(ui, |ui| {
            for (index, account) in self.config.accounts.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&account.name).size(16.0).color(TEXT));
                    ui.label(if account.microsoft.is_some() { "Microsoft" } else { "çevrimdışı" });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add_enabled(!signing_in, Button::new("Kaldır")).clicked() {
                            removed = Some(index);
                        }
                    });
                });
            }
        });
        if let Some(index) = removed {
            self.config.accounts.remove(index);
            if self.config.selected >= index {
                self.config.selected = self.config.selected.saturating_sub(1);
            }
        }
        ui.add_space(6.0);
        if let Some(Job::SignIn(cancel)) = &self.job {
            ui.label("Açılan tarayıcı sayfasında Microsoft hesabınla oturum aç.");
            if wide_button(ui, "Vazgeç").clicked() {
                cancel.store(true, Relaxed);
            }
            return;
        }
        let text = RichText::new("Microsoft ile oturum aç").font(FontId::new(16.0, bold())).color(NIGHT);
        if ui.add_sized([ui.available_width(), 44.0], Button::new(text).fill(MINT)).clicked() {
            let cancel = Arc::new(AtomicBool::new(false));
            self.job = Some(Job::SignIn(cancel.clone()));
            self.message = None;
            self.background(ui.ctx(), move |_| Event::SignedIn(auth::microsoft_login(&cancel)));
        }
        ui.add_space(10.0);
        let label = ui.label("Çevrimdışı ad (tek oyunculu ve yerel ağ için)").id;
        let mut submit = false;
        ui.horizontal(|ui| {
            let edit = TextEdit::singleline(&mut self.new_name)
                .char_limit(16)
                .margin(Margin::symmetric(10, 8))
                .desired_width(ui.available_width() - 90.0);
            let response = ui.add(edit).labelled_by(label);
            submit = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            submit |= ui.add(Button::new("Ekle").min_size(vec2(ui.available_width(), 34.0))).clicked();
        });
        if submit {
            match auth::offline(self.new_name.trim()) {
                Ok(account) => self.add_account(account),
                Err(error) => self.fail(error),
            }
        }
        ui.add_space(10.0);
        if !self.config.accounts.is_empty() && wide_button(ui, "Geri").clicked() {
            self.screen = Screen::Home;
        }
    }

    fn settings(&mut self, ui: &mut Ui) {
        title(ui, "Ayarlar");
        let mut automatic = self.config.memory_mb == 0;
        if ui.checkbox(&mut automatic, format!("Belleği otomatik ayarla ({} MB)", game::automatic_memory())).changed()
        {
            self.config.memory_mb = if automatic { 0 } else { game::automatic_memory() };
        }
        if !automatic {
            let most = game::total_memory().saturating_sub(2048).max(1024);
            ui.spacing_mut().slider_width = ui.available_width() - 90.0;
            ui.add(egui::Slider::new(&mut self.config.memory_mb, 1024..=most).step_by(256.0).suffix(" MB"));
        }
        ui.add_space(6.0);
        ui.add_enabled_ui(self.config.performance, |ui| {
            ui.checkbox(&mut self.config.rust_mod, "Rust ile yazılmış matematik modu (deneysel)").on_hover_text(
                "Oxidizium oyunun bazı hesaplarını Rust koduna taşır. Testlerimizde FPS artışı görülmedi; görüntü hatası yapabilir.",
            );
        });
        ui.checkbox(&mut self.verify, "Sonraki başlatmada tüm dosyaları doğrula ve güncelle")
            .on_hover_text("Bozuk dosyalar yeniden indirilir; Fabric ve modlar güncellenir.");
        ui.add_space(6.0);
        let label = ui.label("Ek Java seçenekleri").id;
        ui.add(
            TextEdit::singleline(&mut self.config.jvm_args)
                .margin(Margin::symmetric(10, 8))
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label);
        ui.add_space(12.0);
        if wide_button(ui, "Geri").clicked() {
            self.screen = Screen::Home;
        }
    }

    fn message(&mut self, ui: &mut Ui) {
        let Some((text, color)) = self.message.clone() else { return };
        ui.add_space(8.0);
        egui::ScrollArea::vertical().id_salt("message").max_height(90.0).show(ui, |ui| {
            ui.colored_label(color, text);
        });
        let log = self.log.clone().filter(|log| color == ERROR && log.is_file());
        if let Some(log) = log
            && ui.link("Oyun günlüğünü aç").clicked()
            && let Err(error) = open(&log.display().to_string())
        {
            self.fail(error);
        }
    }
}

impl eframe::App for App {
    // Runs even while the window is minimized, so the end of the game is noticed.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(event) = self.events.try_recv() {
            self.handle(event, ctx);
        }
        if self.screen != Screen::Home || self.job.is_some() {
            self.auto_start = None;
        }
        if let Some(time) = self.auto_start {
            if Instant::now() >= time {
                self.play(ctx);
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        if self.config != self.saved && !ctx.input(|i| i.pointer.any_down()) {
            self.saved = self.config.clone();
            if let Err(error) = self.config.save(&self.root) {
                self.fail(error.context("Ayarlar kaydedilemedi"));
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let window = ui.max_rect();
        landscape(ui.painter(), window);
        egui::Area::new(egui::Id::unique("card")).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ui.ctx(), |ui| {
            egui::Frame::new().fill(NIGHT).corner_radius(14).inner_margin(Margin::same(26)).show(ui, |ui| {
                ui.set_width(CARD - 52.0);
                ui.spacing_mut().item_spacing.y = 7.0;
                logo(ui);
                ui.add_space(12.0);
                match self.screen {
                    Screen::Home => self.home(ui),
                    Screen::Accounts => self.accounts(ui),
                    Screen::Settings => self.settings(ui),
                }
                self.message(ui);
            });
        });
    }
}

fn wide_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add_sized([ui.available_width(), 36.0], Button::new(text))
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(FontId::new(20.0, bold())).color(TEXT));
    ui.add_space(4.0);
}

fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

fn style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let windows = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    for (family, file) in [(FontFamily::Proportional, "segoeui.ttf"), (bold(), "segoeuib.ttf")] {
        let mut names = fallback.clone();
        if let Ok(bytes) = std::fs::read(windows.join("Fonts").join(file)) {
            fonts.font_data.insert(file.into(), Arc::new(egui::FontData::from_owned(bytes)));
            names.insert(0, file.into());
        }
        fonts.families.insert(family, names);
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        for font in style.text_styles.values_mut() {
            font.size = font.size.max(14.0);
        }
        style.spacing.button_padding = vec2(12.0, 7.0);
        style.spacing.interact_size.y = 34.0;
        style.spacing.icon_width = 18.0;
        let visuals = &mut style.visuals;
        visuals.override_text_color = None;
        visuals.window_fill = FIELD;
        visuals.window_stroke = Stroke::new(1.0, LINE);
        visuals.panel_fill = NIGHT;
        visuals.text_edit_bg_color = Some(FIELD);
        visuals.selection.bg_fill = Color32::from_rgb(33, 105, 92);
        visuals.selection.stroke = Stroke::new(1.5, MINT);
        visuals.hyperlink_color = MINT;
        let widgets = &mut visuals.widgets;
        widgets.noninteractive.fg_stroke.color = SOFT;
        for (state, fill, line) in [
            (&mut widgets.inactive, FIELD, LINE),
            (&mut widgets.hovered, FIELD_HOVER, MINT),
            (&mut widgets.active, FIELD_HOVER, MINT),
            (&mut widgets.open, FIELD_HOVER, MINT),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, line);
            state.fg_stroke.color = TEXT;
            state.corner_radius = CornerRadius::same(7);
            state.expansion = 0.0;
        }
    });
}

/// The pixel U from the program icon, on a grid of 7 by 8 cells.
fn letter(paint: &mut impl FnMut(f32, f32, f32, f32)) {
    paint(0.0, 0.0, 2.0, 7.0);
    paint(5.0, 0.0, 2.0, 7.0);
    paint(1.0, 6.0, 5.0, 2.0);
}

fn logo(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(28.0, 32.0), Sense::hover());
        letter(&mut |x, y, w, h| {
            let part = Rect::from_min_size(rect.min + vec2(x, y) * 4.0, vec2(w, h) * 4.0);
            ui.painter().rect_filled(part, 0, MINT);
        });
        ui.add_space(4.0);
        ui.label(RichText::new("UMTLAUNCHER").font(FontId::new(24.0, bold())).color(TEXT));
    });
}

fn icon() -> egui::IconData {
    const SIDE: usize = 64;
    let mut rgba = [NIGHT.r(), NIGHT.g(), NIGHT.b(), 255].repeat(SIDE * SIDE);
    letter(&mut |x, y, w, h| {
        for row in 0..(h * 6.0) as usize {
            for column in 0..(w * 6.0) as usize {
                let pixel = ((y * 6.0) as usize + 8 + row) * SIDE + (x * 6.0) as usize + 11 + column;
                rgba[pixel * 4..pixel * 4 + 3].copy_from_slice(&[MINT.r(), MINT.g(), MINT.b()]);
            }
        }
    });
    egui::IconData { rgba, width: SIDE as u32, height: SIDE as u32 }
}

/// A block-built night: everything snaps to one grid, like the game itself.
fn landscape(painter: &Painter, area: Rect) {
    const BLOCK: f32 = 12.0;
    let mut sky = Mesh::default();
    for (y, color) in [(area.top(), Color32::from_rgb(13, 24, 44)), (area.bottom(), Color32::from_rgb(44, 104, 121))] {
        sky.colored_vertex(pos2(area.left(), y), color);
        sky.colored_vertex(pos2(area.right(), y), color);
    }
    sky.add_triangle(0, 1, 2);
    sky.add_triangle(1, 2, 3);
    painter.add(Shape::mesh(sky));

    let block = |x: f32, y: f32, w: f32, h: f32, color: Color32| {
        painter.rect_filled(Rect::from_min_size(Pos2::new(x, y), vec2(w, h)), 0, color);
    };
    let columns = (area.width() / BLOCK).ceil() as u32;
    let rows = (area.height() / BLOCK).ceil() as u32;
    for index in 0..90 {
        let (x, y) = (noise(index) % columns.max(1), noise(index + 500) % (rows * 6 / 10).max(1));
        let size = if index % 7 == 0 { 4.0 } else { 2.0 };
        let glow = Color32::from_white_alpha(90 + (noise(index + 900) % 130) as u8);
        block(area.left() + x as f32 * BLOCK, area.top() + y as f32 * BLOCK, size, size, glow);
    }
    let moon = pos2(area.right() - 14.0 * BLOCK, area.top() + 5.0 * BLOCK);
    block(moon.x, moon.y, 5.0 * BLOCK, 5.0 * BLOCK, Color32::from_rgb(214, 246, 236));
    block(moon.x + BLOCK, moon.y + BLOCK, BLOCK, 2.0 * BLOCK, Color32::from_rgb(180, 222, 214));
    block(moon.x + 3.0 * BLOCK, moon.y + 3.0 * BLOCK, BLOCK, BLOCK, Color32::from_rgb(180, 222, 214));

    let layers = [
        (0.42, 9.0, 0.05, Color32::from_rgb(30, 78, 97)),
        (0.29, 6.0, 0.09, Color32::from_rgb(21, 60, 74)),
        (0.15, 3.0, 0.16, Color32::from_rgb(13, 42, 50)),
    ];
    for (height, swing, frequency, color) in layers {
        for column in 0..columns {
            let wave =
                (column as f32 * frequency + height * 40.0).sin() + (column as f32 * frequency * 2.3).sin() * 0.5;
            let top = area.bottom() - ((area.height() * height / BLOCK + wave * swing).round().max(1.0)) * BLOCK;
            let x = area.left() + column as f32 * BLOCK;
            block(x, top, BLOCK, area.bottom() - top, color);
            if height < 0.2 && noise(column + 40).is_multiple_of(5) {
                block(x, top - 4.0 * BLOCK, BLOCK, 4.0 * BLOCK, color);
                block(x - BLOCK, top - 3.0 * BLOCK, 3.0 * BLOCK, BLOCK, color);
                block(x - BLOCK, top - 5.0 * BLOCK, 3.0 * BLOCK, BLOCK, color);
            }
        }
    }
}

/// Cheap fixed scatter so that the scene never changes between frames.
fn noise(n: u32) -> u32 {
    let n = n.wrapping_mul(0x9E37_79B1) ^ 0x5bd1_e995;
    (n ^ (n >> 15)).wrapping_mul(0x85eb_ca6b) >> 7
}
