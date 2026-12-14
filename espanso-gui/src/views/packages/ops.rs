/*
 * This file is part of espanso.
 *
 * Copyright (C) 2019-2026 Federico Terzi and the espanso contributors
 *
 * espanso is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * espanso is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with espanso.  If not, see <https://www.gnu.org/licenses/>.
 */

use std::path::Path;

use espanso_package::{
    validate_package_name, Archiver, HubPackageInfo, PackageSpecifier, ProviderOptions,
    SaveOptions, StoredPackage,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstalledPackageSource {
    Hub,
    Git {
        repo_url: String,
        repo_branch: Option<String>,
        use_native_git: bool,
    },
    Legacy,
}

impl InstalledPackageSource {
    /// Short badge label displayed on package cards.
    #[must_use]
    pub fn display_label(&self) -> String {
        match self {
            Self::Hub => "Hub".to_string(),
            Self::Git { .. } => "Git".to_string(),
            Self::Legacy => "Legacy".to_string(),
        }
    }

    /// Optional detailed source line rendered below the package description.
    #[must_use]
    pub fn detail_text(&self) -> Option<String> {
        let Self::Git {
            repo_url,
            repo_branch,
            ..
        } = self
        else {
            return None;
        };
        let suffix = repo_branch
            .as_deref()
            .filter(|b| !b.is_empty())
            .map_or(String::new(), |b| format!(" ({b})"));
        Some(format!("git: {repo_url}{suffix}"))
    }

    #[must_use]
    fn search_text(&self) -> String {
        match self {
            Self::Hub => "hub espanso-hub".into(),
            Self::Git {
                repo_url,
                repo_branch,
                ..
            } => format!("git {repo_url} {}", repo_branch.as_deref().unwrap_or("")),
            Self::Legacy => "legacy".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledPackageItem {
    pub name: String,
    pub title: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub source: InstalledPackageSource,
}

impl InstalledPackageItem {
    #[must_use]
    pub fn is_git_source(&self) -> bool {
        matches!(self.source, InstalledPackageSource::Git { .. })
    }

    #[must_use]
    pub fn matches_query(&self, query_lower: &str) -> bool {
        if query_lower.is_empty() {
            return true;
        }
        let has = |s: &str| s.to_lowercase().contains(query_lower);
        has(&self.name)
            || has(&self.title)
            || has(&self.author)
            || has(&self.description)
            || has(&self.source.search_text())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallRequest {
    pub name: String,
    pub version: Option<String>,
    pub existing_version: Option<String>,
    pub git_repo_url: Option<String>,
    pub git_branch: Option<String>,
    pub use_native_git: bool,
    pub force: bool,
    pub refresh_index: bool,
    pub from_git_modal: bool,
}

fn open_archiver(packages_dir: &Path) -> Result<Box<dyn Archiver>, String> {
    espanso_package::get_archiver(packages_dir)
        .map_err(|e| format!("Unable to access package archive: {e:#}"))
}

/// Fetches the Espanso Hub package index (deduplicated to latest versions).
pub fn execute_fetch_hub_index(
    runtime_dir: &Path,
    force_refresh: bool,
) -> Result<Vec<HubPackageInfo>, String> {
    std::fs::create_dir_all(runtime_dir)
        .map_err(|e| format!("Failed to prepare runtime cache directory: {e}"))?;
    let index = espanso_package::fetch_hub_index(runtime_dir, force_refresh)
        .map_err(|e| format!("Failed to fetch Espanso Hub index: {e:#}"))?;
    Ok(index.latest_packages())
}

/// Downloads and saves a package into `packages_dir` using `espanso_package`.
pub fn execute_install(
    packages_dir: &Path,
    runtime_dir: &Path,
    req: &InstallRequest,
) -> Result<String, String> {
    validate_package_name(&req.name)?;
    validate_git_fields(req.git_repo_url.as_deref(), req.git_branch.as_deref())?;

    for (label, dir) in [("runtime", runtime_dir), ("packages", packages_dir)] {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Failed to prepare {label} directory: {e}"))?;
    }

    let spec = PackageSpecifier {
        name: req.name.clone(),
        version: req.version.clone(),
        git_repo_url: req.git_repo_url.clone(),
        git_branch: req.git_branch.clone(),
        use_native_git: req.use_native_git,
    };
    let opts = ProviderOptions {
        force_index_update: req.refresh_index,
    };
    let provider = espanso_package::get_provider(&spec, runtime_dir, &opts)
        .map_err(|e| format!("Unable to obtain package provider: {e:#}"))?;
    let package = provider
        .download(&spec)
        .map_err(|e| format!("Unable to download package '{}': {e:#}", req.name))?;
    validate_package_name(package.name())?;

    if let Some(msg) = hub_up_to_date_message(req, package.version()) {
        return Ok(msg);
    }

    let save_opts = SaveOptions {
        overwrite_existing: req.force,
    };
    let saved = open_archiver(packages_dir)?
        .save(&*package, &spec, &save_opts)
        .map_err(|e| format!("Unable to save package '{}': {e:#}", req.name))?;

    let verb = if req.force { "Updated" } else { "Installed" };
    Ok(format!(
        "{verb} package '{}' (v{}).",
        saved.manifest.name, saved.manifest.version
    ))
}

#[must_use]
pub(crate) fn hub_up_to_date_message(req: &InstallRequest, ver: &str) -> Option<String> {
    let is_same =
        req.force && req.git_repo_url.is_none() && req.existing_version.as_deref() == Some(ver);
    is_same.then(|| format!("Package '{}' is already up to date (v{ver}).", req.name))
}

pub(crate) fn load_installed_packages(dir: &Path) -> Result<Vec<InstalledPackageItem>, String> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let stored = open_archiver(dir)?
        .list()
        .map_err(|e| format!("Unable to list installed packages: {e:#}"))?;
    let mut items: Vec<InstalledPackageItem> = stored
        .into_iter()
        .map(|pkg| match pkg {
            StoredPackage::Legacy(l) => InstalledPackageItem {
                title: l.name.clone(),
                name: l.name,
                version: "legacy".into(),
                author: String::new(),
                description: "Legacy package (installed without manifest metadata)".into(),
                source: InstalledPackageSource::Legacy,
            },
            StoredPackage::Modern(m) => {
                let spec = PackageSpecifier::from(&m);
                let source = match spec.git_repo_url {
                    Some(repo_url) => InstalledPackageSource::Git {
                        repo_url,
                        repo_branch: spec.git_branch,
                        use_native_git: spec.use_native_git,
                    },
                    None => InstalledPackageSource::Hub,
                };
                InstalledPackageItem {
                    name: m.manifest.name,
                    title: m.manifest.title,
                    version: m.manifest.version,
                    author: m.manifest.author,
                    description: m.manifest.description,
                    source,
                }
            }
        })
        .collect();
    items.sort_by_key(|p| (p.name.to_lowercase(), p.name.clone()));
    Ok(items)
}

pub(crate) fn delete_installed_package(dir: &Path, name: &str) -> Result<(), String> {
    validate_package_name(name)?;
    open_archiver(dir)?
        .delete(name)
        .map_err(|e| format!("Unable to uninstall package '{name}': {e:#}"))
}

pub(crate) fn build_update_request(dir: &Path, name: String) -> Result<InstallRequest, String> {
    validate_package_name(&name)?;
    let stored = open_archiver(dir)?
        .get(&name)
        .map_err(|e| format!("Unable to inspect installed package '{name}': {e:#}"))?;
    let (existing_version, spec) = match stored {
        StoredPackage::Legacy(l) => (
            Some("legacy".into()),
            PackageSpecifier {
                name: l.name,
                ..Default::default()
            },
        ),
        StoredPackage::Modern(m) => (Some(m.manifest.version.clone()), PackageSpecifier::from(&m)),
    };
    Ok(InstallRequest {
        name: spec.name,
        version: None,
        existing_version,
        git_repo_url: spec.git_repo_url,
        git_branch: spec.git_branch,
        use_native_git: spec.use_native_git,
        force: true,
        refresh_index: true,
        from_git_modal: false,
    })
}

pub(crate) fn validate_git_inputs(
    raw_name: &str,
    raw_url: &str,
    raw_branch: &str,
) -> Result<(String, String, Option<String>), String> {
    let name = raw_name.trim();
    validate_package_name(name)?;
    let url = raw_url.trim();
    let branch_opt = (!raw_branch.trim().is_empty()).then(|| raw_branch.trim());
    validate_git_fields(Some(url), branch_opt)?;
    Ok((name.into(), url.into(), branch_opt.map(str::to_string)))
}

fn validate_git_fields(url: Option<&str>, branch: Option<&str>) -> Result<(), String> {
    let check_token = |val: &str, lbl: &str| {
        if val.starts_with('-') {
            Err(format!("{lbl} cannot start with '-'."))
        } else if val.chars().any(|c| c.is_whitespace() || c.is_control()) {
            Err(format!(
                "{lbl} cannot contain whitespace or control characters."
            ))
        } else {
            Ok(())
        }
    };
    if let Some(trimmed) = url.map(str::trim) {
        if trimmed.is_empty() {
            return Err("Git repository URL cannot be empty.".into());
        }
        check_token(trimmed, "Git repository URL")?;
    }
    if let Some(trimmed) = branch.map(str::trim).filter(|b| !b.is_empty()) {
        check_token(trimmed, "Git branch")?;
    }
    Ok(())
}
