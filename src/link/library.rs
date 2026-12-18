use anyhow::{Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};
use windows::core::Interface;
use winsafe::{co, prelude::*};

pub const FORMATS: &[&str] = &["ico", "png", "svg", "bmp", "webp", "tif", "tiff", "exe"];

pub fn data_dir() -> Result<PathBuf> {
    let local =
        winsafe::SHGetKnownFolderPath(&co::KNOWNFOLDERID::LocalAppData, co::KF::NO_ALIAS, None)?;
    Ok(Path::new(&local).join("LinkEcho"))
}
pub fn icons_dir() -> Result<PathBuf> {
    Ok(data_dir()?.join("Icons"))
}
pub fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("json")
}

fn belongs_to(path: &Path, directory: &Path) -> bool {
    path.parent()
        .is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(directory.as_os_str()))
        && path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("ico"))
        && path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.len() == 32 && s.bytes().all(|c| c.is_ascii_hexdigit()))
}
pub fn managed(path: &str) -> bool {
    let file = Path::new(path);
    file.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("ico"))
        && icons_dir().is_ok_and(|dir| belongs_to(file, &dir))
}

// Each generated icon records the location before the first edit, including DLL resource index.
pub fn original_location(
    link: &str,
    current: (String, i32),
    directory: &Path,
) -> Result<(String, i32)> {
    let file = Path::new(&current.0);
    if !belongs_to(file, directory) {
        return Ok(current);
    }
    let metadata = backup_path(file);
    if !metadata.try_exists()? {
        return Ok(current);
    }
    let (owner, original): (String, (String, i32)) = serde_json::from_slice(&fs::read(metadata)?)?;
    Ok(if owner.eq_ignore_ascii_case(link) {
        original
    } else {
        current
    })
}

pub fn supported(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| FORMATS.iter().any(|fmt| e.eq_ignore_ascii_case(fmt)))
}

pub fn candidates(dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if supported(&path)
            && path.is_file()
            && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
        {
            files.push((stem.trim().to_lowercase(), path));
        }
    }
    Ok(files)
}

// Skip ties rather than silently choosing between two different icons.
pub fn match_icon<'a>(
    name: &str,
    files: &'a [(String, PathBuf)],
    partial: bool,
) -> Option<&'a Path> {
    let name = name.trim().to_lowercase();
    let mut exact = files.iter().filter(|(stem, _)| *stem == name);
    if let Some((_, path)) = exact.next() {
        return exact.next().is_none().then_some(path);
    }
    if !partial || name.is_empty() {
        return None;
    }
    let mut matches = files
        .iter()
        .filter(|(stem, _)| !stem.is_empty() && (stem.contains(&name) || name.contains(stem)));
    let (_, path) = matches.next()?;
    matches.next().is_none().then_some(path)
}

pub fn installed_apps() -> Result<Vec<(String, String)>> {
    let folder = winsafe::SHCreateItemFromParsingName::<winsafe::IShellItem>(
        "shell:AppsFolder",
        None::<&winsafe::IBindCtx>,
    )?;
    let items = folder.BindToHandler::<winsafe::IEnumShellItems>(
        None::<&winsafe::IBindCtx>,
        &co::BHID::EnumItems,
    )?;
    let mut apps = Vec::new();
    for item in items.iter() {
        let item = item?;
        if let (Ok(name), Ok(id)) = (
            item.GetDisplayName(co::SIGDN::NORMALDISPLAY),
            item.GetDisplayName(co::SIGDN::DESKTOPABSOLUTEPARSING),
        ) {
            apps.push((name, id));
        }
    }
    apps.sort_by_cached_key(|(name, _)| name.to_lowercase());
    Ok(apps)
}

pub fn create_app_shortcut(id: &str, dest: &Path) -> Result<()> {
    ensure!(
        dest.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk")),
        "Choose a .lnk file"
    );
    ensure!(!dest.try_exists()?, "{}", rust_i18n::t!("NEW_NAME"));
    let item = winsafe::SHCreateItemFromParsingName::<winsafe::IShellItem>(
        &format!(r"shell:AppsFolder\{id}"),
        None::<&winsafe::IBindCtx>,
    )?;
    let pidl = winsafe::SHGetIDListFromObject(&item)?;
    let link = winsafe::CoCreateInstance::<winsafe::IShellLink>(
        &co::CLSID::ShellLink,
        None::<&winsafe::IUnknown>,
        co::CLSCTX::INPROC_SERVER,
    )?;
    // winsafe's IShellLink is IShellLinkW. Borrow it to call its missing SetIDList binding.
    let raw = link.ptr();
    unsafe {
        let shell = windows::Win32::UI::Shell::IShellLinkW::from_raw_borrowed(&raw).unwrap();
        shell.SetIDList(pidl.ptr().cast())?;
    }
    let persist: winsafe::IPersistFile = link.QueryInterface()?;
    persist.Save(
        Some(
            dest.to_str()
                .ok_or_else(|| anyhow::anyhow!("Invalid path"))?,
        ),
        true,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefers_exact_and_skips_ambiguous_names() {
        let files = vec![
            ("chrome".into(), "chrome.png".into()),
            ("chrome beta".into(), "chrome beta.ico".into()),
        ];
        assert_eq!(
            match_icon("Chrome", &files, true),
            Some(Path::new("chrome.png"))
        );
        assert_eq!(
            match_icon("Beta", &files, true),
            Some(Path::new("chrome beta.ico"))
        );
        assert_eq!(match_icon("Beta", &files, false), None);
        assert_eq!(match_icon("chro", &files, true), None);
    }
    #[test]
    fn apps_folder_shortcut() -> Result<()> {
        let _com = winsafe::CoInitializeEx(co::COINIT::APARTMENTTHREADED)?;
        let apps = installed_apps()?;
        let (_, id) = apps
            .iter()
            .find(|(_, id)| id.contains('!'))
            .or_else(|| apps.first())
            .unwrap();
        let path = std::env::temp_dir().join(format!("LinkEcho-{:016x}.lnk", fastrand::u64(..)));
        create_app_shortcut(id, &path)?;
        assert!(path.metadata()?.len() > 0);
        assert!(create_app_shortcut(id, &path).is_err());
        fs::remove_file(path)?;
        Ok(())
    }
}
