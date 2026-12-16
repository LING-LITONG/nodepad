# Nodepad

用 Rust 和 GPUI Kit 开发的轻量文本编辑器，优先支持 Windows。

**当前是试用原型，修改只保留在内存中，关闭窗口后会丢失。** 已在 Linux 虚拟桌面验证打开和输入，Windows 发布版构建与实机验收待完成。

准备好[开发环境](doc/development.md)后，在仓库根目录运行 `cargo run --locked`，或用 `cargo run --locked -- "周五 待办.txt"` 打开已有的 UTF-8 文件。

[操作与截图](doc/usage.md) · [阶段 TODO](doc/TODO.md) · [全部文档](doc/README.md)
