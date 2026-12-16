# Nodepad

用 Rust 和 GPUI Kit 开发的轻量文本编辑器，优先支持 Windows。

**0.2.0 已支持保存。** 解压 Windows x64 试用包，把 `周五 待办.txt` 拖到 `nodepad.exe` 上，修改一行并按 `Ctrl+S`。用 `Ctrl+Shift+S` 另存为。未保存的修改会在标题栏标星，关窗时会提示保存。

本版支持 UTF-8，混合换行文件只读。请先用示例文件试用。Windows 版已在 Wine 下测试，0.2.0 的 Windows 实机验收待完成。

准备好[开发环境](doc/development.md)后，在仓库根目录运行 `cargo run --locked`，或用 `cargo run --locked -- "周五 待办.txt"` 打开已有文件。

[操作与截图](doc/usage.md) · [阶段 TODO](doc/TODO.md) · [全部文档](doc/README.md)
