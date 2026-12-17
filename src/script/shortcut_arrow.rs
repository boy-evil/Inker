use anyhow::{Result, ensure};
use std::{fs, path::Path};
use winsafe::{
    HKEY, RegistryValue, SHGetKnownFolderPath,
    co::{self, KEY, KF, KNOWNFOLDERID, REG_OPTION},
};

const KEY_PATH: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Icons";

fn transparent_ico() -> Result<Vec<u8>> {
    use image::{
        ExtendedColorType,
        codecs::ico::{IcoEncoder, IcoFrame},
    };
    let frames = [16, 24, 32, 48, 64, 256]
        .into_iter()
        .map(|size| {
            IcoFrame::as_png(
                &vec![0; (size * size * 4) as usize],
                size,
                size,
                ExtendedColorType::Rgba8,
            )
        })
        .collect::<image::ImageResult<Vec<_>>>()?;
    let mut bytes = Vec::new();
    IcoEncoder::new(&mut bytes).encode_images(&frames)?;
    Ok(bytes)
}

pub fn set_hidden(hide: bool) -> Result<()> {
    let folder = SHGetKnownFolderPath(&KNOWNFOLDERID::Windows, KF::NO_ALIAS, None)?;
    let file = Path::new(&folder).join("LinkEcho-transparent.ico");
    let value = format!("{},0", file.display());
    let (key, _) = HKEY::LOCAL_MACHINE.RegCreateKeyEx(
        KEY_PATH,
        None,
        REG_OPTION::NON_VOLATILE,
        KEY::SET_VALUE | KEY::QUERY_VALUE,
        None,
    )?;
    let exists = match key.RegQueryValueEx(Some("29")) {
        Ok(RegistryValue::Sz(old)) if old.eq_ignore_ascii_case(&value) => true,
        Ok(_) => anyhow::bail!("{}", rust_i18n::t!("ARROW_CONFLICT")),
        Err(co::ERROR::FILE_NOT_FOUND) => false,
        Err(e) => return Err(e.into()),
    };
    if hide {
        let bytes = transparent_ico()?;
        if file.try_exists()? {
            ensure!(
                fs::read(&file)? == bytes,
                "{}",
                rust_i18n::t!("ARROW_CONFLICT")
            );
        } else {
            use std::io::Write;
            fs::File::create_new(&file)?.write_all(&bytes)?;
        }
        key.RegSetValueEx(Some("29"), RegistryValue::Sz(value))?;
    } else if exists {
        key.RegDeleteValue(Some("29"))?;
    }
    Ok(())
}

#[test]
fn arrow_icon_is_transparent() {
    let icon = image::load_from_memory(&transparent_ico().unwrap()).unwrap();
    assert!(icon.to_rgba8().pixels().all(|p| p[3] == 0));
}
