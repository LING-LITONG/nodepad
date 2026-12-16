# Nodepad

用 Rust 和 GPUI Kit 开发的轻量代码编辑器，优先支持 Windows。一次打开一个文件，不需要创建项目。

**0.3.1 会为正文选择中英文对齐的字体**，一个汉字占两个半角字母的位置。打开随包的 `alignment.txt` 可检查各行竖线。支持行号、21 种语法高亮、自动缩进和按行跳转。

解压 Windows x64 试用包，把 `main.cpp` 拖到 `nodepad.exe` 上，按 `Ctrl+G`，输入 `12` 并回车。修改一行后按 `Ctrl+S` 保存。点击底栏的语言名称即可切换高亮。

支持带或不带 BOM 的 UTF-8。混合换行文件只读。已在 Linux 和 Wine 环境检查，Windows 实机验收待完成。

准备好[开发环境](doc/development.md)后，在仓库根目录运行 `cargo run --locked`，或用 `cargo run --locked -- src/main.rs` 打开源码。

[操作与截图](doc/usage.md) · [阶段 TODO](doc/TODO.md) · [全部文档](doc/README.md)
