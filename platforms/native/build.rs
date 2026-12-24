//! Gives the Windows program its icon, its version and its manners.
fn main() {
    #[cfg(windows)]
    windows();
}
#[cfg(windows)]
fn windows() {
    println!("cargo:rerun-if-changed=../../assets/icon/infinity.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("../../assets/icon/infinity.ico").set("ProductName", "掌中无限 · PROJECT ∞").set("FileDescription", "掌中无限 · PROJECT ∞").set("LegalCopyright", "MIT").set_manifest(include_str!("../windows/infinity.manifest"));
    if let Err(e) = r.compile() { println!("cargo:warning=没有图标：{e}") }
}
