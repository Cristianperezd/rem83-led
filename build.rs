fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "REM83 LED")
            .set("FileDescription", "Lighting control for the REM83 keyboard");
        res.compile().expect("failed to compile the Windows resource");
    }
}
