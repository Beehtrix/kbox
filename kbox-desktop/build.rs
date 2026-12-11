// Embeds the app icon into the Windows executable. gpui's Windows backend loads
// icon resource ID 1 (LoadImageW) as the window class icon, and winresource
// embeds the .ico there — so this covers Explorer, taskbar and window at once.

fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../icons/app/windows/kbox.ico");
        res.compile().unwrap();
    }
}
