fn main() {
    println!("cargo:rerun-if-changed=winviron.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_manifest::embed_manifest_file("winviron.manifest")
            .expect("could not embed the Windows application manifest");
    }
}
