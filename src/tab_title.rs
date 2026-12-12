pub fn matches(title: &str, name: &str) -> bool {
    fn normalize(value: &str) -> String {
        value
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }
    let title = normalize(title);
    let name = normalize(name);
    !name.is_empty() && title == name
}

#[cfg(any(windows, test))]
pub fn distinctive(title: &str) -> bool {
    let title = title.trim().to_ascii_lowercase();
    !title.is_empty()
        && !title.contains(".exe")
        && !matches!(
            title.as_str(),
            "claude"
                | "claude code"
                | "powershell"
                | "windows powershell"
                | "command prompt"
                | "cmd"
                | "warp"
                | "terminal"
                | "windows terminal"
                | "bash"
                | "zsh"
                | "wsl"
                | "ubuntu"
        )
}

pub fn unique<T>(mut candidates: impl Iterator<Item = T>) -> Option<T> {
    let first = candidates.next()?;
    candidates.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_console_labels_are_not_used_as_session_evidence() {
        assert!(!distinctive(" Windows PowerShell "));
        assert!(!distinctive(r"C:\Windows\System32\cmd.exe"));
        assert!(!distinctive("Claude Code"));
        assert!(distinctive("Release review"));
    }

    #[test]
    fn matches_named_tabs_without_guessing_a_prefix_or_duplicate() {
        let labels = ["Tests", "Release Review", "Review from Windows"];
        assert_eq!(
            unique(
                labels
                    .into_iter()
                    .filter(|title| matches(title, " release   review "))
            ),
            Some("Release Review")
        );
        assert!(!matches("Release Reviewer", "Release Review"));
        assert!(unique(
            ["Review", "Review"]
                .into_iter()
                .filter(|title| matches(title, "review"))
        )
        .is_none());
    }
}
