# Nodepad

用 Rust 和 GPUI Kit 开发的轻量代码编辑器，优先支持 Windows。可以直接打开多份源文件，不需要创建项目。

**0.6.2 增加[多光标与代码折叠](doc/usage.md#多光标与代码折叠)。** 用 `Ctrl+D` 逐个选中同名词，`Ctrl+Shift+L` 选中全部，`Alt+单击` 添加光标。点击行号旁的箭头可以收起代码块。

**0.6.1 增加[括号与缩进辅助](doc/usage.md#括号与缩进辅助)。** 输入左括号或引号时按语法自动补齐。把光标移到括号旁，蓝色背景会标出配对的两端。可以在“编辑”菜单分别开关自动补全和缩进参考线。

**0.6.0 增加[代码行编辑](doc/usage.md#代码行编辑)。** 选中代码按 `Ctrl+/` 切换行注释，按 `Alt+↑` 或 `Alt+↓` 上下移动。左上角“编辑”菜单还提供复制行、删除行和调整缩进。

**支持[简体中文和英语](doc/usage.md#切换界面语言)。** 点击左上角的“简体中文”或“English”即可切换，重新启动时沿用上次选择。

To switch to English, open **简体中文** next to **编辑** in the top left and select **English**.

**多标签编辑。** 按 `Ctrl+O` 多选文件，或把文件一起拖进窗口。用 `Ctrl+Tab` 切换，按 `Ctrl+W` 关闭。每个标签保留自己的光标、滚动位置和撤销记录。关闭有修改的标签时会先询问，写回原文件前会检查磁盘版本。

正文自动选择中英文对齐的字体，一个汉字占两个半角字母的位置。打开随包的 `alignment.txt` 可检查各行竖线。支持行号、21 种语法高亮、自动缩进和按行跳转。

解压 Windows x64 试用包，双击 `nodepad.exe`，把 `main.cpp` 拖到窗口中，按 `Ctrl+G`，输入 `12` 并回车。修改一行后按 `Ctrl+S` 保存。点击底栏的语言名称即可切换高亮。

支持带或不带 BOM 的 UTF-8。混合换行文件只读。0.4.0 和 0.5.0 均已通过用户验收。

准备好[开发环境](doc/development.md)后，在仓库根目录运行 `cargo run --locked`，或用 `cargo run --locked -- src/main.rs` 打开源码。

[操作与截图](doc/usage.md) · [阶段 TODO](doc/TODO.md) · [全部文档](doc/README.md)
