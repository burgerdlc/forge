//! Forge's existing Gradle and launch backend, connected to the full Ferrite UI.
use std::{fs,path::{Path,PathBuf},process::{Command,Stdio},sync::mpsc,thread,io::BufReader};
#[path="forge_diagnostics.rs"]
pub mod diagnostics;
#[path="forge_gradle.rs"]
mod backend;
pub use backend::*;
#[derive(Clone, Debug)]
pub struct Progress { pub message: String, pub fraction: Option<f32> }
pub enum Event { Output(String), Progress(Progress), Line(String), Problem(diagnostics::Diagnostic), Tasks(Vec<GradleTask>), Finished { message:String,success:bool } }
pub const MARKER: &str = "forge:gradle";

/// Ask the project's Gradle build to resolve and export Java compile classpath.
/// This picks up Loom's generated Minecraft/Fabric jars without editing build.gradle.
pub fn export_gradle_classpath(root: &Path, java_home: &str) -> std::io::Result<bool> {
    // Background indexing must never bootstrap Gradle: a foreground Run would
    // otherwise time out on the wrapper's exclusive download lock.
    let gradle_home = std::env::var_os("GRADLE_USER_HOME").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
            .map(|h| PathBuf::from(h).join(".gradle")));
    if !gradle_home.as_deref().is_some_and(|h| wrapper_ready(root, h)) {
        return Ok(false);
    }
    let init = root.join(".ferrite").join("gradle-classpath.init.gradle");
    let out = root.join(".ferrite").join("gradle-classpath.txt");
    fs::create_dir_all(root.join(".ferrite"))?;
    fs::write(&init, r#"allprojects { p ->
  p.tasks.register('forgeExportClasspath') {
    doLast {
      def c = p.configurations.findByName('compileClasspath')
      if (c != null) new File(p.rootDir, '.ferrite/gradle-classpath.txt').text = c.asPath
    }
  }
}"#)?;
    let wrapper = root.join(if cfg!(windows) {"gradlew.bat"} else {"gradlew"});
    let program = if wrapper.is_file() { wrapper.to_string_lossy().into_owned() } else if cfg!(windows) {"gradle.bat".into()} else {"gradle".into()};
    let init_arg = init.to_string_lossy().into_owned();
    let args = ["-I", init_arg.as_str(), "forgeExportClasspath", "--console=plain", "--no-daemon", "--offline"];
    let mut cmd = Command::new(program);
    cmd.args(args).current_dir(root).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if !java_home.trim().is_empty() { cmd.env("JAVA_HOME",java_home); cmd.env("PATH",format!("{}{}{}",Path::new(java_home).join("bin").display(),if cfg!(windows){";"}else{":"},std::env::var("PATH").unwrap_or_default())); }
    #[cfg(windows)] { use std::os::windows::process::CommandExt; cmd.creation_flags(0x08000000); }
    Ok(cmd.status()?.success() && out.is_file())
}

/// Only index with a distribution that the wrapper has already installed.
fn wrapper_ready(root: &Path, gradle_home: &Path) -> bool {
    let Ok(properties) = fs::read_to_string(root.join("gradle/wrapper/gradle-wrapper.properties")) else {
        return false;
    };
    let value = |key: &str| properties.lines().find_map(|line| {
        let (k, v) = line.trim().split_once('=')?;
        (k.trim() == key).then_some(v.trim())
    });
    // Custom stores are left to a foreground invocation.
    if value("distributionBase").unwrap_or("GRADLE_USER_HOME") != "GRADLE_USER_HOME" {
        return false;
    }
    let Some(archive) = value("distributionUrl").and_then(|url| url.rsplit('/').next()) else {
        return false;
    };
    let Some(name) = archive.strip_suffix(".zip") else { return false; };
    let store = gradle_home.join(value("distributionPath").unwrap_or("wrapper/dists")).join(name);
    fs::read_dir(store).ok().is_some_and(|entries| entries.flatten().any(|entry| {
        entry.path().join(format!("{archive}.ok")).is_file()
    }))
}

#[cfg(test)]
mod wrapper_tests {
    use super::*;

    #[test]
    fn background_indexing_requires_completed_wrapper_install() {
        let temp = std::env::temp_dir().join(format!("forge-wrapper-ready-{}", std::process::id()));
        let project = temp.join("project");
        let home = temp.join("gradle");
        fs::create_dir_all(project.join("gradle/wrapper")).unwrap();
        fs::write(project.join("gradle/wrapper/gradle-wrapper.properties"),
            "distributionUrl=https\\://services.gradle.org/distributions/gradle-9.5.1-bin.zip\n").unwrap();
        assert!(!wrapper_ready(&project, &home));
        let dist = home.join("wrapper/dists/gradle-9.5.1-bin/hash");
        fs::create_dir_all(&dist).unwrap();
        fs::write(dist.join("gradle-9.5.1-bin.zip.part"), "partial").unwrap();
        fs::write(dist.join("gradle-9.5.1-bin.zip.lck"), "").unwrap();
        assert!(!wrapper_ready(&project, &home));
        fs::write(dist.join("gradle-9.5.1-bin.zip.ok"), "").unwrap();
        assert!(wrapper_ready(&project, &home));
        fs::remove_dir_all(temp).unwrap();
    }
}
