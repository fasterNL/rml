use clap_complete::engine::CompletionCandidate;
use std::ffi::OsStr;
use std::path::Path;

/// Return installed Minecraft version IDs matching the current shell word.
pub fn installed_versions_in(versions_dir: &Path, current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    let Ok(entries) = std::fs::read_dir(versions_dir) else {
        return Vec::new();
    };

    let mut versions = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| {
            let id = entry.file_name();
            let id_str = id.to_str()?;
            (id_str.starts_with(prefix.as_ref())
                && entry.path().join(format!("{id_str}.json")).is_file())
            .then(|| id_str.to_owned())
        })
        .collect::<Vec<_>>();
    versions.sort();
    versions.dedup();
    versions.into_iter().map(CompletionCandidate::new).collect()
}

pub fn installed_versions(current: &OsStr) -> Vec<CompletionCandidate> {
    let Ok(paths) = rmlib::core::config::Paths::load() else {
        return Vec::new();
    };
    installed_versions_in(&paths.versions_pathbuf(), current)
}

pub fn java_runtimes(current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    let Ok(paths) = rmlib::core::config::Paths::load() else {
        return Vec::new();
    };
    rmlib::core::java::available_java(&paths.runtime_pathbuf())
        .into_iter()
        .filter(|java| java.name.starts_with(prefix.as_ref()))
        .map(|java| CompletionCandidate::new(java.name))
        .collect()
}

pub fn managed_java_runtimes(current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    let Ok(paths) = rmlib::core::config::Paths::load() else {
        return Vec::new();
    };
    rmlib::core::java::available_java(&paths.runtime_pathbuf())
        .into_iter()
        .filter(|java| {
            java.kind == rmlib::core::java::JavaKind::Managed
                && java.name.starts_with(prefix.as_ref())
        })
        .map(|java| CompletionCandidate::new(java.name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_only_installed_version_directories_matching_prefix() {
        let temp = tempfile::tempdir().unwrap();
        for id in ["1.20.1", "1.20.4", "1.21"] {
            let dir = temp.path().join(id);
            std::fs::create_dir(&dir).unwrap();
            std::fs::write(dir.join(format!("{id}.json")), "{}").unwrap();
        }
        std::fs::create_dir(temp.path().join("1.20.99")).unwrap();

        let actual = installed_versions_in(temp.path(), OsStr::new("1.20"))
            .into_iter()
            .map(|candidate| candidate.get_value().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(actual, ["1.20.1", "1.20.4"]);
    }
}
