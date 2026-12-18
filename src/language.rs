use windows::Win32::Globalization::GetSystemDefaultLCID;

pub fn set_locale() {
    let sys_lcid = unsafe { GetSystemDefaultLCID() };

    match sys_lcid {
        0x7804 => rust_i18n::set_locale("zh"), // Chinese
        0x0804 => rust_i18n::set_locale("zh"), // Chinese (Simplified, China)
        0x0004 => rust_i18n::set_locale("zh"), // Chinese (Simplified)
        0x7C04 => rust_i18n::set_locale("zh"), // Chinese (Traditional)
        0x0C04 => rust_i18n::set_locale("zh"), // Chinese (Traditional, Hong Kong SAR)
        0x1404 => rust_i18n::set_locale("zh"), // Chinese (Traditional, Macao SAR)
        0x1004 => rust_i18n::set_locale("zh"), // Chinese (Simplified, Singapore)
        0x0404 => rust_i18n::set_locale("zh"), // Chinese (Traditional, Taiwan)
        _ => rust_i18n::set_locale("en"),
    };
}

#[test]
fn every_ui_string_has_only_zh_and_en() {
    let mut lines = include_str!("../locales/app.yml")
        .lines()
        .filter(|s| !s.trim().is_empty() && !s.starts_with("_version"));
    while let Some(key) = lines.next() {
        let key = key.strip_suffix(':').unwrap();
        let mut translations = [lines.next().unwrap(), lines.next().unwrap()]
            .map(|line| line.trim().split_once(':').unwrap());
        translations.sort();
        assert_eq!(
            translations.map(|(locale, _)| locale),
            ["en", "zh"],
            "{key}"
        );
        for (locale, value) in translations {
            let expected: String = serde_json::from_str(value.trim()).unwrap();
            assert!(!expected.is_empty());
            assert_eq!(
                rust_i18n::t!(key, locale = locale),
                expected,
                "{locale}: {key}"
            );
        }
    }
}
