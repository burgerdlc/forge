use super::*;
use ferrite_core::history::Revision;

pub(super) struct HistoryWindow {
    path: PathBuf,
    versions: Vec<Revision>,
    selected: usize,
    preview: String,
    error: String,
    confirm: bool,
}

impl FerriteApp {
    pub(super) fn open_file_history(&mut self) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let result = (|| -> std::io::Result<HistoryWindow> {
            let store = crate::config::file_history()?;
            // Preserve the current disk version even before the first save in Forge.
            store.record(&tab.path, &std::fs::read(&tab.path)?)?;
            let versions = store.list(&tab.path)?;
            let selected = versions.len().saturating_sub(1);
            let preview = versions.get(selected).map(|v| store.read(&tab.path, &v.id)).transpose()?.map(String::from_utf8).transpose()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData,e))?.unwrap_or_default();
            Ok(HistoryWindow { path: tab.path.clone(), versions, selected, preview, error: String::new(), confirm: false })
        })();
        match result {
            Ok(state) => self.file_history = Some(state),
            Err(e) => self.toast(format!("Не удалось открыть историю: {e}"), crate::fx::ToastKind::Error),
        }
    }

    pub(super) fn file_history_window(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.file_history.take() else { return };
        let mut open = true;
        let mut restore = false;
        egui::Window::new("История файла").id(egui::Id::new("file-history"))
            .open(&mut open).default_pos(ctx.screen_rect().center() - egui::vec2(480.0, 260.0)).default_size([960.0, 520.0]).min_width(640.0).show(ctx, |ui| {
                ui.label(state.path.display().to_string());
                ui.label("Версии сохраняются на диске. Первая версия — исходный вариант, записанный Forge.");
                ui.separator();
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(egui::vec2(220.0, 340.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::ScrollArea::vertical().id_salt("history-list").auto_shrink([false, false]).show(ui, |ui| {
                        for (i, version) in state.versions.iter().enumerate().rev() {
                            let micros = version.id[..26].parse::<u128>().unwrap_or(0);
                            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
                            let age = now.saturating_sub((micros / 1_000_000) as u64);
                            let when = if age < 60 { "только что".into() } else if age < 3600 { format!("{} мин назад", age/60) } else if age < 86400 { format!("{} ч назад",age/3600) } else { format!("{} дн назад",age/86400) };
                            let label = format!("{} · {when}\n{} байт", if i==0 { "Исходная версия".into() } else { format!("Версия {}",i+1) },version.bytes);
                            if ui.selectable_label(state.selected == i, label).clicked() {
                                state.selected = i;
                                state.confirm = false;
                                let result = crate::config::file_history().and_then(|s| s.read(&state.path,&version.id)).and_then(|b| String::from_utf8(b).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData,e)));
                                match result { Ok(text) => { state.preview=text; state.error.clear(); }, Err(e)=>state.error=e.to_string() }
                            }
                        }
                    });
                    });
                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 340.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        egui::ScrollArea::both().id_salt(("history-preview",state.selected)).auto_shrink([false, false]).show(ui, |ui| {
                            ui.add(egui::TextEdit::multiline(&mut state.preview).code_editor().interactive(false).desired_width(800.0).desired_rows(20));
                        });
                    });
                });
                ui.separator();
                if !state.error.is_empty() { ui.colored_label(crate::theme::current().error_stripe,&state.error); }
                if state.confirm {
                    ui.label("Заменить файл выбранной версией? Текущие правки будут сохранены в истории.");
                    ui.horizontal(|ui| {
                        if ui.button("Восстановить версию").clicked() { restore=true; }
                        if ui.button("Отмена").clicked() { state.confirm=false; }
                    });
                } else if ui.add_enabled(!state.versions.is_empty() && state.error.is_empty(),egui::Button::new("Восстановить выбранную…")).clicked() {
                    state.confirm=true;
                }
            });
        if restore {
            let result = (|| -> std::io::Result<()> {
                let current = self.tabs.iter().find(|t| same_path(&t.path,&state.path)).map(|t| t.text.as_bytes().to_vec()).map(Ok).unwrap_or_else(||std::fs::read(&state.path))?;
                crate::config::file_history()?.restore(&state.path,&state.versions[state.selected].id,&current)?;
                let tab = Tab::open(state.path.clone())?;
                if let Some(i) = self.tabs.iter().position(|t| same_path(&t.path,&state.path)) { self.tabs[i]=tab; self.active=i; }
                else { self.tabs.push(tab); self.active=self.tabs.len()-1; }
                Ok(())
            })();
            match result {
                Ok(()) => { open=false; self.toast("Версия файла восстановлена. Предыдущие правки сохранены в истории.".into(),crate::fx::ToastKind::Success); }
                Err(e) => { state.error=format!("Не удалось восстановить файл: {e}"); state.confirm=false; }
            }
        }
        if open { self.file_history=Some(state); }
    }
}
