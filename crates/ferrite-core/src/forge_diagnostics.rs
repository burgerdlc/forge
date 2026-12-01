use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub path: PathBuf,
    pub line: usize,
    pub warning: bool,
    pub message: String,
}

pub fn normalized(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

/// javac / Gradle: C:\project\Main.java:12: error: message
/// Also accepts a compiler-provided column: Main.java:12:4: error: message.
pub fn parse(root: &Path, text: &str) -> Option<Diagnostic> {
    let text = text.trim();
    let end = text.rfind(".java:")? + ".java".len();
    let file = text[..end].trim();
    let rest = &text[end + 1..];
    let (line, rest) = rest.split_once(':')?;
    let line = line.parse::<usize>().ok().filter(|n| *n > 0)?;
    let rest = rest.trim();
    let rest = if let Some((column, tail)) = rest.split_once(':') {
        if column.trim().parse::<usize>().is_ok() {
            tail.trim()
        } else {
            rest
        }
    } else {
        rest
    };
    let (severity, message) = rest.split_once(':')?;
    let warning = match severity.trim() {
        "error" | "ошибка" => false,
        "warning" | "предупреждение" => true,
        _ => return None,
    };
    let path = PathBuf::from(file);
    Some(Diagnostic {
        path: normalized(&if path.is_absolute() {
            path
        } else {
            root.join(path)
        }),
        line,
        warning,
        message: message.trim().into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_path_with_spaces_and_drive_colon() {
        let d = parse(
            Path::new("."),
            r"C:\My Project\src\Main.java:17: error: ';' expected",
        )
        .unwrap();
        assert_eq!(d.line, 17);
        assert!(!d.warning);
        assert_eq!(d.message, "';' expected");
        #[cfg(windows)]
        assert_eq!(d.path, PathBuf::from(r"C:\My Project\src\Main.java"));
    }
    #[test]
    fn relative_paths_warnings_and_columns() {
        let root = std::env::current_dir().unwrap();
        let d = parse(&root, "src/Main.java:3:8: warning: deprecated API").unwrap();
        assert_eq!(d.path, root.join("src/Main.java"));
        assert_eq!(d.line, 3);
        assert!(d.warning);
        assert!(parse(&root, "BUILD FAILED in 1s").is_none());
        assert!(parse(&root, "Main.java:0: error: bad").is_none());
        assert!(parse(&root, "Main.java:3: note: message").is_none());
    }
}
