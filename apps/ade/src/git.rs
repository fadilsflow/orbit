use std::{
    collections::HashMap,
    ffi::OsStr,
    fs::{self, DirBuilder, OpenOptions},
    io::Read,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
    process::Command,
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};

use crate::{domain::Project, process::bounded};

#[derive(Clone, Debug)]
pub struct Worktree {
    pub path: PathBuf,
    pub branch: Option<String>,
    pub primary: bool,
    pub locked: bool,
}

#[derive(Clone, Debug)]
pub struct GitFile {
    pub path: String,
    pub staged: char,
    pub unstaged: char,
    pub staged_additions: usize,
    pub staged_deletions: usize,
    pub unstaged_additions: usize,
    pub unstaged_deletions: usize,
}

impl GitFile {
    pub fn has_staged_changes(&self) -> bool {
        !matches!(self.staged, ' ' | '?' | 'U') && !self.is_conflicted()
    }

    pub fn is_conflicted(&self) -> bool {
        matches!(
            (self.staged, self.unstaged),
            ('D', 'D' | 'U') | ('A', 'U') | ('U', 'D' | 'A' | 'U') | ('A', 'A')
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub repository: bool,
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub committed_files: Vec<CommittedFile>,
    pub branches: Vec<String>,
    pub files: Vec<GitFile>,
    pub worktrees: Vec<Worktree>,
}

#[derive(Clone, Debug)]
pub struct CommittedFile {
    pub path: String,
    pub additions: usize,
    pub deletions: usize,
}

fn git(cwd: &Path, args: &[&str]) -> Result<String> {
    let mut command = Command::new("/usr/bin/git");
    command
        .current_dir(cwd)
        .env_clear()
        .envs(
            crate::agent::environment()
                .filter(|(key, _)| !key.to_string_lossy().starts_with("GIT_")),
        )
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("LC_ALL", "C")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "--literal-pathspecs",
        ])
        .args(args);
    let result = bounded(&mut command, Duration::from_secs(8), 1024 * 1024)
        .context("Git operation failed")?;
    if !result.status.success() {
        let message = String::from_utf8_lossy(&result.stderr);
        bail!(
            "{}",
            if message.trim().is_empty() {
                "Git operation failed"
            } else {
                message.trim()
            }
        );
    }
    String::from_utf8(result.stdout).context("Git output contained a non-UTF-8 path")
}

pub fn canonical_folder(path: &Path) -> Result<PathBuf> {
    ensure!(path.is_absolute(), "Enter an absolute folder path");
    let folder = path
        .canonicalize()
        .context("The folder does not exist or cannot be accessed")?;
    ensure!(folder.is_dir(), "Select a folder");
    Ok(folder)
}

fn repo_at(root: &Path) -> Result<bool> {
    match git(root, &["rev-parse", "--show-toplevel"]) {
        Ok(path) => Ok(Path::new(path.trim_end()).canonicalize()? == root),
        Err(error) if error.to_string().contains("not a git repository") => Ok(false),
        Err(error) => Err(error),
    }
}

pub fn worktrees(root: &Path) -> Result<Vec<Worktree>> {
    if !repo_at(root)? {
        return Ok(Vec::new());
    }
    let raw = git(root, &["worktree", "list", "--porcelain", "-z"])?;
    Ok(raw
        .split("\0\0")
        .enumerate()
        .filter_map(|(index, entry)| {
            let fields: Vec<_> = entry.split('\0').collect();
            let path = fields
                .iter()
                .find_map(|field| field.strip_prefix("worktree "))?;
            if fields
                .iter()
                .any(|field| *field == "bare" || field.starts_with("prunable"))
            {
                return None;
            }
            Some(Worktree {
                path: path.into(),
                primary: index == 0,
                branch: fields
                    .iter()
                    .find_map(|field| field.strip_prefix("branch refs/heads/"))
                    .map(str::to_owned),
                locked: fields
                    .iter()
                    .any(|field| *field == "locked" || field.starts_with("locked ")),
            })
        })
        .collect())
}

pub fn checkout(project: &Project, scope: Option<&Path>) -> Result<PathBuf> {
    let root = canonical_folder(&project.path)?;
    ensure!(
        root == project.path,
        "The registered project folder changed on disk"
    );
    let Some(path) = scope.filter(|path| *path != root) else {
        return Ok(root);
    };
    ensure!(
        worktrees(&root)?.iter().any(|tree| tree.path == path),
        "The path is outside the registered worktrees"
    );
    let current = canonical_folder(path)?;
    ensure!(
        current == path && repo_at(&current)?,
        "The worktree folder changed on disk"
    );
    let common = |dir: &Path| -> Result<PathBuf> {
        Ok(Path::new(
            git(
                dir,
                &["rev-parse", "--path-format=absolute", "--git-common-dir"],
            )?
            .trim_end(),
        )
        .canonicalize()?)
    };
    ensure!(
        common(&root)? == common(&current)?,
        "The worktree belongs to another repository"
    );
    Ok(current)
}

pub fn scoped_folder(checkout: &Path, path: &Path) -> Result<PathBuf> {
    let current = canonical_folder(path)?;
    ensure!(
        current == path && current.starts_with(checkout),
        "The working directory is outside the checkout"
    );
    Ok(current)
}

pub fn branch(path: &Path) -> Result<Option<String>> {
    if !repo_at(path)? {
        return Ok(None);
    }
    let branch = git(path, &["branch", "--show-current"])?.trim().to_owned();
    Ok((!branch.is_empty()).then_some(branch))
}

pub fn status(project: &Project, scope: Option<&Path>) -> Result<Status> {
    let dir = checkout(project, scope)?;
    if !repo_at(&dir)? {
        return Ok(Status::default());
    }
    let tracking = tracking(&dir)?;
    let committed_files = match tracking.as_ref() {
        Some((upstream, ahead, _)) if *ahead > 0 => committed_files(&dir, upstream)?,
        _ => Vec::new(),
    };
    Ok(Status {
        repository: true,
        branch: branch(&dir)?,
        upstream: tracking.as_ref().map(|tracking| tracking.0.clone()),
        ahead: tracking.as_ref().map_or(0, |tracking| tracking.1),
        behind: tracking.as_ref().map_or(0, |tracking| tracking.2),
        committed_files,
        branches: branches(&dir)?,
        files: files(&dir)?,
        worktrees: worktrees(&project.path)?,
    })
}

fn committed_files(dir: &Path, upstream: &str) -> Result<Vec<CommittedFile>> {
    let range = format!("{upstream}..HEAD");
    let raw = git(dir, &["diff", "--numstat", "--no-renames", &range, "--"])?;
    Ok(raw
        .lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            let additions = fields.next()?;
            let deletions = fields.next()?;
            let path = fields.next()?;
            Some(CommittedFile {
                path: path.to_owned(),
                additions: additions.parse().unwrap_or_default(),
                deletions: deletions.parse().unwrap_or_default(),
            })
        })
        .collect())
}

pub fn committed_diff(project: &Project, scope: Option<&Path>, path: &str) -> Result<String> {
    let dir = checkout(project, scope)?;
    let Some((upstream, ahead, _)) = tracking(&dir)? else {
        bail!("The current branch has no upstream");
    };
    ensure!(ahead > 0, "There are no unpushed commits");
    ensure!(
        committed_files(&dir, &upstream)?
            .iter()
            .any(|file| file.path == path),
        "The file has no committed changes ahead of its upstream"
    );
    let range = format!("{upstream}..HEAD");
    git(
        &dir,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            &range,
            "--",
            path,
        ],
    )
}

fn tracking(dir: &Path) -> Result<Option<(String, usize, usize)>> {
    let status = git(
        dir,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "--untracked-files=no",
        ],
    )?;
    let mut upstream = None;
    let mut ahead = 0;
    let mut behind = 0;
    for line in status.lines() {
        if let Some(value) = line.strip_prefix("# branch.upstream ") {
            upstream = Some(value.to_owned());
        } else if let Some(value) = line.strip_prefix("# branch.ab ") {
            let mut counts = value.split_whitespace();
            ahead = counts
                .next()
                .and_then(|count| count.strip_prefix('+'))
                .and_then(|count| count.parse().ok())
                .unwrap_or_default();
            behind = counts
                .next()
                .and_then(|count| count.strip_prefix('-'))
                .and_then(|count| count.parse().ok())
                .unwrap_or_default();
        }
    }
    Ok(upstream.map(|upstream| (upstream, ahead, behind)))
}

pub fn branches(dir: &Path) -> Result<Vec<String>> {
    let raw = git(dir, &["branch", "--format=%(refname:short)"])?;
    Ok(raw
        .lines()
        .map(str::trim)
        .filter(|branch| !branch.is_empty())
        .map(str::to_owned)
        .collect())
}

pub fn switch_branch(project: &Project, scope: Option<&Path>, name: &str) -> Result<()> {
    let dir = checkout(project, scope)?;
    ensure!(
        branches(&dir)?.iter().any(|branch| branch == name),
        "Branch is unavailable"
    );
    git(&dir, &["switch", name])?;
    Ok(())
}

fn files(dir: &Path) -> Result<Vec<GitFile>> {
    let staged_stats = numstat(dir, true)?;
    let unstaged_stats = numstat(dir, false)?;
    Ok(git(
        dir,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--no-renames",
            "--ignore-submodules=all",
        ],
    )?
    .split('\0')
    .filter_map(|entry| {
        let mut fields = entry.chars();
        let staged = fields.next()?;
        let unstaged = fields.next()?;
        (fields.next() == Some(' ')).then(|| GitFile {
            path: fields.as_str().into(),
            staged,
            unstaged,
            staged_additions: staged_stats.get(fields.as_str()).map_or(0, |stats| stats.0),
            staged_deletions: staged_stats.get(fields.as_str()).map_or(0, |stats| stats.1),
            unstaged_additions: unstaged_stats
                .get(fields.as_str())
                .map_or(0, |stats| stats.0),
            unstaged_deletions: unstaged_stats
                .get(fields.as_str())
                .map_or(0, |stats| stats.1),
        })
    })
    .collect())
}

fn numstat(dir: &Path, staged: bool) -> Result<HashMap<String, (usize, usize)>> {
    let mut args = vec!["diff", "--numstat", "--no-renames"];
    if staged {
        args.push("--cached");
    }
    args.push("--");
    Ok(git(dir, &args)?
        .lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            let additions = fields.next()?.parse().ok()?;
            let deletions = fields.next()?.parse().ok()?;
            Some((fields.next()?.to_owned(), (additions, deletions)))
        })
        .collect())
}

pub fn create_worktree(project: &Project, data: &Path, name: &str, base: &str) -> Result<PathBuf> {
    ensure!(
        !name.is_empty()
            && name.len() <= 64
            && name.as_bytes()[0].is_ascii_alphanumeric()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)),
        "Use letters, numbers, hyphens or underscores in the worktree name"
    );
    let dir = checkout(project, None)?;
    ensure!(repo_at(&dir)?, "The project folder is not a Git repository");
    let base = if base.trim().is_empty() {
        "HEAD"
    } else {
        base.trim()
    };
    let commit = git(
        &dir,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{base}^{{commit}}"),
        ],
    )?;
    let commit = commit.trim();
    ensure!(
        matches!(commit.len(), 40 | 64) && commit.bytes().all(|b| b.is_ascii_hexdigit()),
        "The base reference did not resolve to a commit"
    );
    let storage = data.join("worktrees");
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&storage)?;
    ensure!(
        storage.canonicalize()? == storage,
        "The worktree storage path changed on disk"
    );
    let path = storage.join(format!("{}-{name}", project.id));
    ensure!(
        path.parent() == Some(storage.as_path()),
        "Invalid worktree path"
    );
    ensure!(
        matches!(fs::symlink_metadata(&path), Err(error) if error.kind() == std::io::ErrorKind::NotFound),
        "The worktree destination exists or cannot be accessed"
    );
    git(
        &dir,
        &[
            "worktree",
            "add",
            "-b",
            &format!("orbit/{name}"),
            "--",
            crate::store::path_text(&path)?,
            commit,
        ],
    )?;
    Ok(path)
}

pub fn remove_worktree(project: &Project, path: &Path, force: bool) -> Result<()> {
    let checked = checkout(project, Some(path))?;
    let tree = worktrees(&project.path)?
        .into_iter()
        .find(|tree| tree.path == checked)
        .context("This worktree is unavailable")?;
    ensure!(
        !tree.primary && !tree.locked && tree.path != project.path,
        "Cannot remove a primary or locked worktree"
    );
    ensure!(
        force || files(&checked)?.is_empty(),
        "Worktree contains changes. Type discard to confirm force removal."
    );
    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.extend(["--", crate::store::path_text(&checked)?]);
    git(&project.path, &args)?;
    Ok(())
}

fn changed_file(dir: &Path, path: &str) -> Result<GitFile> {
    let relative = Path::new(path);
    ensure!(
        !path.is_empty()
            && !path.contains('\0')
            && !relative.is_absolute()
            && path
                .split(['/', '\\'])
                .all(|part| !matches!(part, "." | "..") && !part.eq_ignore_ascii_case(".git"))
            && relative
                .components()
                .all(|part| matches!(part, Component::Normal(_))),
        "Invalid repository file path"
    );
    files(dir)?
        .into_iter()
        .find(|file| file.path == path)
        .context("The file has no current changes")
}

pub fn stage(project: &Project, scope: Option<&Path>, path: &str, unstage: bool) -> Result<()> {
    let dir = checkout(project, scope)?;
    changed_file(&dir, path)?;
    if unstage {
        let has_head = match git(&dir, &["rev-parse", "--verify", "--quiet", "HEAD"]) {
            Ok(_) => true,
            Err(error) if error.to_string() == "Git operation failed" => false,
            Err(error) => return Err(error),
        };
        let args = if has_head {
            ["restore", "--staged", "--", path]
        } else {
            ["rm", "--cached", "--", path]
        };
        git(&dir, &args)?;
    } else {
        git(&dir, &["add", "--", path])?;
    }
    Ok(())
}

pub fn discard(project: &Project, scope: Option<&Path>, path: &str) -> Result<()> {
    let dir = checkout(project, scope)?;
    let file = changed_file(&dir, path)?;
    if file.staged == '?' {
        git(&dir, &["clean", "-f", "--", path])?;
    } else {
        git(&dir, &["restore", "--worktree", "--", path])?;
    }
    Ok(())
}

pub fn stage_all(project: &Project, scope: Option<&Path>) -> Result<()> {
    let dir = checkout(project, scope)?;
    ensure!(
        repo_at(&dir)?,
        "The selected folder is not a Git repository"
    );
    ensure!(
        !files(&dir)?.iter().any(GitFile::is_conflicted),
        "Resolve conflicted files individually before staging all changes"
    );
    git(&dir, &["add", "-A"])?;
    Ok(())
}

pub fn fetch(project: &Project, scope: Option<&Path>) -> Result<()> {
    let dir = checkout(project, scope)?;
    ensure!(
        repo_at(&dir)?,
        "The selected folder is not a Git repository"
    );
    git(&dir, &["fetch", "--prune"])?;
    Ok(())
}

pub fn push(project: &Project, scope: Option<&Path>) -> Result<()> {
    let dir = checkout(project, scope)?;
    ensure!(
        repo_at(&dir)?,
        "The selected folder is not a Git repository"
    );
    let Some((upstream, ahead, _)) = tracking(&dir)? else {
        bail!("Set an upstream branch before pushing");
    };
    ensure!(
        ahead > 0,
        "There are no local commits to push to {upstream}"
    );
    git(&dir, &["push"])?;
    Ok(())
}

pub fn commit(project: &Project, scope: Option<&Path>, message: &str) -> Result<()> {
    let message = message.trim();
    ensure!(!message.is_empty(), "Enter a commit message");
    let dir = checkout(project, scope)?;
    ensure!(
        repo_at(&dir)?,
        "The selected folder is not a Git repository"
    );
    let files = files(&dir)?;
    ensure!(
        !files.iter().any(GitFile::is_conflicted),
        "Resolve conflicted files before committing"
    );
    ensure!(
        files.iter().any(GitFile::has_staged_changes),
        "Stage at least one change before committing"
    );
    git(&dir, &["commit", "-m", message])?;
    Ok(())
}

pub fn diff(project: &Project, scope: Option<&Path>, path: &str, staged: bool) -> Result<String> {
    let dir = checkout(project, scope)?;
    let file = changed_file(&dir, path)?;
    if !staged && file.staged == '?' {
        const LIMIT: usize = 256 * 1024;
        let path = dir.join(path);
        if !fs::symlink_metadata(&path)?.is_file() || path.canonicalize()? != path {
            return Ok("Untracked link or special file".into());
        }
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)?;
        ensure!(file.metadata()?.is_file(), "Untracked file changed type");
        let mut data = Vec::new();
        file.take((LIMIT + 1) as u64).read_to_end(&mut data)?;
        ensure!(data.len() <= LIMIT, "Preview is limited to 256 KiB");
        if data.contains(&0) {
            return Ok("Binary file".into());
        }
        let name = path.file_name().and_then(OsStr::to_str).unwrap_or("file");
        let lines = String::from_utf8_lossy(&data);
        let count = lines.lines().count();
        let mut output = format!("--- /dev/null\n+++ {name}\n@@ -0,0 +1,{count} @@\n");
        for line in lines.lines() {
            output.push('+');
            output.push_str(line);
            output.push('\n');
        }
        return Ok(output);
    }
    let mut args = vec!["diff", "--no-ext-diff", "--no-textconv", "--no-color"];
    if staged {
        args.push("--cached");
    }
    args.extend(["--", path]);
    git(&dir, &args)
}
