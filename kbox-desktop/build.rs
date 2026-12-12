// Embeds the app icon into the Windows executable. gpui's Windows backend loads
// icon resource ID 1 (LoadImageW) as the window class icon, and winresource
// embeds the .ico there — so this covers Explorer, taskbar and window at once.

fn main() {
    #[cfg(target_os = "windows")]
    {
        // rc.exe resolves paths against its own working directory and fails
        // on `..` segments mixed with forward slashes, so it needs the icon
        // as a resolved, backslash-only absolute path.
        let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("icons")
            .join("app")
            .join("windows")
            .join("kbox.ico")
            .canonicalize()
            .expect("icons/app/windows/kbox.ico not found; run ./icons/build-icons.sh");
        let icon = icon.to_str().unwrap();
        let icon = icon.strip_prefix(r"\\?\").unwrap_or(icon);

        let mut res = winresource::WindowsResource::new();
        res.set_icon(icon);
        res.compile().unwrap();
    }
}
