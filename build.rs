fn main() {
    if cfg!(target_os = "windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/app.ico");
        resource.set("FileDescription", "Drink Tips");
        resource.set("ProductName", "Drink Tips");
        resource.set("OriginalFilename", "drink-tips.exe");
        resource
            .compile()
            .expect("failed to compile Windows resources");
    }
}
