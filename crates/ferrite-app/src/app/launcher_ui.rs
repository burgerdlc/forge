//! Integration only: retain Ferrite's complete UI/editor and Forge's Gradle backend.
use super::*;
use ferrite_core::launcher::{self,RunConfiguration,Settings};
use super::ui::{primary_button,secondary_button};

impl FerriteApp {
    pub(super) fn load_launch_settings(&mut self) {
        let Some(root) = &self.root else { return; };
        let key = launcher::diagnostics::normalized(root);
        self.launch_settings = launcher::load_settings(&key).unwrap_or_else(|| {
            let sdk = std::fs::read_to_string(root.join(".idea/misc.xml")).ok().and_then(|s| roxmltree::Document::parse(&s).ok().and_then(|doc|doc.descendants().find_map(|n|n.attribute("project-jdk-name")).map(str::to_owned))).unwrap_or_default();
            Settings { java_home:runner::options().jdk_home.map(|p|p.display().to_string()).unwrap_or_else(||launcher::detect_java(&sdk)),configurations:launcher::idea_gradle_configs(root),..Default::default() }
        });
        if !self.launch_settings.tasks.is_empty() {
            self.build_tool.loaded = Some(self.launch_settings.tasks.iter().map(|t|ferrite_core::buildtool::Task { name:t.name.clone(),group:t.group.to_lowercase(),description:t.description.clone() }).collect());
        }
        self.merge_launch_tasks();
        self.launch_settings.selected = self.launch_settings.selected.min(self.launch_settings.configurations.len().saturating_sub(1));
        self.apply_launcher_jdk();
        if self.build_sys == BuildSystem::Gradle {
            let root = self.root.clone().unwrap();
            let java = self.launch_settings.java_home.clone();
            std::thread::spawn(move || { let _ = ferrite_core::launcher::export_gradle_classpath(&root,&java); });
        }

    }
    pub(super) fn merge_launch_tasks(&mut self) {
        let mut commands = vec![("Build".to_owned(),"build".to_owned()),("Rebuild".into(),"clean build".into()),("Tests".into(),"test".into())];
        let tasks = self.build_tool.loaded.as_ref().or_else(||self.build_tool.info.as_ref().map(|i|&i.tasks));
        if let Some(tasks) = tasks {
            self.launch_settings.tasks = tasks.iter().map(|t|launcher::GradleTask { name:t.name.clone(),group:t.group.clone(),description:t.description.clone() }).collect();
            for t in tasks.iter().filter(|t| t.name.rsplit(':').next().unwrap_or("").starts_with("run")) { commands.push((t.name.clone(),t.name.clone())); }
        }
        for (name,command) in commands { if !self.launch_settings.configurations.iter().any(|c|c.command==command) { self.launch_settings.configurations.push(RunConfiguration {name,command}); } }
    }
    pub(super) fn save_launch_settings(&mut self) {
        if let Some(root) = &self.root { if let Err(e) = launcher::save_settings(&launcher::diagnostics::normalized(root),&self.launch_settings) { self.status = format!("Не удалось сохранить конфигурации: {e}"); } }
    }
    pub(super) fn apply_launcher_jdk(&mut self) {
        let mut options=runner::options(); options.jdk_home=if self.launch_settings.java_home.trim().is_empty(){None}else{Some(PathBuf::from(&self.launch_settings.java_home))}; runner::set_options(options);
    }
    pub(super) fn apply_build_diagnostic(&mut self, problem: launcher::diagnostics::Diagnostic) {
        let path = strip_unc(problem.path);
        self.open_file(&path);
        if let Some(tab) = self.tabs.iter_mut().find(|t|t.path == path && !t.dirty) {
            if self.build_versions.get(&path).is_some_and(|v|*v != tab.version) { return; }
            let start = tab.text.split_inclusive('\n').take(problem.line.saturating_sub(1)).map(str::len).sum::<usize>().min(tab.text.len());
            let end = tab.text[start..].find('\n').map(|n|start+n).unwrap_or(tab.text.len());
            let d = Diagnostic { start,end,message:problem.message,severity:if problem.warning {check::Severity::Warning} else {check::Severity::Error},source:"gradle" };
            if !tab.javac_diags.contains(&d) { tab.javac_diags.push(d); }
            tab.javac_version = Some(tab.version);
        }
    }
    pub(super) fn launcher_dialog(&mut self,ctx:&egui::Context) {
        if !self.launch_settings_open { return; }
        let th = theme::current(); let mut open = true;
        egui::Window::new("Run/Debug Configurations").open(&mut open).default_width(720.0).resizable(true).show(ctx,|ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(190.0);
                    ui.horizontal(|ui| {
                        if secondary_button(ui,"+",&th).clicked() { self.launch_settings.configurations.push(RunConfiguration {name:"Gradle".into(),command:"build".into()}); self.launch_settings.selected=self.launch_settings.configurations.len()-1; }
                        if secondary_button(ui,"−",&th).clicked() && !self.launch_settings.configurations.is_empty() { self.launch_settings.configurations.remove(self.launch_settings.selected); self.launch_settings.selected=self.launch_settings.selected.min(self.launch_settings.configurations.len().saturating_sub(1)); }
                    });
                    ui.separator();
                    for (i,c) in self.launch_settings.configurations.iter().enumerate() { if ui.selectable_label(self.launch_settings.selected==i,&c.name).clicked() { self.launch_settings.selected=i; } }
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.set_min_width(350.0);
                    if let Some(c)=self.launch_settings.configurations.get_mut(self.launch_settings.selected) { ui.label("Name"); ui.text_edit_singleline(&mut c.name); ui.add_space(12.0); ui.label("Gradle tasks and arguments"); ui.add(egui::TextEdit::singleline(&mut c.command).desired_width(f32::INFINITY)); }
                    ui.add_space(16.0); ui.label("Gradle JVM / JAVA_HOME"); ui.add(egui::TextEdit::singleline(&mut self.launch_settings.java_home).desired_width(f32::INFINITY));
                    ui.small("runClient  ·  clean build  ·  run --args=\"hello world\"");
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                if secondary_button(ui,"Apply",&th).clicked() { self.save_launch_settings(); self.apply_launcher_jdk(); }
                if primary_button(ui,"OK",&th).clicked() { self.save_launch_settings(); self.apply_launcher_jdk(); self.launch_settings_open=false; }
            });
        });
        if !open { self.launch_settings_open=false; }
    }
}
