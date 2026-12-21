//! 嵌入应用图标与版本信息。
//!
//! 注意：`gpui_platform` 在 Windows 上强制开启 `gpui/windows-manifest`，
//! 清单已由它注入；这里只追加 ICON / VERSIONINFO 这类非清单资源，
//! 否则会出现 MANIFEST 资源重复（CVT1100）。

fn main() {
    println!("cargo:rerun-if-changed=resources/app.rc");
    println!("cargo:rerun-if-changed=resources/app.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let resources = std::path::Path::new("resources");
    let _ = embed_resource::compile(
        resources.join("app.rc"),
        embed_resource::ParamsIncludeDirs([resources]),
    );
}
