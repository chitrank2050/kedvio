//! Recognition of linked Git worktrees from the contents of their `.git` file.

/// Upper bound for a `.git` file worth interpreting; longer files are not recognised.
pub(crate) const GIT_FILE_BYTES: usize = 8 * 1024;

/// Whether `.git` file contents point at a linked worktree (`<git dir>/worktrees/<name>`).
///
/// The decision is lexical so both workspace walks agree and neither reads outside its root.
/// Submodules live under `<git dir>/modules/<name>`, and their names may themselves contain
/// `worktrees`, so a `modules` component inside the Git directory always means "not a worktree".
pub(crate) fn is_linked_worktree(git_file: &[u8]) -> bool {
    if git_file.len() > GIT_FILE_BYTES {
        return false;
    }
    let Some(target) = git_file.strip_prefix(b"gitdir: ") else {
        return false;
    };
    let components: Vec<&[u8]> = target
        .trim_ascii_end()
        .split(|byte| *byte == b'/')
        .filter(|component| !component.is_empty() && *component != b".")
        .collect();
    let [.., owner, b"worktrees", _] = components.as_slice() else {
        return false;
    };
    // Bare repositories have no `.git` component; only their own name can then be checked.
    components
        .iter()
        .rposition(|component| *component == b".git")
        .map_or(*owner != b"modules", |git| {
            !components[git..].contains(&b"modules".as_slice())
        })
}

#[cfg(test)]
mod tests {
    use super::{GIT_FILE_BYTES, is_linked_worktree};

    #[test]
    fn recognises_linked_worktrees_only() {
        for linked in [
            "gitdir: /home/me/app/.git/worktrees/copy\n",
            "gitdir: /home/me/app/.git/worktrees/copy",
            "gitdir: /home/me/modules/app/.git/worktrees/copy\r\n",
            "gitdir: ../../../.git/worktrees/copy\n",
            "gitdir: /srv/app.git/worktrees/copy\n",
            "gitdir: ../worktrees/copy\n",
        ] {
            assert!(is_linked_worktree(linked.as_bytes()), "{linked}");
        }
        for other in [
            "",
            "not a git file",
            "gitdir: ",
            "gitdir: worktrees/copy",
            "gitdir: /home/me/app/.git",
            "gitdir: ../.git/modules/library\n",
            "gitdir: ../../.git/modules/worktrees/library\n",
            "gitdir: ../../../.git/modules/vendor/worktrees/library\n",
            "gitdir: /home/me/app/.git/worktrees/copy/modules/library\n",
            "gitdir: /home/me/app/.git/worktrees/copy/modules/worktrees/library\n",
            "gitdir: /srv/app.git/modules/worktrees/library\n",
        ] {
            assert!(!is_linked_worktree(other.as_bytes()), "{other}");
        }
        let long = format!(
            "gitdir: /{}.git/worktrees/copy",
            "a/".repeat(GIT_FILE_BYTES)
        );
        assert!(!is_linked_worktree(long.as_bytes()));
    }
}
