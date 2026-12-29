use eframe::egui;
use std::path::PathBuf;
use sysinfo::{Disks, System};

#[derive(PartialEq, Clone, Copy)]
enum Page { Home, Processes, Explorer, Search }

struct NovaApp {
    system: System,
    disks: Disks,
    page: Page,
    current_dir: PathBuf,
    entries: Vec<PathBuf>,
    search_query: String,
    search_root: String,
    search_results: Vec<PathBuf>,
    status: String,
    last_refresh: std::time::Instant,
}

impl Default for NovaApp {
    fn default() -> Self {
        let mut system = System::new_all();
        system.refresh_all();
        let disks = Disks::new_with_refreshed_list();
        let current_dir = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let entries = read_dir(&current_dir);
        Self {
            system, disks, page: Page::Home, current_dir, entries,
            search_query: String::new(),
            search_root: std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into()),
            search_results: Vec::new(),
            status: "Готово".into(),
            last_refresh: std::time::Instant::now(),
        }
    }
}

fn read_dir(path: &PathBuf) -> Vec<PathBuf> {
    let mut items = std::fs::read_dir(path).ok().into_iter().flatten()
        .filter_map(Result::ok).map(|e| e.path()).collect::<Vec<_>>();
    items.sort_by_key(|p| (!p.is_dir(), p.file_name().unwrap_or_default().to_string_lossy().to_lowercase()));
    items
}

impl NovaApp {
    fn refresh_system(&mut self) {
        self.system.refresh_cpu_all();
        self.system.refresh_memory();
        self.system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        self.disks.refresh(true);
        self.last_refresh = std::time::Instant::now();
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.heading(egui::RichText::new("NOVA TWEAK").color(egui::Color32::from_rgb(70, 155, 255)));
        ui.label(egui::RichText::new("Windows utility").small().weak());
        ui.add_space(24.0);
        for (page, label, icon) in [
            (Page::Home, "Главная", "⌂"),
            (Page::Processes, "Процессы", "▤"),
            (Page::Explorer, "Проводник", "▣"),
            (Page::Search, "Поиск файлов", "⌕"),
        ] {
            let selected = self.page == page;
            if ui.selectable_label(selected, format!("{icon}   {label}")).clicked() {
                self.page = page;
            }
            ui.add_space(4.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.label(egui::RichText::new("MVP • безопасный режим").small().weak());
        });
    }

    fn home(&mut self, ui: &mut egui::Ui) {
        ui.heading("Состояние системы");
        ui.label("Показатели обновляются при открытии и вручную.");
        ui.add_space(14.0);
        let mem_total = self.system.total_memory();
        let mem_used = self.system.used_memory();
        let mem_pct = if mem_total > 0 { mem_used as f32 / mem_total as f32 } else { 0.0 };
        let cpu = self.system.global_cpu_usage();
        egui::Grid::new("metrics").num_columns(2).spacing([12.0, 12.0]).show(ui, |ui| {
            metric(ui, "Оперативная память", format!("{:.1} / {:.1} ГБ", mem_used as f64 / 1e9, mem_total as f64 / 1e9), mem_pct);
            metric(ui, "Процессор", format!("{cpu:.1}%"), cpu / 100.0);
            ui.end_row();
            metric(ui, "Запущенные процессы", self.system.processes().len().to_string(), 0.0);
            metric(ui, "Физические диски", self.disks.list().len().to_string(), 0.0);
            ui.end_row();
        });
        ui.add_space(16.0);
        if ui.button("↻ Обновить показатели").clicked() {
            self.refresh_system();
            self.status = "Показатели обновлены".into();
        }
        ui.add_space(18.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("Безопасность").strong());
            ui.label("Эта сборка только показывает системные показатели и предоставляет базовую работу с файлами. Она не отключает службы, не удаляет приложения и не меняет параметры Windows.");
        });
    }

    fn processes(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Процессы");
            if ui.button("↻ Обновить").clicked() { self.refresh_system(); }
        });
        ui.label("Список процессов Windows. Завершение процессов пока намеренно не включено.");
        ui.add_space(8.0);
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("process_grid").striped(true).min_col_width(70.0).show(ui, |ui| {
                ui.strong("Имя"); ui.strong("PID"); ui.strong("Память"); ui.strong("CPU"); ui.end_row();
                let mut rows = self.system.processes().iter().collect::<Vec<_>>();
                rows.sort_by(|a,b| b.1.memory().cmp(&a.1.memory()));
                for (pid, p) in rows {
                    ui.label(p.name().to_string_lossy().to_string());
                    ui.label(pid.to_string());
                    ui.label(format!("{:.1} МБ", p.memory() as f64 / 1_000_000.0));
                    ui.label(format!("{:.1}%", p.cpu_usage()));
                    ui.end_row();
                }
            });
        });
    }

    fn explorer(&mut self, ui: &mut egui::Ui) {
        ui.heading("Файловый менеджер");
        ui.horizontal(|ui| {
            if ui.button("← Назад").clicked() {
                if let Some(parent) = self.current_dir.parent() {
                    self.current_dir = parent.to_path_buf();
                    self.entries = read_dir(&self.current_dir);
                }
            }
            if ui.button("↻").clicked() { self.entries = read_dir(&self.current_dir); }
            ui.label(self.current_dir.display().to_string());
        });
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for path in self.entries.clone() {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                let is_dir = path.is_dir();
                let label = format!("{}  {}", if is_dir { "📁" } else { "📄" }, name);
                if ui.selectable_label(false, label).double_clicked() && is_dir {
                    self.current_dir = path;
                    self.entries = read_dir(&self.current_dir);
                }
            }
        });
        ui.label("Двойной щелчок по папке открывает её. Операции удаления и перемещения не добавлены в этой безопасной базовой версии.");
    }

    fn search(&mut self, ui: &mut egui::Ui) {
        ui.heading("Поиск файлов");
        ui.label("Поиск по имени в выбранной папке и её подпапках. Может занять время на больших дисках.");
        ui.horizontal(|ui| {
            ui.label("Папка:");
            ui.text_edit_singleline(&mut self.search_root);
        });
        ui.horizontal(|ui| {
            ui.label("Имя содержит:");
            ui.text_edit_singleline(&mut self.search_query);
            if ui.button("Найти").clicked() {
                self.search_results.clear();
                let root = PathBuf::from(self.search_root.clone());
                let query = self.search_query.to_lowercase();
                if !query.is_empty() {
                    let mut stack = vec![root];
                    let mut visited = 0usize;
                    while let Some(dir) = stack.pop() {
                        if visited > 20_000 { break; }
                        let Ok(iter) = std::fs::read_dir(dir) else { continue };
                        for entry in iter.flatten() {
                            visited += 1;
                            let path = entry.path();
                            if path.file_name().unwrap_or_default().to_string_lossy().to_lowercase().contains(&query) {
                                self.search_results.push(path.clone());
                            }
                            if path.is_dir() { stack.push(path); }
                            if visited > 20_000 { break; }
                        }
                    }
                    self.status = format!("Найдено: {} (проверено не более 20 000 элементов)", self.search_results.len());
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for path in &self.search_results {
                ui.label(path.display().to_string());
            }
        });
    }
}

fn metric(ui: &mut egui::Ui, title: &str, value: String, fraction: f32) {
    ui.group(|ui| {
        ui.set_min_width(220.0);
        ui.label(egui::RichText::new(title).weak());
        ui.heading(value);
        if fraction > 0.0 { ui.add(egui::ProgressBar::new(fraction.clamp(0.0, 1.0)).show_percentage()); }
    });
}

impl eframe::App for NovaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_refresh.elapsed() > std::time::Duration::from_secs(3) {
            self.refresh_system();
        }
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| { ui.label(&self.status); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.label("Rust • egui"); }); });
        });
        egui::SidePanel::left("sidebar").resizable(false).default_width(190.0).show(ctx, |ui| self.sidebar(ui));
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::Frame::none().inner_margin(egui::Margin::same(18.0)).show(ui, |ui| {
                match self.page {
                    Page::Home => self.home(ui),
                    Page::Processes => self.processes(ui),
                    Page::Explorer => self.explorer(ui),
                    Page::Search => self.search(ui),
                }
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("NOVA TWEAK")
            .with_inner_size([1050.0, 700.0])
            .with_min_inner_size([780.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("NOVA TWEAK", options, Box::new(|_cc| Ok(Box::new(NovaApp::default()))))
}
