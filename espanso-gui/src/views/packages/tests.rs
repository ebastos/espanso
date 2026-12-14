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

use espanso_package::HubPackageInfo;
use tempdir::TempDir;

use super::ops::{
    build_update_request, execute_install, hub_up_to_date_message, validate_git_inputs,
    InstallRequest, InstalledPackageSource,
};
use super::state::{update, PackagesEffect, PackagesMessage, PackagesState, PackagesTab};

fn mk_state(tmp: &TempDir) -> PackagesState {
    PackagesState::new(tmp.path().join("packages"), tmp.path().join("runtime"))
}

fn write_pkg(pdir: &Path, name: &str, title: &str, ver: &str, src_yml: &str) {
    let dir = pdir.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = format!(
        "name: {name}\ntitle: {title}\ndescription: Desc\nversion: {ver}\nauthor: Tester\n"
    );
    std::fs::write(dir.join("_manifest.yml"), manifest).unwrap();
    std::fs::write(dir.join("_pkgsource.yml"), src_yml).unwrap();
    std::fs::write(
        dir.join("package.yml"),
        "matches:\n  - trigger: \":t\"\n    replace: \"ok\"\n",
    )
    .unwrap();
}

fn hub_pkg(name: &str, ver: &str) -> HubPackageInfo {
    HubPackageInfo {
        name: name.into(),
        title: format!("Title {name}"),
        author: "hub-author".into(),
        description: format!("Hub desc for {name}"),
        version: ver.into(),
        archive_url: format!("https://example.com/{name}/{ver}.zip"),
        archive_sha256_url: format!("https://example.com/{name}/{ver}.zip.sha256"),
    }
}

fn req_for(name: &str) -> InstallRequest {
    InstallRequest {
        name: name.into(),
        version: None,
        existing_version: None,
        git_repo_url: None,
        git_branch: None,
        use_native_git: false,
        force: false,
        refresh_index: false,
        from_git_modal: false,
    }
}

#[test]
fn loads_installed_packages_and_handles_missing_dir() {
    let tmp = TempDir::new("espanso-gui-pkg-missing").unwrap();
    let pdir = tmp.path().join("packages");
    let empty = mk_state(&tmp);
    assert!(empty.installed.is_empty() && empty.error.is_none());
    assert!(!empty.hub_loaded && !empty.is_loading_hub);

    std::fs::create_dir_all(&pdir).unwrap();
    write_pkg(&pdir, "zeta-pkg", "Zeta", "1.0.0", "hub\n");
    write_pkg(&pdir, "alpha-git", "Alpha", "0.2.0", "!git\nrepo_url: https://github.com/example/alpha\nrepo_branch: main\nuse_native_git: false\n");
    std::fs::create_dir_all(pdir.join("legacy-pkg")).unwrap();

    let s = mk_state(&tmp);
    assert!(s.error.is_none() && s.installed.len() == 3);
    let expected_git = InstalledPackageSource::Git {
        repo_url: "https://github.com/example/alpha".into(),
        repo_branch: Some("main".into()),
        use_native_git: false,
    };
    assert_eq!(s.installed[0].source, expected_git);
    assert_eq!(s.installed[0].source.display_label(), "Git");
    assert_eq!(s.installed[1].source, InstalledPackageSource::Legacy);
    assert_eq!(s.installed[1].source.display_label(), "Legacy");
    assert_eq!(s.installed[2].source, InstalledPackageSource::Hub);
    assert_eq!(s.installed[2].source.display_label(), "Hub");
}

#[test]
fn search_filtering_works_across_installed_and_hub() {
    let tmp = TempDir::new("espanso-gui-pkg-search").unwrap();
    let pdir = tmp.path().join("packages");
    std::fs::create_dir_all(&pdir).unwrap();
    write_pkg(&pdir, "all-emojis", "All Emojis", "1.0.0", "hub\n");
    write_pkg(&pdir, "math-symbols", "Math Symbols", "0.5.0", "hub\n");

    let mut s = mk_state(&tmp);
    s.hub_packages = vec![
        hub_pkg("all-emojis", "1.2.0"),
        hub_pkg("code-snippets", "2.0.0"),
    ];
    s.hub_loaded = true;

    update(&mut s, PackagesMessage::SearchChanged("EMOJI".into()));
    assert_eq!(s.filtered_installed().len(), 1);
    assert_eq!(s.filtered_installed()[0].name, "all-emojis");
    assert_eq!(s.filtered_hub().len(), 1);
    assert_eq!(s.filtered_hub()[0].name, "all-emojis");
}

#[test]
fn selecting_hub_tab_triggers_lazy_fetch_once_and_handles_load() {
    let tmp = TempDir::new("espanso-gui-pkg-hub").unwrap();
    let mut s = mk_state(&tmp);
    let fetch0 = PackagesEffect::FetchHubIndex {
        force_refresh: false,
    };
    let fetch1 = PackagesEffect::FetchHubIndex {
        force_refresh: true,
    };

    assert_eq!(
        update(&mut s, PackagesMessage::SelectTab(PackagesTab::Hub)),
        fetch0
    );
    assert!(s.is_loading_hub);
    assert_eq!(
        update(&mut s, PackagesMessage::SelectTab(PackagesTab::Hub)),
        PackagesEffect::None
    );

    let loaded = Ok(vec![hub_pkg("greek-letters", "0.10.0")]);
    assert_eq!(
        update(&mut s, PackagesMessage::HubIndexLoaded(loaded)),
        PackagesEffect::None
    );
    assert!(!s.is_loading_hub && s.hub_loaded);
    assert_eq!(
        update(&mut s, PackagesMessage::SelectTab(PackagesTab::Hub)),
        PackagesEffect::None
    );
    assert_eq!(update(&mut s, PackagesMessage::RefreshHub), fetch1);
    assert!(s.is_loading_hub);
}

#[test]
fn uninstall_confirmation_and_execution_deletes_package() {
    let tmp = TempDir::new("espanso-gui-pkg-uninstall").unwrap();
    let pdir = tmp.path().join("packages");
    std::fs::create_dir_all(&pdir).unwrap();
    write_pkg(&pdir, "demo-pkg", "Demo", "1.0.0", "hub\n");

    let mut s = mk_state(&tmp);
    assert_eq!(
        update(&mut s, PackagesMessage::RequestUninstall("demo-pkg".into())),
        PackagesEffect::None
    );
    assert_eq!(s.confirm_uninstall.as_deref(), Some("demo-pkg"));

    update(&mut s, PackagesMessage::CancelUninstall);
    assert!(s.confirm_uninstall.is_none() && pdir.join("demo-pkg").is_dir());

    update(&mut s, PackagesMessage::RequestUninstall("demo-pkg".into()));
    let eff = update(&mut s, PackagesMessage::ConfirmUninstall("demo-pkg".into()));
    assert!(matches!(eff, PackagesEffect::NotifySuccess(_)));
    assert!(!pdir.join("demo-pkg").is_dir() && s.installed.is_empty());
}

#[test]
fn git_modal_validates_inputs_and_rejects_option_injection() {
    let tmp = TempDir::new("espanso-gui-pkg-git").unwrap();
    let mut s = mk_state(&tmp);

    update(&mut s, PackagesMessage::ToggleGitModal(true));
    update(
        &mut s,
        PackagesMessage::GitUrlChanged("https://github.com/user/repo".into()),
    );
    for bad in ["", "../evil", "CON", "nul.txt"] {
        update(&mut s, PackagesMessage::GitNameChanged(bad.into()));
        assert_eq!(
            update(&mut s, PackagesMessage::SubmitGitInstall),
            PackagesEffect::None
        );
        assert!(s.error.is_some() && s.show_git_modal);
    }

    update(&mut s, PackagesMessage::GitNameChanged("my-pkg".into()));
    for bad in ["   ", "--upload-pack=evil", "-u", "https://ex.com/a b"] {
        update(&mut s, PackagesMessage::GitUrlChanged(bad.into()));
        assert_eq!(
            update(&mut s, PackagesMessage::SubmitGitInstall),
            PackagesEffect::None
        );
        assert!(s.error.is_some());
    }

    update(
        &mut s,
        PackagesMessage::GitUrlChanged("https://github.com/user/my-pkg".into()),
    );
    for bad in ["--force", "-b", "main branch", "main\n--upload-pack=x"] {
        update(&mut s, PackagesMessage::GitBranchChanged(bad.into()));
        assert_eq!(
            update(&mut s, PackagesMessage::SubmitGitInstall),
            PackagesEffect::None
        );
        assert!(s.error.is_some());
    }

    assert!(validate_git_inputs("my-pkg", "--upload-pack=evil", "").is_err());
    assert!(validate_git_inputs("my-pkg", "https://example.com/r.git", "--force").is_err());
    assert!(validate_git_inputs("CON", "https://example.com/r.git", "main").is_err());

    update(&mut s, PackagesMessage::GitBranchChanged("main".into()));
    update(&mut s, PackagesMessage::ToggleNativeGit(true));
    let mut expected = req_for("my-pkg");
    expected.git_repo_url = Some("https://github.com/user/my-pkg".into());
    expected.git_branch = Some("main".into());
    expected.use_native_git = true;
    expected.from_git_modal = true;
    assert_eq!(
        update(&mut s, PackagesMessage::SubmitGitInstall),
        PackagesEffect::InstallPackage(expected)
    );
    assert!(
        !s.show_git_modal && s.pending_git_install && s.busy_package.as_deref() == Some("my-pkg")
    );
}

#[test]
fn update_package_refreshes_index_and_errors_on_corrupt_source() {
    let tmp = TempDir::new("espanso-gui-pkg-update").unwrap();
    let pdir = tmp.path().join("packages");
    std::fs::create_dir_all(&pdir).unwrap();
    write_pkg(
        &pdir,
        "git-pkg",
        "Git Pkg",
        "0.1.0",
        "!git\nrepo_url: https://example.com/repo.git\nrepo_branch: dev\nuse_native_git: true\n",
    );
    write_pkg(
        &pdir,
        "corrupt-pkg",
        "Corrupt Pkg",
        "1.0.0",
        "not: [valid: yaml: {{{",
    );

    let req = build_update_request(&pdir, "git-pkg".into()).unwrap();
    assert!(req.refresh_index && req.existing_version.as_deref() == Some("0.1.0"));
    assert!(build_update_request(&pdir, "corrupt-pkg".into()).is_err());

    let mut s = mk_state(&tmp);
    assert_eq!(
        update(&mut s, PackagesMessage::UpdatePackage("corrupt-pkg".into())),
        PackagesEffect::None
    );
    assert!(s.error.is_some() && s.busy_package.is_none());

    let mut expected = req_for("git-pkg");
    expected.existing_version = Some("0.1.0".into());
    expected.git_repo_url = Some("https://example.com/repo.git".into());
    expected.git_branch = Some("dev".into());
    expected.use_native_git = true;
    expected.force = true;
    expected.refresh_index = true;
    assert_eq!(
        update(&mut s, PackagesMessage::UpdatePackage("git-pkg".into())),
        PackagesEffect::InstallPackage(expected)
    );
}

#[test]
fn hub_refresh_and_package_operations_are_serialized() {
    let tmp = TempDir::new("espanso-gui-pkg-serialize").unwrap();
    let pdir = tmp.path().join("packages");
    std::fs::create_dir_all(&pdir).unwrap();
    write_pkg(&pdir, "demo-pkg", "Demo", "1.0.0", "hub\n");

    let mut s = mk_state(&tmp);
    s.is_loading_hub = true;
    let hub_msg = PackagesMessage::InstallHubPackage {
        name: "demo-pkg".into(),
        version: Some("1.1.0".into()),
    };
    assert_eq!(update(&mut s, hub_msg), PackagesEffect::None);
    assert_eq!(
        update(&mut s, PackagesMessage::UpdatePackage("demo-pkg".into())),
        PackagesEffect::None
    );
    update(&mut s, PackagesMessage::ToggleGitModal(true));
    update(&mut s, PackagesMessage::GitNameChanged("git-pkg".into()));
    update(
        &mut s,
        PackagesMessage::GitUrlChanged("https://example.com/repo.git".into()),
    );
    assert_eq!(
        update(&mut s, PackagesMessage::SubmitGitInstall),
        PackagesEffect::None
    );
    assert!(s.busy_package.is_none());

    s.is_loading_hub = false;
    s.busy_package = Some("demo-pkg".into());
    assert_eq!(
        update(&mut s, PackagesMessage::RefreshHub),
        PackagesEffect::None
    );
    assert_eq!(
        update(&mut s, PackagesMessage::SelectTab(PackagesTab::Hub)),
        PackagesEffect::None
    );
    assert!(!s.is_loading_hub);
}

#[test]
fn hub_install_finished_does_not_clear_open_git_modal_form() {
    let tmp = TempDir::new("espanso-gui-pkg-modal-preserve").unwrap();
    let mut s = mk_state(&tmp);

    update(&mut s, PackagesMessage::ToggleGitModal(true));
    update(&mut s, PackagesMessage::GitNameChanged("my-pkg".into()));
    update(
        &mut s,
        PackagesMessage::GitUrlChanged("https://example.com/user/my-pkg.git".into()),
    );
    update(&mut s, PackagesMessage::GitBranchChanged("main".into()));
    update(&mut s, PackagesMessage::ToggleNativeGit(true));

    let hub_msg = PackagesMessage::InstallHubPackage {
        name: "my-pkg".into(),
        version: Some("1.0.0".into()),
    };
    assert!(matches!(
        update(&mut s, hub_msg),
        PackagesEffect::InstallPackage(_)
    ));
    assert!(!s.pending_git_install);

    let fin = PackagesMessage::InstallFinished {
        name: "my-pkg".into(),
        result: Ok("Installed".into()),
    };
    assert!(matches!(
        update(&mut s, fin.clone()),
        PackagesEffect::NotifySuccess(_)
    ));
    assert!(s.show_git_modal && s.use_native_git);
    assert_eq!(s.git_name, "my-pkg");
    assert_eq!(s.git_url, "https://example.com/user/my-pkg.git");
    assert_eq!(s.git_branch, "main");

    assert!(matches!(
        update(&mut s, PackagesMessage::SubmitGitInstall),
        PackagesEffect::InstallPackage(_)
    ));
    update(&mut s, fin);
    assert!(s.git_name.is_empty() && s.git_url.is_empty() && s.git_branch.is_empty());
    assert!(!s.use_native_git && !s.pending_git_install);
}

#[test]
fn rejects_windows_reserved_and_unsafe_names_and_git_injection() {
    let tmp = TempDir::new("espanso-gui-pkg-validate").unwrap();
    let pdir = tmp.path().join("packages-not-created");
    let rdir = tmp.path().join("runtime-not-created");
    let mut s = PackagesState::new(pdir.clone(), rdir.clone());

    for bad in [
        "../outside",
        "/etc/evil",
        "foo/bar",
        ".hidden",
        "a\0b",
        "C:evil",
        "CON",
        "nul.txt",
    ] {
        s.error = None;
        let msg = PackagesMessage::InstallHubPackage {
            name: bad.into(),
            version: Some("1.0.0".into()),
        };
        assert_eq!(update(&mut s, msg), PackagesEffect::None);
        assert!(s.error.is_some() && s.busy_package.is_none());

        s.error = None;
        assert_eq!(
            update(&mut s, PackagesMessage::UpdatePackage(bad.into())),
            PackagesEffect::None
        );
        assert!(s.error.is_some() && s.busy_package.is_none());

        assert!(execute_install(&pdir, &rdir, &req_for(bad)).is_err());
        assert!(!pdir.exists() && !rdir.exists());
    }

    let mut bad_git_req = req_for("valid-name");
    bad_git_req.git_repo_url = Some("--upload-pack=evil".into());
    assert!(execute_install(&pdir, &rdir, &bad_git_req).is_err());
    assert!(!pdir.exists());

    let mut hub_req = req_for("demo");
    hub_req.existing_version = Some("1.2.3".into());
    hub_req.force = true;
    hub_req.refresh_index = true;
    assert_eq!(
        hub_up_to_date_message(&hub_req, "1.2.3").as_deref(),
        Some("Package 'demo' is already up to date (v1.2.3).")
    );
    assert!(hub_up_to_date_message(&hub_req, "1.2.4").is_none());
}

#[test]
fn confirm_uninstall_rejects_traversal_names() {
    let tmp = TempDir::new("espanso-gui-pkg-uninstall-validate").unwrap();
    let pdir = tmp.path().join("packages");
    let outside = tmp.path().join("outside");
    std::fs::create_dir_all(&pdir).unwrap();
    std::fs::create_dir_all(&outside).unwrap();

    let mut s = mk_state(&tmp);
    let eff = update(
        &mut s,
        PackagesMessage::ConfirmUninstall("../outside".into()),
    );
    assert!(matches!(eff, PackagesEffect::NotifyError(_)));
    assert!(s.error.is_some() && outside.is_dir());
}

#[test]
fn visible_limit_caps_and_load_more_expands_and_resets() {
    let tmp = TempDir::new("espanso-gui-pkg-paging").unwrap();
    let mut s = mk_state(&tmp);
    s.hub_packages = (0..130)
        .map(|i| hub_pkg(&format!("pkg-{i:03}"), "1.0.0"))
        .collect();
    s.hub_loaded = true;

    update(&mut s, PackagesMessage::SelectTab(PackagesTab::Hub));
    assert_eq!(s.visible_limit, 60);
    assert_eq!(s.filtered_hub().len(), 130);
    assert_eq!(s.filtered_hub().len().min(s.visible_limit), 60);

    update(&mut s, PackagesMessage::LoadMore);
    assert_eq!(s.visible_limit, 120);

    update(&mut s, PackagesMessage::SearchChanged("pkg-0".into()));
    assert_eq!(s.visible_limit, 60);
    assert_eq!(s.active_filtered_count(), 100);
}
