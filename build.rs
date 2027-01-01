fn main() {
    #[cfg(target_os = "windows")]
    {
        if std::path::Path::new("assets/app_icon.ico").exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/app_icon.ico");
            res.set("ProductName", "Pomo Timer");
            res.set("FileDescription", "Pomo Timer 番茄钟");
            let _ = res.compile();
        }
    }
}
