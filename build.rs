//! Embeds the icons, version information and application manifest.

use std::{env, error::Error, fs, path::Path, process::Command};

/// Common Controls v6 gives the modern control style. DPI awareness keeps text sharp.
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <!-- Windows 10 and 11 -->
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">system</dpiAwareness>
    </windowsSettings>
  </application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
        processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rustc-env=FULL_VERSION={}", full_version()?);

    // The About window's icon only exists as a PNG, so wrap it in an .ico container.
    let info_icon = Path::new(&env::var("OUT_DIR")?).join("info.ico");
    fs::write(&info_icon, png_to_ico(&fs::read("assets/info.png")?)?)?;

    // The IDs match `APP_ICON_ID` and `INFO_ICON_ID` in src/ui/theme.rs.
    winresource::WindowsResource::new()
        .set_manifest(MANIFEST)
        .set_icon_with_id("assets/appicon.ico", "1")
        .set_icon_with_id(&info_icon.to_string_lossy(), "2")
        .compile()?;
    Ok(())
}

/// The version and the commit it was built from, such as `2.0.0-beta.1 (9f8e7d6)`.
///
/// `-modified` is added to the commit if there were uncommitted changes. Without Git, for example
/// in a downloaded ZIP file of the source code, this is only the version.
fn full_version() -> Result<String, Box<dyn Error>> {
    let version = env::var("CARGO_PKG_VERSION")?;
    let commit = git(&["describe", "--always", "--exclude=*", "--dirty=-modified"]);
    // This file changes with every commit and every switch to another branch.
    let (Some(commit), Some(head_log)) = (commit, git(&["rev-parse", "--git-path", "logs/HEAD"]))
    else {
        return Ok(version);
    };
    println!("cargo:rerun-if-changed={head_log}");
    // Changes to the code decide whether the commit is marked as modified.
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.lock");
    Ok(format!("{version} ({commit})"))
}

/// Returns the output of a Git command, or `None` if it fails.
fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_owned())
}

/// Wraps a 16x16 PNG in a single-image icon file.
fn png_to_ico(png: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    const HEADER_LEN: u32 = 22;
    let mut ico = vec![0, 0, 1, 0, 1, 0]; // reserved, type = icon, one image
    ico.extend([16, 16, 0, 0, 1, 0, 32, 0]); // width, height, palette, reserved, planes, bpp
    ico.extend(u32::try_from(png.len())?.to_le_bytes());
    ico.extend(HEADER_LEN.to_le_bytes());
    ico.extend(png);
    Ok(ico)
}
