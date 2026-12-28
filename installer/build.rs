fn main() {
    println!("cargo:rerun-if-changed=../release/ViceDeck.dll");
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=app.manifest");
    embed_resource::compile("app.rc", embed_resource::NONE).manifest_required().expect("icon and manifest");
}
