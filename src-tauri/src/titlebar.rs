use tauri::{Theme, WebviewWindow};

/// Matches the native title bar to the page. `theme` is `None` when following the system,
/// `dark` is what the page actually shows.
#[tauri::command]
pub fn set_titlebar(window: WebviewWindow, theme: Option<Theme>, dark: bool) -> Result<(), String> {
    window.set_theme(theme).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR};
        // 0x00BBGGRR, same as --rail in app.css.
        let color: u32 = if dark { 0x000000 } else { 0x00F0_F1ED };
        let hwnd = window.hwnd().map_err(|e| e.to_string())?;
        // Windows 10 has no such attribute and returns an error, which only means a default colour.
        unsafe {
            DwmSetWindowAttribute(
                hwnd.0 as _,
                DWMWA_CAPTION_COLOR as _,
                (&color as *const u32).cast(),
                size_of::<u32>() as u32,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = dark;
    Ok(())
}
