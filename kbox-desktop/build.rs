// Embeds the app icon into the Windows executable. gpui's Windows backend loads
// icon resource ID 1 (LoadImageW) as the window class icon, and winresource
// embeds the .ico there — so this covers Explorer, taskbar and window at once.

fn main() {
    #[cfg(target_os = "windows")]
    {
        // rc.exe resolves relative paths against OUT_DIR, not the package
        // directory, so the icon must be given as an absolute path.
        let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../icons/app/windows/kbox.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon(icon.to_str().unwrap());
        res.compile().unwrap();
    }
}
