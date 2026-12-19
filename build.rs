fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/nodepad.rc");
        println!("cargo:rerun-if-changed=assets/nodepad.ico");
        embed_resource::compile(
            "assets/nodepad.rc",
            embed_resource::ParamsIncludeDirs(["assets"]),
        )
        .manifest_required()
        .expect("failed to embed the Nodepad application icon");
    }
}
