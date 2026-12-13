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
    let plain = title
        .trim_start_matches(['✳', '✻', '✽', '✶', '✢', '✦', '⠂', '●'])
        .trim();
    let plain = plain
        .strip_suffix(" - claude code")
        .or_else(|| plain.strip_suffix(" — claude code"))
        .unwrap_or(plain);
    !name.is_empty() && (title == name || plain == name)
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

// Both the session and the target must have a unique label. Shared project
// directories are common, especially with multiple agents in one window.
pub fn one_to_one(names: &[&str], titles: &[&str]) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    for (i, name) in names.iter().enumerate() {
        if !distinctive(name)
            || names
                .iter()
                .filter(|other| matches(other, name) || matches(name, other))
                .take(2)
                .count()
                != 1
        {
            continue;
        }
        if let Some(j) = unique(
            titles
                .iter()
                .enumerate()
                .filter_map(|(j, title)| matches(title, name).then_some(j)),
        ) {
            pairs.push((i, j));
        }
    }
    pairs
}

#[test]
fn links_only_distinct_session_and_tab_pairs() {
    assert_eq!(
        one_to_one(
            &["Review", "Review", "Docs", "API", "Claude"],
            &["Review", "Docs", "API", "API", "Claude"]
        ),
        vec![(2, 1)]
    );
    assert_eq!(
        one_to_one(&["Auth", "Docs"], &["✳ Docs - Claude Code", "Auth"]),
        vec![(0, 1), (1, 0)]
    );
}
