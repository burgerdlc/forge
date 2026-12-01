use super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    time::Duration,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RunConfiguration {
    pub name: String,
    pub command: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GradleTask {
    pub name: String,
    pub group: String,
    pub description: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    pub java_home: String,
    pub configurations: Vec<RunConfiguration>,
    pub selected: usize,
    #[serde(default)]
    pub tasks: Vec<GradleTask>,
}

pub fn split_command(input: &str) -> Result<Vec<String>, String> {
    let mut result = vec![];
    let mut word = String::new();
    let mut quote = None;
    let mut started = false;
    for c in input.chars() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                word.push(c);
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
            started = true;
        } else if c.is_whitespace() {
            if started {
                result.push(std::mem::take(&mut word));
                started = false;
            }
        } else {
            word.push(c);
            started = true;
        }
    }
    if quote.is_some() {
        return Err("Unclosed quote in Gradle command".into());
    }
    if started {
        result.push(word);
    }
    if result
        .first()
        .map(|s| {
            matches!(
                s.rsplit(['/', '\\'])
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .as_str(),
                "gradle" | "gradle.bat" | "gradlew" | "gradlew.bat"
            )
        })
        .unwrap_or(false)
    {
        result.remove(0);
    }
    if result.is_empty() {
        return Err("Enter a Gradle task, for example runClient".into());
    }
    if result
        .iter()
        .any(|s| s.chars().any(|c| "&|<>^%!\r\n\"".contains(c)))
    {
        return Err(
            "Use Gradle arguments only; shell operators and nested double quotes are not supported"
                .into(),
        );
    }
    Ok(result)
}

pub fn parse_tasks(text: &str) -> Vec<GradleTask> {
    let mut tasks = BTreeMap::new();
    let mut group = String::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let line = line.trim();
        if lines
            .peek()
            .map(|s| !s.trim().is_empty() && s.trim().chars().all(|c| c == '-'))
            .unwrap_or(false)
        {
            group = if line.ends_with(" tasks") {
                line.trim_end_matches(" tasks").to_owned()
            } else {
                String::new()
            };
            continue;
        }
        if group.is_empty() || line.is_empty() {
            continue;
        }
        let (name, desc) = line.split_once(" - ").unwrap_or((line, ""));
        if name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ":_-.$".contains(c))
            && name.chars().any(|c| c.is_alphabetic())
        {
            tasks.insert(
                name.to_owned(),
                GradleTask {
                    name: name.into(),
                    group: group.clone(),
                    description: desc.into(),
                },
            );
        }
    }
    tasks.into_values().collect()
}

pub fn detect_java(sdk: &str) -> String {
    let mut candidates = vec![];
    if let Some(user) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        if let Ok(entries) = fs::read_dir(PathBuf::from(user).join(".jdks")) {
            for entry in entries.flatten() {
                if entry.path().join("bin/java.exe").exists()
                    || entry.path().join("bin/java").exists()
                {
                    candidates.push(entry.path());
                }
            }
        }
    }
    candidates.sort();
    if !sdk.is_empty() {
        if let Some(p) = candidates.iter().find(|p| {
            p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .starts_with(sdk)
        }) {
            return p.display().to_string();
        }
    }
    std::env::var("JAVA_HOME").unwrap_or_default()
}

fn settings_path(root: &Path) -> PathBuf {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    root.hash(&mut hash);
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("ForgeIDE/projects")
        .join(format!("{:016x}.json", hash.finish()))
}
pub fn load_settings(root: &Path) -> Option<Settings> {
    serde_json::from_str(&fs::read_to_string(settings_path(root)).ok()?).ok()
}
pub fn save_settings(root: &Path, settings: &Settings) -> Result<(), String> {
    let p = settings_path(root);
    fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(
        p,
        serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub fn idea_gradle_configs(root: &Path) -> Vec<RunConfiguration> {
    let mut configs = vec![];
    let mut paths: Vec<PathBuf> = fs::read_dir(root.join(".idea/runConfigurations"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    paths.push(root.join(".idea/workspace.xml"));
    paths.sort();
    for path in paths {
        let Ok(xml) = fs::read_to_string(path) else {
            continue;
        };
        let Ok(doc) = roxmltree::Document::parse(&xml) else {
            continue;
        };
        for config in doc.descendants().filter(|n| {
            n.has_tag_name("configuration") && n.attribute("type") == Some("GradleRunConfiguration")
        }) {
            let tasks: Vec<_> = config
                .descendants()
                .filter(|n| n.has_tag_name("option") && n.attribute("name") == Some("taskNames"))
                .flat_map(|n| n.descendants())
                .filter(|n| n.has_tag_name("option"))
                .filter_map(|n| n.attribute("value"))
                .collect();
            if !tasks.is_empty() {
                let parameters = config
                    .descendants()
                    .find(|n| {
                        n.has_tag_name("option") && n.attribute("name") == Some("scriptParameters")
                    })
                    .and_then(|n| n.attribute("value"))
                    .unwrap_or("");
                configs.push(RunConfiguration {
                    name: config.attribute("name").unwrap_or("Gradle").into(),
                    command: format!("{} {}", tasks.join(" "), parameters).trim().into(),
                });
            }
        }
    }
    configs
}

/// All Windows batch arguments are individually quoted, and shell metacharacters
/// are rejected before command construction. No global JAVA_HOME/PATH changes.
pub fn command(root: &Path, args: &[String], java_home: &str) -> Command {
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let launcher = if root.join("gradlew.bat").exists() {
            "gradlew.bat"
        } else {
            "gradle.bat"
        };
        let text = format!(
            "\"\"{launcher}\" {}\"",
            args.iter()
                .map(|a| format!("\"{a}\""))
                .collect::<Vec<_>>()
                .join(" ")
        );
        let mut c = Command::new("cmd.exe");
        c.args(["/d", "/s", "/c"])
            .raw_arg(text)
            .creation_flags(0x08000000);
        c
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut c = if root.join("gradlew").exists() {
            let mut c = Command::new("sh");
            c.arg("./gradlew");
            c
        } else {
            Command::new("gradle")
        };
        c.args(args);
        c
    };
    command
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if !java_home.trim().is_empty() {
        command.env("JAVA_HOME", java_home.trim());
        let mut paths = vec![PathBuf::from(java_home.trim()).join("bin")];
        paths.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        if let Ok(value) = std::env::join_paths(paths) {
            command.env("PATH", value);
        }
    }
    command
}

pub fn spawn(
    root: PathBuf,
    mut args: Vec<String>,
    java_home: String,
    discover: bool,
    tx: mpsc::Sender<Event>,
    cancel: mpsc::Receiver<()>,
) {
    // A single-use daemon keeps the launch tree private, so Stop never kills a
    // shared Gradle daemon belonging to IntelliJ or another project.
    args.extend(["--console=plain".into(), "--no-daemon".into()]);
    if !args.iter().any(|a| a == "--info" || a == "--debug" || a == "--quiet" || a == "-q") { args.push("--info".into()); }
    let _ = tx.send(Event::Progress(Progress { message: "Подготовка Gradle…".into(), fraction: None }));
    thread::spawn(move || match command(&root, &args, &java_home).spawn() {
        Ok(mut child) => {
            let out = child.stdout.take().unwrap();
            let err = child.stderr.take().unwrap();
            let tx2 = tx.clone();
            let root2 = root.clone();
            let a = thread::spawn(move || {
                let mut report = String::new();
                stream_output(out, &tx2, |line| {
                    if discover { report.push_str(line); report.push('\n'); }
                    if let Some(d) = diagnostics::parse(&root2, line) {
                        let _ = tx2.send(Event::Problem(d));
                    }
                });
                report
            });
            let tx2 = tx.clone();
            let b = thread::spawn(move || {
                stream_output(err, &tx2, |line| {
                    if let Some(d) = diagnostics::parse(&root, line) {
                        let _ = tx2.send(Event::Problem(d));
                    }
                });
            });
            let mut stopped = false;
            let result = loop {
                if cancel.try_recv().is_ok() {
                    stopped = true;
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::CommandExt;
                        let _ = Command::new("taskkill.exe")
                            .args(["/PID", &child.id().to_string(), "/T", "/F"])
                            .creation_flags(0x08000000)
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status();
                    }
                    let _ = child.kill();
                    break child.wait();
                }
                match child.try_wait() {
                    Ok(Some(status)) => break Ok(status),
                    Ok(None) => thread::sleep(Duration::from_millis(40)),
                    Err(e) => break Err(e),
                }
            };
            let report = a.join().unwrap_or_default();
            let _ = b.join();
            let success = !stopped && result.as_ref().map(|s| s.success()).unwrap_or(false);
            if success && discover {
                let _ = tx.send(Event::Tasks(parse_tasks(&report)));
            }
            let message = if stopped {
                "Process stopped".into()
            } else if discover && success {
                "Gradle tasks loaded".into()
            } else {
                match result {
                    Ok(s) if s.success() => "Build completed successfully".into(),
                    Ok(s) => format!(
                        "Gradle failed (exit {})",
                        s.code().map(|n| n.to_string()).unwrap_or("unknown".into())
                    ),
                    Err(e) => format!("Gradle process failed: {e}"),
                }
            };
            let _ = tx.send(Event::Finished { message, success });
        }
        Err(e) => {
            let _ = tx.send(Event::Finished {
                message: format!("Cannot launch Gradle: {e}"),
                success: false,
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commands_preserve_quoted_values_and_windows_paths() {
        assert_eq!(
            split_command(r#"runClient --args="--username Test Player" -Pdir="C:\My Project""#)
                .unwrap(),
            [
                "runClient",
                "--args=--username Test Player",
                "-Pdir=C:\\My Project"
            ]
        );
        assert!(split_command("build & whoami").is_err());
        assert!(split_command("run --args=\"oops").is_err());
    }
    #[test]
    fn tasks_are_grouped_and_do_not_include_footer() {
        let tasks = parse_tasks("Fabric tasks\n------------\nrunClient - Starts client\nrunServer\n\nOther tasks\n-----------\napp:compileJava - Compiles Java\n\nRules\n-----\nPattern: clean<TaskName>\n\nBUILD SUCCESSFUL in 1s\n");
        assert_eq!(tasks.len(), 3);
        assert_eq!(tasks[1].name, "runClient");
        assert_eq!(tasks[1].group, "Fabric");
    }
}

/// Stream chunks immediately; Wrapper percentages often have no newline.
fn stream_output(reader: impl std::io::Read, tx: &mpsc::Sender<Event>, mut line: impl FnMut(&str)) {
    use std::io::Read;
    let mut reader = BufReader::new(reader);
    let mut bytes = [0u8; 4096];
    let mut pending = Vec::new();
    let mut download = None;
    let mut line_buffer = String::new();
    loop {
        let n = match reader.read(&mut bytes) { Ok(0) | Err(_) => break, Ok(n) => n };
        pending.extend_from_slice(&bytes[..n]);
        // Keep incomplete UTF-8 code points for the next read.
        let valid = match std::str::from_utf8(&pending) {
            Ok(_) => pending.len(),
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            Err(_) => pending.len(),
        };
        let text = String::from_utf8_lossy(&pending[..valid]).into_owned();
        let _ = tx.send(Event::Output(text.clone()));
        // Accumulate diagnostic lines separately from streamed console chunks.
        // Consumed text is retained until newline by the line buffer below.
        pending.drain(..valid);
        {
            line_buffer.push_str(&text);
            if let Some(p) = download_progress(&line_buffer, &mut download) { let _ = tx.send(Event::Progress(p)); }
            while let Some(end) = line_buffer.find('\n') {
                let text: String = line_buffer.drain(..=end).collect();
                let text = text.trim_end_matches(['\r', '\n']);
                line(text);
                let _ = tx.send(Event::Line(text.into()));
            }
        }
    }
    if !pending.is_empty() {
        let tail = String::from_utf8_lossy(&pending);
        let _ = tx.send(Event::Output(tail.to_string()));
        line_buffer.push_str(&tail);
    }
    if !line_buffer.is_empty() { line(&line_buffer); let _ = tx.send(Event::Line(line_buffer)); }
}

fn download_progress(text: &str, current: &mut Option<String>) -> Option<Progress> {
    let mut result = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(start) = line.find("Downloading ") {
            let item = line[start + "Downloading ".len()..].trim().split(" to ").next().unwrap_or("");
            *current = Some(item.to_owned());
            result = Some(Progress { message: format!("Загрузка: {} · {item}", item.rsplit('/').next().unwrap_or(item)), fraction: None });
        } else if line.starts_with("> Task ") || line.starts_with("> Configure project") || line.starts_with("Starting process") || line.contains("BUILD SUCCESSFUL") {
            *current = None;
            let message = if line.starts_with("> Task :downloadAssets") { "Загрузка ресурсов Minecraft…" }
                else if line.starts_with("> Task :compileJava") { "Компиляция Java…" }
                else if line.starts_with("> Task :runClient") { "Запуск клиента Minecraft…" }
                else { line };
            result = Some(Progress { message: message.into(), fraction: None });
        }
        if let Some(item) = current.as_ref() {
            if let Some(percent) = line.rsplit('%').nth(1).and_then(|s| s.rsplit(|c: char| !c.is_ascii_digit()).next()).and_then(|s| s.parse::<u32>().ok()).filter(|n| *n <= 100) {
                result = Some(Progress { message: format!("Загрузка: {} · {percent}%", item.rsplit('/').next().unwrap_or(item)), fraction: Some(percent as f32 / 100.0) });
            }
        }
    }
    result
}

#[cfg(test)]
mod progress_tests {
    use super::*;

    #[test]
    fn wrapper_percent_and_dependency_names_are_reported() {
        let mut current = None;
        let p = download_progress("Downloading https://example.test/gradle.zip\n", &mut current).unwrap();
        assert!(p.message.starts_with("Загрузка: gradle.zip"));
        assert_eq!(p.fraction, None);
        assert_eq!(download_progress("....10%....20%", &mut current).unwrap().fraction, Some(0.2));
        let p = download_progress("Downloading https://example.test/library.jar to /tmp/cache\n", &mut current).unwrap();
        assert!(p.message.starts_with("Загрузка: library.jar"));
        assert!(!p.message.contains("/tmp/cache"));
        let p = download_progress("> Task :compileJava\n", &mut current).unwrap();
        assert_eq!(p.message, "Компиляция Java…");
        assert!(current.is_none());
    }

    #[test]
    fn partial_lines_and_split_utf8_are_streamed_before_eof() {
        struct Pieces { pieces: std::collections::VecDeque<Vec<u8>>, rx: mpsc::Receiver<Event>, observed: std::sync::Arc<std::sync::atomic::AtomicBool> }
        impl std::io::Read for Pieces {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                for event in self.rx.try_iter() {
                    if let Event::Output(s) = event {
                        assert!(!s.contains('\u{fffd}'));
                        if s.contains("Downloading") { self.observed.store(true, std::sync::atomic::Ordering::SeqCst); }
                    }
                }
                let Some(bytes) = self.pieces.pop_front() else { return Ok(0); };
                out[..bytes.len()].copy_from_slice(&bytes);
                Ok(bytes.len())
            }
        }
        let (tx, rx) = mpsc::channel();
        let observed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let pieces = vec![b"Downloading https://example.test/gradle.zip\n10".to_vec(), b"%...2".to_vec(), b"0%".to_vec(), vec![0xd0], vec![0x96, b'\n']];
        let mut lines = Vec::new();
        stream_output(Pieces { pieces: pieces.into(), rx, observed: observed.clone() }, &tx, |s| lines.push(s.to_owned()));
        assert!(observed.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(lines, ["Downloading https://example.test/gradle.zip", "10%...20%Ж"]);
    }
}
