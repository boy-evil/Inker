use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::result::Result;
use std::str::FromStr;

use super::LinkInfo;

use crate::link::IconResourceType;
use crate::link::env_path::resolve_env_vars;

type LResult<T> = Result<T, Box<dyn std::error::Error>>;

use super::library::{backup_path, icons_dir, original_location};
use crate::image::icon::IconImage;
use indexmap::IndexMap;
use strum::EnumString;
use windows_icons::get_icon_by_path;
use winsafe::{
    CoCreateInstance, IPersistFile, IShellLink, co, guard::CoUninitializeGuard, prelude::*,
};

struct ShellLink {
    shell_link: IShellLink,
    persist_file: IPersistFile,
    _com_guard: CoUninitializeGuard,
}

impl ShellLink {
    fn new() -> LResult<Self> {
        // winsafe's CoInitializeEx Call CoUninitialize as a cleanup operation when dropping.
        let _com_guard =
            winsafe::CoInitializeEx(co::COINIT::APARTMENTTHREADED | co::COINIT::DISABLE_OLE1DDE)
                .map_err(|e| format!("failed to initialize COM library: {e}"))?;

        let shell_link = CoCreateInstance::<IShellLink>(
            &co::CLSID::ShellLink,
            None::<&winsafe::IUnknown>,
            co::CLSCTX::INPROC_SERVER,
        )
        .map_err(|e| format!("failed to create ShellLink COM object: {e}"))?;

        let persist_file: IPersistFile = shell_link
            .QueryInterface()
            .map_err(|e| format!("failed to query IPersistFile interface from ShellLink: {e}"))?;

        Ok(Self {
            _com_guard,
            shell_link,
            persist_file,
        })
    }
}

pub fn replace_icon(link_path: &str, icon: &IconImage) -> LResult<String> {
    replace_icon_in(link_path, icon, &icons_dir()?)
}

fn replace_icon_in(link_path: &str, icon: &IconImage, directory: &Path) -> LResult<String> {
    if !Path::new(link_path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
    {
        return Err("expected a .lnk file".into());
    }
    let link = ShellLink::new()?;
    link.persist_file.Load(link_path, co::STGM::READWRITE)?;

    // A fresh path avoids stale shell cache entries and leaves shared icons untouched.
    let bytes = icon.ico_bytes()?;
    fs::create_dir_all(directory)?;
    let path = directory.join(format!("{:032x}.ico", fastrand::u128(..)));
    let icon_path = path.to_str().ok_or("invalid icon path")?;
    let original = original_location(link_path, link.shell_link.GetIconLocation()?, directory)?;
    let metadata = backup_path(&path);
    let data = serde_json::to_vec(&(link_path, original))?;
    let file = File::create_new(&path)?;
    let mut record = match File::create_new(&metadata) {
        Ok(file) => file,
        Err(error) => {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(error.into());
        }
    };
    let save = move |mut file: File| -> LResult<()> {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        record.write_all(&data)?;
        record.sync_all()?;
        drop(record);
        link.shell_link.SetIconLocation(icon_path, 0)?;
        link.persist_file.Save(None, true)?;
        Ok(())
    };
    if let Err(error) = save(file) {
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&metadata);
        return Err(error);
    }

    notify_change(link_path);
    Ok(icon_path.to_owned())
}

pub fn restore_icon(path: &str) -> LResult<()> {
    restore_in(path, &icons_dir()?)
}

fn restore_in(path: &str, directory: &Path) -> LResult<()> {
    let link = ShellLink::new()?;
    link.persist_file.Load(path, co::STGM::READWRITE)?;
    let current = link.shell_link.GetIconLocation()?;
    let original = original_location(path, current.clone(), directory)?;
    let (icon, index) = if original == current {
        (String::new(), 0)
    } else {
        original
    };
    if icon.is_empty() {
        // The shell treats a null pointer as "leave unchanged". Pass a real empty string.
        use windows::core::Interface;
        let raw = link.shell_link.ptr();
        unsafe {
            let shell = windows::Win32::UI::Shell::IShellLinkW::from_raw_borrowed(&raw).unwrap();
            shell.SetIconLocation(windows::core::w!(""), 0)?;
        }
    } else {
        link.shell_link.SetIconLocation(&icon, index)?;
    }
    link.persist_file.Save(None, true)?;
    notify_change(path);
    Ok(())
}

fn notify_change(link_path: &str) {
    use windows::Win32::UI::Shell::{SHCNE_UPDATEITEM, SHCNF_PATHW, SHChangeNotify};
    let wide = windows::core::HSTRING::from(link_path);
    unsafe {
        SHChangeNotify(
            SHCNE_UPDATEITEM,
            SHCNF_PATHW,
            Some(wide.as_ptr().cast()),
            None,
        );
    }
}

// The shell thumbnail may be only 32px. Reuse the largest embedded frame
// for our own icons to avoid losing detail over successive edits.
fn managed_frame(path: &str) -> Option<image::RgbaImage> {
    if !super::library::managed(path) {
        return None;
    }
    image::open(path).ok().map(image::DynamicImage::into_rgba8)
}

pub fn shortcut_frame(path: &str) -> Option<image::RgbaImage> {
    let link = ShellLink::new().ok()?;
    link.persist_file.Load(path, co::STGM::READ).ok()?;
    let (file, _) = link.shell_link.GetIconLocation().ok()?;
    managed_frame(&resolve_env_vars(&file))
}

struct LinkResolver {
    link: ShellLink,
}

impl LinkResolver {
    fn new() -> LResult<Self> {
        Ok(Self {
            link: ShellLink::new()?,
        })
    }

    pub fn resolve(&self, link_path: &str) -> LResult<LinkInfo> {
        self.link.persist_file.Load(link_path, co::STGM::READ)?;

        let link_name = PathBuf::from(link_path)
            .file_stem()
            .and_then(OsStr::to_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("failed to get shortcut name from {link_path}"))?;

        let link_target_path = self
            .link
            .shell_link
            .GetPath(
                Some(&mut winsafe::WIN32_FIND_DATA::default()), // 注意：提供的路径可能不存在（比如UWP、APP、未提供路径的lnk）
                co::SLGP::RAWPATH,                              // Absolute path - 绝对路径
            )
            .ok()
            .map(|p| resolve_env_vars(&p))
            .unwrap_or_default();

        let link_work_dir = self
            .link
            .shell_link
            .GetWorkingDirectory()
            .ok()
            .and_then(|p| {
                let path = resolve_env_vars(&p);
                if path.is_empty() {
                    Path::new(&link_target_path)
                        .parent()
                        .and_then(Path::to_str)
                        .map(str::to_owned)
                } else {
                    Some(path)
                }
            })
            .unwrap_or_default();

        let link_icon_path = self
            .link
            .shell_link
            .GetIconLocation()
            .ok()
            .map(|(p, icon_index)| {
                let icon_path = resolve_env_vars(&p);
                let mut icon_type = IconResourceType::from(icon_path);
                let _ = icon_type.set_dll_index(icon_index);
                icon_type
            });

        let icon_buffer = link_icon_path
            .as_ref()
            .and_then(|icon| managed_frame(icon.as_ref()))
            .or_else(|| {
                windows_icons::get_icon_by_path_with_size(link_path, windows_icons::IconSize::Large)
                    .or_else(|_| get_icon_by_path(link_path))
                    .inspect_err(|e| log::error!("{e}"))
                    .ok()
            });
        let change_status = link_icon_path
            .as_ref()
            .is_some_and(|icon| super::library::managed(icon.as_ref()))
            || !link_icon_path
                .as_ref()
                .map(|p| p.as_ref().to_owned())
                .is_none_or(|p| {
                    let file_name = Path::new(&p)
                        .file_name()
                        .and_then(OsStr::to_str)
                        .map(str::to_lowercase)
                        .unwrap_or_default();

                    let is_app_or_uwp = [
                        r"Appdata\Local\Microsoft\Windowsapps",
                        "WindowsSubsystemForAndroid",
                    ]
                    .iter()
                    .any(|p| link_target_path.contains(p));

                    p.is_empty()
                        || p.eq_ignore_ascii_case(&link_target_path)
                        || is_app_or_uwp
                        || SystemApp::from_str(&file_name).is_ok()
                });

        Ok(LinkInfo::default()
            .set_name(link_name)
            .set_path(link_path.to_owned())
            .set_icon_path(link_icon_path)
            .set_icon(icon_buffer.map(std::rc::Rc::new))
            .set_target_path(link_target_path)
            .set_working_directory(link_work_dir)
            .set_status(change_status)
            .to_owned())
    }
}

#[derive(EnumString)]
#[strum(serialize_all = "snake_case", suffix = ".exe")]
enum SystemApp {
    Schtasks,
    Taskmgr,
    Explorer,
    Msconfig,
    Services,
    Sc,
    Cmd,
    Powershell,
    Wscript,
    Cscript,
    Regedit,
    Mstsc,
    Regsvr32,
    Rundll32,
    Mshta,
    Msiexec,
    Msinfo32,
    Control,
    Msdt,
    Wmic,
    Net,
    Netscan,
}

pub fn get_link_info_map_from_dirs(dirs: Vec<String>) -> IndexMap<String, LinkInfo> {
    let link_resolver = LinkResolver::new().expect("failed to create link resolver");

    let mut link_info_map = IndexMap::from_iter({
        dirs.into_iter()
            .flat_map(|dir| {
                let pattern = format!("{}/**/*.[lL][nN][kK]", glob::Pattern::escape(&dir));
                glob::glob(&pattern)
                    .into_iter()
                    .flatten()
                    .filter_map(Result::ok)
                    .map(|p| p.to_string_lossy().into_owned())
            })
            .filter_map(|p| {
                link_resolver
                    .resolve(&p)
                    .inspect_err(|e| log::error!("failed to resolve link: {p}: {e}"))
                    .map(|i| (p, i))
                    .ok()
            })
    });

    link_info_map.sort_by_key(|_, i| i.name.chars().next().map(|c| c.to_ascii_lowercase()));

    link_info_map
}

#[cfg(test)]
mod replacement_tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn restores_default_and_indexed_icon_locations() -> LResult<()> {
        let dir = std::env::temp_dir().join(format!("LinkEcho-{:016x}", fastrand::u64(..)));
        fs::create_dir(&dir)?;
        let shortcut = dir.join("indexed.lnk");
        let path = shortcut.to_str().unwrap();
        let source = dir.join("icon.png");
        RgbaImage::from_pixel(32, 32, Rgba([0, 0, 255, 255])).save(&source)?;
        let input = IconImage::new(source.to_str().unwrap(), None)?;
        for original in [
            (String::new(), 0),
            (
                format!(r"{}\System32\shell32.dll", std::env::var("SystemRoot")?),
                -16769,
            ),
        ] {
            let link = ShellLink::new()?;
            link.shell_link.SetPath(source.to_str().unwrap())?;
            if !original.0.is_empty() {
                link.shell_link.SetIconLocation(&original.0, original.1)?;
            }
            link.persist_file.Save(Some(path), true)?;
            drop(link);
            let generated = replace_icon_in(path, &input, &dir)?;
            restore_in(path, &dir)?;
            let check = ShellLink::new()?;
            check.persist_file.Load(path, co::STGM::READ)?;
            let actual = check.shell_link.GetIconLocation()?;
            assert_eq!(actual.1, original.1);
            assert!(
                actual.0.eq_ignore_ascii_case(&original.0),
                "{actual:?} vs {original:?}"
            );
            drop(check);
            fs::remove_file(backup_path(Path::new(&generated)))?;
            fs::remove_file(generated)?;
            fs::remove_file(path)?;
        }
        fs::remove_file(source)?;
        fs::remove_dir(dir)?;
        Ok(())
    }

    #[test]
    fn replaces_only_the_icon_and_keeps_the_original_files() -> LResult<()> {
        let dir = std::env::temp_dir().join(format!("LinkEcho-{:016x}", fastrand::u64(..)));
        fs::create_dir(&dir)?;
        let shortcut = dir.join("自定义 图标.lnk");
        let path = shortcut.to_str().unwrap();
        let source = dir.join("source.png");
        let original = dir.join("original.ico");
        RgbaImage::from_pixel(100, 50, Rgba([64, 128, 192, 255])).save(&source)?;
        let input = IconImage::new(source.to_str().unwrap(), None)?;
        input.save_to_ico(&original)?;
        let original_bytes = fs::read(&original)?;
        {
            let link = ShellLink::new()?;
            link.shell_link.SetPath(source.to_str().unwrap())?;
            link.shell_link.SetArguments("--keep")?;
            link.shell_link.SetDescription("Test shortcut")?;
            link.shell_link
                .SetIconLocation(original.to_str().unwrap(), 0)?;
            link.persist_file.Save(Some(path), true)?;
        }

        let edited = input.customized(50, 64)?;
        let first = replace_icon_in(path, &edited, &dir)?;
        let bytes = fs::read(&first)?;
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 6);
        let decoded = image::load_from_memory(&bytes)?.to_rgba8();
        assert_eq!(decoded, edited.image.to_rgba8());
        assert_eq!(decoded.get_pixel(128, 128)[3], 255);
        assert_eq!(decoded.get_pixel(64, 96)[3], 0);
        assert_eq!(decoded.get_pixel(128, 95)[3], 0);
        assert_eq!(decoded.get_pixel(128, 96)[3], 255);
        let second = replace_icon_in(path, &input.customized(100, 0)?, &dir)?;
        assert_ne!(first, second);
        assert_eq!(fs::read(&first)?, bytes);
        assert_eq!(fs::read(&original)?, original_bytes);
        {
            let check = ShellLink::new()?;
            check.persist_file.Load(path, co::STGM::READ)?;
            assert_eq!(check.shell_link.GetIconLocation()?, (second.clone(), 0));
            assert_eq!(check.shell_link.GetArguments()?, "--keep");
            assert_eq!(check.shell_link.GetDescription()?, "Test shortcut");
            assert_eq!(
                Path::new(&check.shell_link.GetPath(None, co::SLGP::RAWPATH)?),
                source
            );
        }

        let before = fs::read(path)?;
        assert!(replace_icon_in(path, &edited, &source).is_err());
        assert_eq!(fs::read(path)?, before);
        assert!(replace_icon_in(source.to_str().unwrap(), &edited, &dir).is_err());
        assert_eq!(image::open(&source)?, input.image);
        restore_in(path, &dir)?;
        let restored = ShellLink::new()?;
        restored.persist_file.Load(path, co::STGM::READ)?;
        assert_eq!(
            restored.shell_link.GetIconLocation()?,
            (original.to_str().unwrap().to_string(), 0)
        );
        drop(restored);
        for file in [
            shortcut,
            source,
            original,
            backup_path(Path::new(&first)),
            backup_path(Path::new(&second)),
            first.into(),
            second.into(),
        ] {
            fs::remove_file(file)?;
        }
        fs::remove_dir(dir)?;
        Ok(())
    }
}
