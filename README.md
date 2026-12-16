# Nodepad

用 Rust 和 GPUI Kit 开发的轻量代码编辑器，优先支持 Windows。一次打开一个文件，不需要创建项目。

**0.4.0 可以直接在窗口里切换文件。** 按 `Ctrl+O` 打开，按 `Ctrl+N` 新建，或拖入单个文件。左上角“文件”菜单可重开最近文件。有未保存的修改时，切换前会询问是否保存。写回原文件前会检查磁盘版本。

正文自动选择中英文对齐的字体，一个汉字占两个半角字母的位置。打开随包的 `alignment.txt` 可检查各行竖线。支持行号、21 种语法高亮、自动缩进和按行跳转。

解压 Windows x64 试用包，双击 `nodepad.exe`，把 `main.cpp` 拖到窗口中，按 `Ctrl+G`，输入 `12` 并回车。修改一行后按 `Ctrl+S` 保存。点击底栏的语言名称即可切换高亮。

支持带或不带 BOM 的 UTF-8。混合换行文件只读。已在 Linux 和 Wine 环境检查，Windows 实机验收待完成。

准备好[开发环境](doc/development.md)后，在仓库根目录运行 `cargo run --locked`，或用 `cargo run --locked -- src/main.rs` 打开源码。

[操作与截图](doc/usage.md) · [阶段 TODO](doc/TODO.md) · [全部文档](doc/README.md)
