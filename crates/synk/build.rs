fn main() {
    println!("cargo:rerun-if-changed=synk.rc");
    println!("cargo:rerun-if-changed=synk.ico");
    embed_resource::compile("synk.rc", embed_resource::NONE).manifest_optional().unwrap();
}
