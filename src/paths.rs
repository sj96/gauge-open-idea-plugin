//! Paths as the IDE hands them to plugins: absolute, with `/` on every platform.

/// `path` with `/` separators and no trailing one.
pub fn normalize(path: &str) -> String {
    let path = path.replace('\\', "/");
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() && path.starts_with('/') { "/".to_owned() } else { trimmed.to_owned() }
}

/// `path` relative to `base` (`""` for `base` itself), when it is inside it. Everything is
/// inside the empty base.
pub fn relative<'a>(base: &str, path: &'a str) -> Option<&'a str> {
    if base.is_empty() {
        return Some(path);
    }
    let rest = path.strip_prefix(base)?;
    if rest.is_empty() { Some("") } else { rest.strip_prefix('/') }
}

pub fn join(base: &str, relative: &str) -> String {
    match (base.is_empty(), relative.is_empty()) {
        (true, _) => relative.to_owned(),
        (_, true) => base.to_owned(),
        _ => format!("{}/{relative}", base.trim_end_matches('/')),
    }
}

/// The directory of `path` (`""` for a bare name).
pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(directory, _)| directory)
}

pub fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The extension of `path`, without the dot (`""` when it has none).
pub fn extension(path: &str) -> &str {
    name(path).rsplit_once('.').map_or("", |(_, extension)| extension)
}

/// A relative path as a setting gives it (`./specs/`, ` specs `) in its plain form (`specs`).
/// `None` for a path that leaves its base or is absolute.
pub fn clean(relative: &str) -> Option<String> {
    let path = relative.trim().replace('\\', "/");
    if path.starts_with('/') || path.as_bytes().get(1) == Some(&b':') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// Whether `path` is `directory` or inside it; everything is inside `""`.
pub fn is_within(directory: &str, path: &str) -> bool {
    relative(directory, path).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths() {
        assert_eq!(normalize("C:\\a\\b\\"), "C:/a/b");
        assert_eq!(normalize("/"), "/");
        assert_eq!(relative("/p", "/p/a/b.spec"), Some("a/b.spec"));
        assert_eq!(relative("/p", "/p"), Some(""));
        assert_eq!(relative("/p", "/pq/a"), None);
        assert_eq!(relative("", "a/b"), Some("a/b"));
        assert_eq!(join("/p", "a"), "/p/a");
        assert_eq!(join("", "a"), "a");
        assert_eq!(join("/p", ""), "/p");
        assert_eq!(parent("a/b/c.spec"), "a/b");
        assert_eq!(parent("c.spec"), "");
        assert_eq!(name("a/b/c.spec"), "c.spec");
        assert_eq!(extension("a.b/c.tar.gz"), "gz");
        assert_eq!(extension("a.b/c"), "");
        assert!(is_within("specs", "specs/a.spec") && is_within("", "x") && !is_within("specs", "specs2/a"));
    }

    #[test]
    fn cleaned_settings() {
        assert_eq!(clean(" ./specs/ ").as_deref(), Some("specs"));
        assert_eq!(clean("a/./b/../c").as_deref(), Some("a/c"));
        assert_eq!(clean(".").as_deref(), Some(""));
        assert_eq!(clean("../outside"), None);
        assert_eq!(clean("/abs"), None);
        assert_eq!(clean("C:\\abs"), None);
    }
}
