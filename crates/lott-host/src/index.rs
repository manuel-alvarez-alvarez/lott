//! File index, gitignore matching, pasted path inspection, and submit-time
//! mention resolution for the `prompt-attachments` capability.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use lott_core::attachments::{
    self, INDEX_LIMIT, IndexEntry, MentionResolution, MentionTarget, PastedPathOutcome,
};
use lott_core::settings::Embed;

use crate::Environment;

/// Result of walking the run directory and additional directories.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexBuild {
    pub entries: Vec<IndexEntry>,
    pub at_limit: bool,
}

/// Number of entries per incremental batch sent during an index build.
const BATCH_SIZE: usize = 512;

/// Build the file index for `run_dir` and `additional_dirs`, applying
/// `.gitignore`, `.ignore`, `.git/info/exclude`, git parent rules up to the
/// repository root, and the global git ignore file. Stops at [`INDEX_LIMIT`].
pub fn build_file_index(
    run_dir: &Path,
    additional_dirs: &[PathBuf],
    env: &Environment,
    on_batch: impl FnMut(Vec<IndexEntry>),
) -> IndexBuild {
    build_file_index_with_limit(run_dir, additional_dirs, env, INDEX_LIMIT, on_batch)
}

/// Same as [`build_file_index`] with an explicit entry limit (for tests).
pub fn build_file_index_with_limit(
    run_dir: &Path,
    additional_dirs: &[PathBuf],
    env: &Environment,
    limit: usize,
    mut on_batch: impl FnMut(Vec<IndexEntry>),
) -> IndexBuild {
    let global_rules = load_global_ignore(env);
    let mut entries = Vec::new();
    let mut batch = Vec::new();
    let mut at_limit = false;

    if !run_dir.as_os_str().is_empty() && is_real_dir(run_dir) {
        let mut rules = base_rules_for_root(run_dir, &global_rules);
        walk_dir(
            run_dir,
            run_dir,
            false,
            &mut rules,
            limit,
            &mut entries,
            &mut batch,
            &mut at_limit,
            &mut on_batch,
        );
    }

    for additional in additional_dirs {
        if at_limit {
            break;
        }
        if !additional.as_os_str().is_empty() && is_real_dir(additional) {
            let mut rules = base_rules_for_root(additional, &global_rules);
            walk_dir(
                additional,
                additional,
                true,
                &mut rules,
                limit,
                &mut entries,
                &mut batch,
                &mut at_limit,
                &mut on_batch,
            );
        }
    }

    if !batch.is_empty() {
        on_batch(batch);
    }

    IndexBuild { entries, at_limit }
}

/// Read the entries of one directory identified by `dir_prefix` (ending with
/// `/`) when the index is at [`INDEX_LIMIT`]. Applies ignore rules and excludes
/// symbolic links and `.git`.
pub fn read_directory_at_limit(
    run_dir: &Path,
    additional_dirs: &[PathBuf],
    dir_prefix: &str,
    env: &Environment,
) -> Vec<IndexEntry> {
    let trimmed = dir_prefix.trim_end_matches('/');
    if trimmed.is_empty() {
        return Vec::new();
    }
    let (root, target, absolute_display) = if trimmed.starts_with('/') {
        let target = PathBuf::from(trimmed);
        let Some(root) = additional_dirs
            .iter()
            .find(|add| !add.as_os_str().is_empty() && target.starts_with(add))
        else {
            return Vec::new();
        };
        (root.as_path(), target, true)
    } else {
        if run_dir.as_os_str().is_empty() {
            return Vec::new();
        }
        let rel = Path::new(trimmed);
        if rel.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            return Vec::new();
        }
        (run_dir, run_dir.join(rel), false)
    };

    // Reject `.git` or any symlink along the chain from `root` to `target`.
    let Ok(rel_chain) = target.strip_prefix(root) else {
        return Vec::new();
    };
    let mut cursor = root.to_path_buf();
    let global_rules = load_global_ignore(env);
    let mut rules = base_rules_for_root(root, &global_rules);
    load_dir_ignores(root, &mut rules);

    for comp in rel_chain.components() {
        let Component::Normal(name) = comp else {
            return Vec::new();
        };
        if name == ".git" {
            return Vec::new();
        }
        cursor.push(name);
        let Ok(meta) = fs::symlink_metadata(&cursor) else {
            return Vec::new();
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Vec::new();
        }
        let rel_str = rel_forward_slash(&cursor, root);
        if is_ignored(&rules, &cursor, &rel_str, true) {
            return Vec::new();
        }
        load_dir_ignores(&cursor, &mut rules);
    }

    let Ok(read_dir) = fs::read_dir(&target) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for entry in read_dir.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let is_dir = ft.is_dir();
        if !is_dir && !ft.is_file() {
            continue;
        }
        let name = entry.file_name();
        if name == ".git" {
            continue;
        }
        let entry_path = entry.path();
        let rel_str = rel_forward_slash(&entry_path, root);
        if is_ignored(&rules, &entry_path, &rel_str, is_dir) {
            continue;
        }
        let hidden = attachments::is_hidden_path(&rel_str);
        let mut display = if absolute_display {
            entry_path.to_string_lossy().into_owned()
        } else {
            rel_str
        };
        if is_dir && !display.ends_with('/') {
            display.push('/');
        }
        entries.push(IndexEntry {
            path: display,
            absolute_path: entry_path,
            is_dir,
            hidden,
        });
    }
    entries
}

/// Resolve one [`MentionTarget`] on disk at submit time.
pub fn resolve_mention_target(
    target: &MentionTarget,
    embed: Embed,
    embed_max_bytes: u64,
    can_embed: bool,
) -> MentionResolution {
    let meta = match fs::metadata(&target.absolute_path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return MentionResolution::NotFound,
        Err(_) => {
            return MentionResolution::Link {
                name: target.display_path.clone(),
                uri: attachments::file_uri(&target.absolute_path, target.is_dir),
                size: None,
                mime_type: attachments::mime_for_path(&target.absolute_path).map(str::to_owned),
            };
        }
    };

    if meta.is_dir() {
        let name = if target.display_path.ends_with('/') {
            target.display_path.clone()
        } else {
            format!("{}/", target.display_path)
        };
        return MentionResolution::Directory {
            name,
            uri: attachments::file_uri(&target.absolute_path, true),
        };
    }

    let size = meta.len();
    let uri = attachments::file_uri(&target.absolute_path, false);
    let mime_type = attachments::mime_for_path(&target.absolute_path).map(str::to_owned);

    if embed == Embed::Auto
        && can_embed
        && meta.is_file()
        && size <= embed_max_bytes
        && let Ok(bytes) = fs::read(&target.absolute_path)
        && bytes.len() as u64 <= embed_max_bytes
        && let Ok(text) = String::from_utf8(bytes)
    {
        return MentionResolution::Embedded {
            uri,
            mime_type,
            text,
        };
    }

    MentionResolution::Link {
        name: target.display_path.clone(),
        uri,
        size: Some(size),
        mime_type,
    }
}

/// Inspect a cleaned pasted path on disk. Detects supported images by magic
/// bytes and avoids reading huge files into memory when over `max_image_bytes`.
pub fn inspect_pasted_path(raw: &str, path: &Path, max_image_bytes: u64) -> PastedPathOutcome {
    let Ok(meta) = fs::metadata(path) else {
        return PastedPathOutcome::NotFound {
            raw: raw.to_owned(),
        };
    };
    if meta.is_dir() {
        return PastedPathOutcome::File {
            raw: raw.to_owned(),
            path: path.to_path_buf(),
            is_dir: true,
        };
    }
    if meta.is_file()
        && let Ok(mut file) = File::open(path)
    {
        let mut header = [0u8; 12];
        if let Ok(n) = read_up_to(&mut file, &mut header)
            && let Some(mime) = attachments::detect_image_mime(&header[..n])
        {
            let size = meta.len();
            if size <= max_image_bytes
                && let Ok(bytes) = fs::read(path)
            {
                let actual = bytes.len() as u64;
                if actual <= max_image_bytes {
                    return PastedPathOutcome::Image {
                        mime_type: mime.to_owned(),
                        size: actual,
                        data: Some(bytes.into()),
                    };
                }
                return PastedPathOutcome::Image {
                    mime_type: mime.to_owned(),
                    size: actual,
                    data: None,
                };
            }
            return PastedPathOutcome::Image {
                mime_type: mime.to_owned(),
                size,
                data: None,
            };
        }
    }
    PastedPathOutcome::File {
        raw: raw.to_owned(),
        path: path.to_path_buf(),
        is_dir: false,
    }
}

fn read_up_to(file: &mut File, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match file.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(filled)
}

fn is_real_dir(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_dir())
}

#[allow(clippy::too_many_arguments)]
fn walk_dir(
    root: &Path,
    dir: &Path,
    absolute_display: bool,
    rules: &mut Vec<IgnoreRule>,
    limit: usize,
    entries: &mut Vec<IndexEntry>,
    batch: &mut Vec<IndexEntry>,
    at_limit: &mut bool,
    on_batch: &mut impl FnMut(Vec<IndexEntry>),
) {
    if *at_limit {
        return;
    }
    let saved_len = rules.len();
    load_dir_ignores(dir, rules);

    let Ok(read_dir) = fs::read_dir(dir) else {
        rules.truncate(saved_len);
        return;
    };

    let mut subdirs = Vec::new();
    for entry in read_dir.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let is_dir = ft.is_dir();
        if !is_dir && !ft.is_file() {
            continue;
        }
        let name = entry.file_name();
        if name == ".git" {
            continue;
        }
        let entry_path = entry.path();
        let rel_str = rel_forward_slash(&entry_path, root);
        if is_ignored(rules, &entry_path, &rel_str, is_dir) {
            continue;
        }
        if entries.len() >= limit {
            *at_limit = true;
            rules.truncate(saved_len);
            return;
        }
        let hidden = attachments::is_hidden_path(&rel_str);
        let mut display = if absolute_display {
            entry_path.to_string_lossy().into_owned()
        } else {
            rel_str
        };
        if is_dir && !display.ends_with('/') {
            display.push('/');
        }
        let item = IndexEntry {
            path: display,
            absolute_path: entry_path.clone(),
            is_dir,
            hidden,
        };
        entries.push(item.clone());
        batch.push(item);
        if batch.len() >= BATCH_SIZE {
            on_batch(std::mem::take(batch));
        }
        if is_dir {
            subdirs.push(entry_path);
        }
    }

    for subdir in subdirs {
        if *at_limit {
            break;
        }
        walk_dir(
            root,
            &subdir,
            absolute_display,
            rules,
            limit,
            entries,
            batch,
            at_limit,
            on_batch,
        );
    }

    rules.truncate(saved_len);
}

#[derive(Clone, Debug)]
struct IgnoreRule {
    /// Directory containing the ignore file. `None` for the global ignore file.
    base_dir: Option<PathBuf>,
    negated: bool,
    dir_only: bool,
    anchored: bool,
    pattern: String,
}

fn load_global_ignore(env: &Environment) -> Vec<IgnoreRule> {
    let Some(path) = find_global_ignore_path(env) else {
        return Vec::new();
    };
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_ignore_rules(&content, None)
}

fn find_global_ignore_path(env: &Environment) -> Option<PathBuf> {
    if let Some(configured) = read_git_excludes_file(env) {
        return Some(configured);
    }
    if let Some(xdg) = env.path("XDG_CONFIG_HOME")
        && !xdg.as_os_str().is_empty()
    {
        return Some(xdg.join("git/ignore"));
    }
    env.path("HOME").map(|home| home.join(".config/git/ignore"))
}

fn read_git_excludes_file(env: &Environment) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(global) = env.path("GIT_CONFIG_GLOBAL")
        && !global.as_os_str().is_empty()
    {
        candidates.push(global);
    } else {
        if let Some(home) = env.path("HOME") {
            candidates.push(home.join(".gitconfig"));
        }
        if let Some(xdg) = env.path("XDG_CONFIG_HOME")
            && !xdg.as_os_str().is_empty()
        {
            candidates.push(xdg.join("git/config"));
        } else if let Some(home) = env.path("HOME") {
            candidates.push(home.join(".config/git/config"));
        }
    }
    for candidate in candidates {
        let Ok(content) = fs::read_to_string(&candidate) else {
            continue;
        };
        if let Some(raw) = parse_gitconfig_excludes_file(&content) {
            return Some(expand_tilde(&raw, env));
        }
    }
    None
}

fn parse_gitconfig_excludes_file(content: &str) -> Option<String> {
    let mut in_core = false;
    let mut result = None;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(section) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            in_core = section.trim().eq_ignore_ascii_case("core");
            continue;
        }
        if in_core
            && let Some((key, value)) = line.split_once('=')
            && key.trim().eq_ignore_ascii_case("excludesfile")
        {
            let value = value.trim().trim_matches('"').trim_matches('\'');
            if !value.is_empty() {
                result = Some(value.to_owned());
            }
        }
    }
    result
}

fn expand_tilde(path: &str, env: &Environment) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = env.path("HOME")
    {
        return home.join(rest);
    }
    PathBuf::from(path)
}

fn base_rules_for_root(root: &Path, global_rules: &[IgnoreRule]) -> Vec<IgnoreRule> {
    let mut rules = global_rules.to_vec();
    if let Some((repo_root, git_dir)) = find_git_root(root) {
        if let Ok(content) = fs::read_to_string(git_dir.join("info/exclude")) {
            rules.extend(parse_ignore_rules(&content, Some(repo_root.clone())));
        }
        // Load `.gitignore` and `.ignore` from `repo_root` down to parent of `root`.
        if let Ok(rel) = root.strip_prefix(&repo_root) {
            let mut ancestor = repo_root;
            let comps: Vec<_> = rel.components().collect();
            for comp in comps {
                load_dir_ignores(&ancestor, &mut rules);
                ancestor.push(comp);
            }
        }
    }
    rules
}

fn find_git_root(start: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut current = Some(start);
    while let Some(dir) = current {
        let dot_git = dir.join(".git");
        if let Ok(meta) = fs::symlink_metadata(&dot_git) {
            if meta.is_dir() {
                return Some((dir.to_path_buf(), dot_git));
            }
            if meta.is_file()
                && let Ok(text) = fs::read_to_string(&dot_git)
                && let Some(rest) = text.lines().next().and_then(|l| l.strip_prefix("gitdir:"))
            {
                let raw = Path::new(rest.trim());
                let resolved = if raw.is_absolute() {
                    raw.to_path_buf()
                } else {
                    dir.join(raw)
                };
                return Some((dir.to_path_buf(), resolved));
            }
        }
        current = dir.parent();
    }
    None
}

fn load_dir_ignores(dir: &Path, rules: &mut Vec<IgnoreRule>) {
    for filename in [".gitignore", ".ignore"] {
        if let Ok(content) = fs::read_to_string(dir.join(filename)) {
            rules.extend(parse_ignore_rules(&content, Some(dir.to_path_buf())));
        }
    }
}

fn parse_ignore_rules(content: &str, base_dir: Option<PathBuf>) -> Vec<IgnoreRule> {
    let mut rules = Vec::new();
    for raw in content.lines() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let line = trim_trailing_unescaped_spaces(line);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (negated, rest) = if let Some(rest) = line.strip_prefix('!') {
            (true, rest)
        } else {
            (false, line)
        };
        if rest.is_empty() {
            continue;
        }
        let (dir_only, rest) = if let Some(stripped) = strip_trailing_unescaped_slash(rest) {
            (true, stripped)
        } else {
            (false, rest)
        };
        if rest.is_empty() {
            continue;
        }
        let anchored = rest.contains('/');
        let pattern = rest.strip_prefix('/').unwrap_or(rest).to_owned();
        rules.push(IgnoreRule {
            base_dir: base_dir.clone(),
            negated,
            dir_only,
            anchored,
            pattern,
        });
    }
    rules
}

fn trim_trailing_unescaped_spaces(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b' ' {
        let mut backslashes = 0;
        let mut j = end - 1;
        while j > 0 && bytes[j - 1] == b'\\' {
            backslashes += 1;
            j -= 1;
        }
        if backslashes % 2 == 1 {
            break;
        }
        end -= 1;
    }
    &line[..end]
}

fn strip_trailing_unescaped_slash(line: &str) -> Option<&str> {
    let rest = line.strip_suffix('/')?;
    let backslashes = rest
        .as_bytes()
        .iter()
        .rev()
        .take_while(|&&b| b == b'\\')
        .count();
    (backslashes % 2 == 0).then_some(rest)
}

fn rel_forward_slash(path: &Path, base: &Path) -> String {
    let rel = path.strip_prefix(base).unwrap_or(path);
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn is_ignored(rules: &[IgnoreRule], abs_path: &Path, rel_from_root: &str, is_dir: bool) -> bool {
    let basename = abs_path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    let mut ignored = false;
    for rule in rules {
        if rule.dir_only && !is_dir {
            continue;
        }
        let matched = if rule.anchored {
            match &rule.base_dir {
                Some(base) => match abs_path.strip_prefix(base) {
                    Ok(rel) => {
                        let rel_str = rel
                            .components()
                            .map(|c| c.as_os_str().to_string_lossy())
                            .collect::<Vec<_>>()
                            .join("/");
                        glob_match(&rule.pattern, &rel_str)
                    }
                    Err(_) => false,
                },
                None => glob_match(&rule.pattern, rel_from_root),
            }
        } else {
            if let Some(base) = &rule.base_dir
                && !abs_path.starts_with(base)
            {
                continue;
            }
            glob_match(&rule.pattern, &basename)
        };
        if matched {
            ignored = !rule.negated;
        }
    }
    ignored
}

/// Match a gitignore glob pattern against `text`.
fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    glob_match_slice(&p, &t)
}

fn glob_match_slice(p: &[char], t: &[char]) -> bool {
    if p.is_empty() {
        return t.is_empty();
    }
    // `**/` matches zero or more path segments.
    if p.len() >= 3 && p[0] == '*' && p[1] == '*' && p[2] == '/' {
        if glob_match_slice(&p[3..], t) {
            return true;
        }
        for i in 0..t.len() {
            if t[i] == '/' && glob_match_slice(&p[3..], &t[i + 1..]) {
                return true;
            }
        }
        return false;
    }
    // Trailing `**` matches anything (including `/`).
    if p == ['*', '*'] {
        return true;
    }
    // `/**` at end matches `/` followed by anything.
    if p == ['/', '*', '*'] {
        return t.first() == Some(&'/');
    }
    match p[0] {
        '\\' => {
            let Some(&lit) = p.get(1) else {
                return t == ['\\'];
            };
            t.first() == Some(&lit) && glob_match_slice(&p[2..], &t[1..])
        }
        '*' => {
            // Single `*` matches 0+ chars except `/`.
            if glob_match_slice(&p[1..], t) {
                return true;
            }
            if let Some(&ch) = t.first()
                && ch != '/'
            {
                return glob_match_slice(p, &t[1..]);
            }
            false
        }
        '?' => {
            if let Some(&ch) = t.first()
                && ch != '/'
            {
                return glob_match_slice(&p[1..], &t[1..]);
            }
            false
        }
        '[' => {
            if let Some((end, matched_class)) = match_char_class(&p[1..], t.first().copied()) {
                return matched_class && glob_match_slice(&p[1 + end + 1..], &t[1..]);
            }
            t.first() == Some(&'[') && glob_match_slice(&p[1..], &t[1..])
        }
        c => t.first() == Some(&c) && glob_match_slice(&p[1..], &t[1..]),
    }
}

fn match_char_class(p: &[char], candidate: Option<char>) -> Option<(usize, bool)> {
    let ch = candidate?;
    if ch == '/' {
        let close = p.iter().position(|&c| c == ']')?;
        return Some((close, false));
    }
    let mut i = 0;
    let negated = matches!(p.first(), Some('!' | '^'));
    if negated {
        i += 1;
    }
    let mut matched = false;
    while i < p.len() {
        if p[i] == ']' && i > usize::from(negated) {
            return Some((i, if negated { !matched } else { matched }));
        }
        let start = p[i];
        if i + 2 < p.len() && p[i + 1] == '-' && p[i + 2] != ']' {
            let end = p[i + 2];
            if start <= ch && ch <= end {
                matched = true;
            }
            i += 3;
        } else {
            if ch == start {
                matched = true;
            }
            i += 1;
        }
    }
    None
}
