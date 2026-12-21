use std::{collections::BTreeMap, env, fmt::Write, fs, path::PathBuf};

fn read(code: &str) -> BTreeMap<String, String> {
    let file = format!("i18n/{code}.txt");
    let data = fs::read_to_string(&file).expect("read UTF-8 language catalog");
    let mut entries = BTreeMap::new();
    for (i, line) in data.lines().enumerate() {
        let line = line.trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .unwrap_or_else(|| panic!("{file}:{} missing '='", i + 1));
        assert!(
            key.starts_with(|c: char| c.is_ascii_uppercase())
                && key.chars().all(|c| c.is_ascii_alphanumeric()),
            "{file}: invalid key {key}"
        );
        assert!(
            !value.trim().is_empty() && !value.contains('\0'),
            "{file}: empty or invalid {key}"
        );
        assert!(
            entries
                .insert(key.to_owned(), value.replace("\\n", "\n"))
                .is_none(),
            "{file}: duplicate {key}"
        );
    }
    entries
}

fn windows_resources() {
    for file in ["windows.rc", "Glimvo.ico", "recording.ico"] {
        println!("cargo:rerun-if-changed=assets/{file}");
    }
    println!("cargo:rerun-if-env-changed=RC");
    let version = env!("CARGO_PKG_VERSION");
    let parts = version
        .split('.')
        .map(str::parse::<u16>)
        .collect::<Result<Vec<_>, _>>()
        .expect("Expected MAJOR.MINOR.PATCH with 16-bit components");
    let [major, minor, patch] = parts[..] else {
        panic!("Expected MAJOR.MINOR.PATCH")
    };
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source = out.join("glimvo.rc");
    let template = fs::read_to_string("assets/windows.rc").unwrap();
    fs::write(
        &source,
        template
            .replace("@VERSION_TUPLE@", &format!("{major},{minor},{patch},0"))
            .replace("@VERSION@", version),
    )
    .unwrap();
    let output = out.join("glimvo.res");
    let rc = env::var_os("RC")
        .map(PathBuf::from)
        .or_else(|| {
            let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)")?).join("Windows Kits/10/bin");
            fs::read_dir(sdk)
                .ok()?
                .flatten()
                .map(|dir| dir.path().join("x64/rc.exe"))
                .filter(|p| p.is_file())
                .max()
        })
        .filter(|path| path.is_absolute() && path.is_file())
        .expect("Install the Windows SDK or set RC to the absolute path of rc.exe");
    let status = std::process::Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&output)
        .arg(source)
        .status()
        .expect("Install the Windows SDK or set RC to rc.exe");
    assert!(status.success(), "Windows resource compilation failed");
    println!("cargo:rustc-link-arg={}", output.display());
}
fn main() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-lib=delayimp");
        for dll in ["mfplat", "mfreadwrite", "winhttp"] {
            println!("cargo:rustc-link-arg-bin=glimvo=/DELAYLOAD:{dll}.dll");
        }
    }
    windows_resources();
    println!("cargo:rerun-if-changed=i18n");
    let en = read("en");
    let mut out = String::from("#[derive(Clone,Copy)] pub enum Key {\n");
    for key in en.keys() {
        writeln!(out, "{key},").unwrap()
    }
    out.push_str("}\npub static LANGUAGES:&[Language]=&[\n");
    let list = fs::read_to_string("i18n/languages.txt").unwrap();
    let mut seen = std::collections::HashSet::new();
    for line in list
        .trim_start_matches('\u{feff}')
        .lines()
        .filter(|line| !line.is_empty())
    {
        let fields: Vec<_> = line.split('=').collect();
        let [code, name, dir] = fields[..] else {
            panic!("Expected code=name=direction")
        };
        if seen.is_empty() {
            assert_eq!(code, "en")
        }
        assert!(
            !code.is_empty()
                && code.len() <= 32
                && code.split('-').all(|part| {
                    !part.is_empty() && part.bytes().all(|c| c.is_ascii_alphanumeric())
                }),
            "Invalid language code"
        );
        assert!(
            seen.insert(code)
                && matches!(dir, "ltr" | "rtl")
                && !name.is_empty()
                && !name.contains('\0')
        );
        let lang = read(code);
        for (k, v) in &lang {
            let source = en.get(k).unwrap_or_else(|| panic!("{code}: unknown {k}"));
            assert_eq!(
                source.matches("{}").count(),
                v.matches("{}").count(),
                "{code}: placeholder mismatch for {k}"
            );
        }
        writeln!(
            out,
            "Language{{code:{code:?},name:{name:?},rtl:{},strings:&[",
            dir == "rtl"
        )
        .unwrap();
        for key in en.keys() {
            writeln!(
                out,
                "{:?},",
                lang.get(key).map(String::as_str).unwrap_or("")
            )
            .unwrap()
        }
        out.push_str("]},\n");
    }
    assert!(seen.contains("en"));
    out.push_str("];\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("catalog.rs"),
        out,
    )
    .unwrap();
}
