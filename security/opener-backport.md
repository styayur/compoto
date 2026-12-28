# Desktop opener and RUSTSEC-2026-0724

The desktop feature enables tauri-plugin-opener. Its Linux and BSD file
manager integration depends on zbus 5.9 through the 5.x line. The advisory
requires 6.9.0 or newer. The Windows executable and the default CLI do
not link that D-Bus adapter. The lockfile is shared across targets.

The desktop subset in vendor/tauri-plugin-opener comes from the
[2.7.3 crate](https://crates.io/api/v1/crates/tauri-plugin-opener/2.7.3/download)
with SHA-256 `54592c6718b42ab198bf11bda6a428a3553ca2f2f8e506df56f6a063ec328331`,
[revision 8c588be](https://github.com/tauri-apps/plugins-workspace/tree/8c588be430d803019702f401e80b7cd5f1949aea/plugins/opener).
Keep both upstream license texts, SPDX record and copyright headers.
The package is Apache-2.0 OR MIT. Preserve the MIT notice in distributions.

Compoto changes the normalized Cargo manifest's zbus requirement and
ports the Linux/BSD reveal implementation in src/reveal_item_in_dir.rs
to asynchronous proxies driven on the existing worker thread. Preserve
the FileManager1 call and first-path portal fallback. The other source
files, build script, permissions, JavaScript and README are upstream.
Mobile projects and upstream development files are omitted. Compoto ships
a Windows desktop application.

Verify with cargo audit, cargo deny, the desktop feature build, and
`cargo tree --locked --manifest-path src-tauri/Cargo.toml --features desktop --target all -i zbus`.
Remove the local patch when the upstream plugin resolves a fixed zbus,
then repeat those checks and the native desktop tests.
