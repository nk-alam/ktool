use std::io;
use winresource::WindowsResource;

fn main() -> io::Result<()> {
    if std::env::var("CARGO_CFG_TARGET_FAMILY").unwrap() == "windows" {
        let mut res = WindowsResource::new();
        match std::env::var("CARGO_CFG_TARGET_ENV").unwrap().as_str() {
            "gnu" => {
                let prefix = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
                    Ok("x86") => "i686-w64-mingw32",
                    _ => "x86_64-w64-mingw32",
                };
                res.set_ar_path(&format!("{prefix}-ar"))
                    .set_windres_path(&format!("{prefix}-windres"));
            }
            "msvc" => {}
            _ => panic!("unsupported env"),
        };
        res.set_icon("../../package/windows/icon.ico");
        res.compile()?;
    }
    Ok(())
}
