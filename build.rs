fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "REM83 LED")
            .set("FileDescription", "Control de iluminación del teclado REM83");
        res.compile().expect("no se pudo compilar el recurso de Windows");
    }
}
