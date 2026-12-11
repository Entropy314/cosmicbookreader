use std::path::{Path, PathBuf};

#[path = "src/drive/client.rs"]
mod google_oauth_client;

fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    // UnRAR is C++ and Android does not expose a complete C++ runtime as a
    // platform library. Include the NDK's static libc++ and ABI archives in
    // the final app library. Pass the archives as final link arguments: the
    // normal Cargo native-library order places libc++ before UnRAR, while
    // whole-archiving libc++ pulls in unrelated startup objects.
    if target_os == "android" {
        let ndk = PathBuf::from(
            std::env::var_os("NDK_HOME")
                .or_else(|| std::env::var_os("ANDROID_NDK_HOME"))
                .expect("Android builds require NDK_HOME"),
        );
        let prebuilt = std::fs::read_dir(ndk.join("toolchains/llvm/prebuilt"))
            .expect("Could not read the Android NDK LLVM toolchain directory")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.is_dir())
            .expect("Android NDK has no prebuilt LLVM toolchain");
        let library_triple = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
            Ok("aarch64") => "aarch64-linux-android",
            Ok("arm") => "arm-linux-androideabi",
            Ok("x86") => "i686-linux-android",
            Ok("x86_64") => "x86_64-linux-android",
            Ok(arch) => panic!("Unsupported Android architecture: {arch}"),
            Err(error) => panic!("Cargo did not provide the Android architecture: {error}"),
        };
        let library_dir = prebuilt.join("sysroot/usr/lib").join(library_triple);
        println!(
            "cargo:rustc-link-arg={}",
            library_dir.join("libc++_static.a").display()
        );
        println!(
            "cargo:rustc-link-arg={}",
            library_dir.join("libc++abi.a").display()
        );
        install_android_pdfium();
    }
    // UnRAR is also C++ on Apple platforms. Unlike Android, iOS provides its
    // C++ runtime through the SDK, but Rust does not add it automatically when
    // a transitive native archive contains C++ objects.
    if target_os == "ios" {
        println!("cargo:rustc-link-lib=c++");
    }

    // Android uses Google Identity Services and identifies the app by package
    // name plus signing certificate. Do not embed the desktop OAuth client in
    // the Android binary.
    bundle_google_oauth_client(target_os != "android");
    // On iOS the dylib is embedded into the .app bundle through the Xcode project
    // (bblanchon ships iOS PDFium as a dylib, not a static archive), so there is
    // nothing to copy next to a host binary here.
    if target_os != "ios" && target_os != "android" {
        copy_pdfium_next_to_binary();
    }
    tauri_build::build()
}

/// Put Android PDFium in Gradle's ABI-specific native library directory.
/// Android's linker can then resolve `libpdfium.so` by name from the app's
/// native namespace; asset/resource files are not loadable with `dlopen()`.
fn install_android_pdfium() {
    let (asset_dir, abi) = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => ("android-arm64", "arm64-v8a"),
        Ok(arch) => {
            println!(
                "cargo:warning=PDFium is not bundled for Android architecture {arch}; PDF support will be unavailable"
            );
            return;
        }
        Err(_) => return,
    };
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = manifest.join("lib").join(asset_dir).join("libpdfium.so");
    println!("cargo:rerun-if-changed={}", source.display());
    if !source.is_file() {
        println!(
            "cargo:warning=Android PDFium not found at {}; PDF support will be unavailable",
            source.display()
        );
        return;
    }
    let destination = manifest
        .join("gen/android/app/src/main/jniLibs")
        .join(abi)
        .join("libpdfium.so");
    std::fs::create_dir_all(
        destination
            .parent()
            .expect("PDFium destination has a parent"),
    )
    .expect("Could not create the Android native library directory");
    std::fs::copy(&source, &destination).expect("Could not install Android PDFium");
}

/// Configure the publisher's client once per build. User refresh/access tokens
/// are deliberately excluded from the generated resource.
fn bundle_google_oauth_client(include_desktop_client: bool) {
    println!("cargo:rerun-if-env-changed=COSMIC_GOOGLE_OAUTH_CLIENT_JSON");
    println!("cargo:rerun-if-changed=src/drive/client.rs");
    let explicit = std::env::var_os("COSMIC_GOOGLE_OAUTH_CLIENT_JSON");
    let path = explicit
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("google-drive-client.json"));
    println!("cargo:rerun-if-changed={}", path.display());
    let client = if !include_desktop_client {
        None
    } else {
        match std::fs::read(&path) {
        Ok(bytes) => Some(
            google_oauth_client::OAuthClient::from_google_json(&bytes)
                .unwrap_or_else(|error| panic!("Google Drive build configuration: {error}")),
        ),
        Err(error) if explicit.is_none() && error.kind() == std::io::ErrorKind::NotFound => {
            println!("cargo:warning=Google Drive is disabled in this build. Configure the publisher OAuth client as described in README.md.");
            None
        }
        Err(error) => panic!("Could not read the Google Drive build configuration: {error}"),
        }
    };
    let output = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo provides OUT_DIR"))
        .join("google-drive-client.json");
    std::fs::write(
        output,
        serde_json::to_vec(&client).expect("OAuth client is serializable"),
    )
    .expect("Could not write the bundled Google OAuth client");
}

/// Put the bundled PDFium beside the built executable.
///
/// `cargo tauri dev` and the test binaries load it from there, so copying it
/// here means PDF works from a fresh clone with no manual setup. Release
/// bundles get it through `bundle.resources` in tauri.conf.json instead.
fn copy_pdfium_next_to_binary() {
    let name = if cfg!(target_os = "windows") {
        "pdfium.dll"
    } else if cfg!(target_os = "macos") {
        "libpdfium.dylib"
    } else {
        "libpdfium.so"
    };

    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("lib").join(name);
    println!("cargo:rerun-if-changed=lib/{name}");
    if !src.exists() {
        // Not fatal: PDF reports a clear error at runtime, other formats work.
        println!("cargo:warning=PDFium not found at lib/{name}; PDF support will be unavailable");
        return;
    }

    // OUT_DIR is <target>/<profile>/build/<pkg>-<hash>/out
    let Some(target_dir) = std::env::var_os("OUT_DIR")
        .map(PathBuf::from)
        .and_then(|out| out.ancestors().nth(3).map(Path::to_path_buf))
    else {
        return;
    };

    let dest = target_dir.join(name);
    let stale = std::fs::metadata(&dest)
        .and_then(|d| d.modified())
        .ok()
        .zip(std::fs::metadata(&src).and_then(|s| s.modified()).ok())
        .map(|(dest_time, src_time)| dest_time < src_time)
        .unwrap_or(true);

    if stale {
        let _ = std::fs::copy(&src, &dest);
    }
}
