//! Gives the Windows program its icon, and tells Windows it never needs admin rights and draws sharply on any screen.
fn main() {
    println!("cargo:rerun-if-changed=ant.ico");
    #[cfg(windows)] {
        let mut r = winresource::WindowsResource::new(); r.set_icon("ant.ico").set("ProductName", "GreenAnt Control Centre").set("FileDescription", "GreenAnt Control Centre").set("LegalCopyright", "MIT licence");
        r.set_manifest(r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0"><trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo><application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings><dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness></windowsSettings></application><compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility></assembly>"#);
        r.compile().expect("the Windows icon and manifest");
    }
}
