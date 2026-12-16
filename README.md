# Nodepad

用 Rust 和 GPUI Kit 开发的轻量文本编辑器，优先支持 Windows。

**当前是试用原型，修改只保留在内存中，关闭窗口后会丢失。**

Windows x64 试用包已交叉构建，在 Wine 测试环境中验证了打开和编辑。Windows 实机验收待完成。解压后双击 `nodepad.exe` 打开空白页，也可以把随包的 `周五 待办.txt` 拖到程序图标上试用。

准备好[开发环境](doc/development.md)后，在仓库根目录运行 `cargo run --locked`，或用 `cargo run --locked -- "周五 待办.txt"` 打开已有的 UTF-8 文件。

[操作与截图](doc/usage.md) · [阶段 TODO](doc/TODO.md) · [全部文档](doc/README.md)
