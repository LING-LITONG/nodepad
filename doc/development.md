# Nodepad 开发说明

Cargo 项目使用 Rust 2024 版语法。当前锁文件选用 GPUI Kit 1.0.0 及其配套的 GPUI。使用 `--locked` 复现开发依赖，提交依赖变更时同步更新 `Cargo.lock`。

## Windows x64 构建

以下为 Windows 原生构建流程，尚未在本项目的 Windows 环境运行。按 [GPUI Kit 安装指南](https://gpui-kit.com/zh-CN/docs/installation/)准备 Rust 稳定版 MSVC 工具链、Visual Studio 2022 的 C++ 桌面开发工具、Windows SDK 和 CMake。[GPUI 的 Windows 平台说明](https://gpui.rs/docs/platforms/windows/)列出了 Direct3D 11 和着色器编译器 `fxc.exe` 的要求。

在开发者 PowerShell 中进入仓库根目录。检查 `rustc -vV` 输出的主机为 `x86_64-pc-windows-msvc`，确认 CMake 可用，再运行测试与构建。

```powershell
rustc -vV
cmake --version
cargo test --locked
cargo build --release --locked
.\target\release\nodepad.exe "周五 待办.txt"
```

仓库包含手动触发的 [Windows prototype 工作流](../.github/workflows/windows.yml)。如在 GitHub 托管且默认分支已包含该工作流，可在 Actions 中手动运行。测试与构建成功后，工作流将 `nodepad.exe` 存为 `nodepad-windows-x64-prototype` 构建产物。仍需按 [Windows 原型验收清单](plans/2026-12-16-快速打开与编辑文本.md#windows-原型验收)单独验证桌面操作。

[Cargo 目标配置](../.cargo/config.toml)为 `x86_64-pc-windows-msvc` 启用 `+crt-static`。运行库静态链接，窗口仍使用 Windows 系统的 DirectWrite、Direct3D 11 和 ICU 等组件。

## Ubuntu 24.04 开发与测试

本次在已有编译工具和图形运行库的容器中使用 Rust 1.100.1。容器基础镜像未预装 Rust，可按 [Rust 安装说明](https://rustup.rs/)安装稳定版。若新终端找不到 Cargo，先运行 `. "$HOME/.cargo/env"`。以下命令补充常用构建依赖。

```sh
sudo apt-get update
sudo apt-get install build-essential pkg-config clang llvm libfontconfig-dev libwayland-dev libxkbcommon-x11-dev libx11-xcb-dev libssl-dev libzstd-dev libvulkan-dev
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
cargo build --release --locked
```

运行窗口还需要可用的图形会话、图形驱动和中文字体。实际启动方法见[使用说明](usage.md)。内存有限时可设置 `CARGO_PROFILE_DEV_DEBUG=0` 减少调试信息。

以下命令可在 Linux 上检查 Windows 目标的应用和测试代码，需要 LLVM 提供的 `llvm-rc`。0.3.0 增加了 Tree-sitter 的 C 源码，先按下节设置目标 C 编译器和头文件。

```sh
rustup target add x86_64-pc-windows-msvc
cargo check --locked --all-targets --target x86_64-pc-windows-msvc
```

这项检查不会生成 Windows 可执行文件。Windows 发布版还需要编译 Direct3D 着色器并链接程序。

## 交叉构建与试用包验证

2026-12-16 在 Ubuntu 上使用 Rust 1.100.1、LLVM 18、Windows SDK 10.0.26100.3916 和 MSVC 14.44.35207 的 x64 库。准备好上面的 Rust 目标后，还需要以下输入。

- 将 Windows SDK 的 UM、UCRT 及 MSVC x64 库放在链接器可查找的目录中。Linux 区分文件名大小写，注意库名和调试符号文件名。
- 0.3.0 增加语法包。用 Clang 18 的 `clang-cl` 和 `llvm-lib` 编译目标端的 C 源码。例子中的 `vc` 对应 MSVC 的 `include`，`ucrt`、`shared` 和 `um` 对应 SDK 的同名头文件目录。在 Linux 上需处理 SDK 的大小写差异，例如为 `DriverSpecs.h` 的不同引用拼写提供同文件链接。
- 用与 `Cargo.lock` 一致的 `gpui_renderer_d3d11` 的 `src/shaders.hlsl`。可从相同源码的 Windows 发布构建中取出 16 个 `.cso`，也可按该包 `build.rs` 的模块列表用 SDK 的 `fxc.exe` 编译。本次在 Wine 下运行 `fxc.exe`，对每个模块分别以 `<模块>_vertex`、`<模块>_fragment` 为入口，使用 `vs_4_1`、`ps_4_1` 和 `/O3`，输出 `<模块>_vs.cso` 和 `<模块>_ps.cso`。

以下示例中的目录需替换为实际绝对路径。在已有图形会话、Wine 和相应编译工具的环境中执行。

```sh
headers=/path/to/headers
export CC_x86_64_pc_windows_msvc=clang-cl
export CXX_x86_64_pc_windows_msvc=clang-cl
export AR_x86_64_pc_windows_msvc=llvm-lib
export CFLAGS_x86_64_pc_windows_msvc="-I$headers/vc -I$headers/ucrt -I$headers/shared -I$headers/um"
export CXXFLAGS_x86_64_pc_windows_msvc="$CFLAGS_x86_64_pc_windows_msvc"
export LIB=/path/to/x64-libs
export GPUI_SHADERS_DIR=/path/to/shaders
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=lld-link
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUNNER=/path/to/wine64
cargo clippy --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings
cargo test --locked --target x86_64-pc-windows-msvc
cargo build --release --locked --target x86_64-pc-windows-msvc
llvm-readobj --file-headers --coff-imports target/x86_64-pc-windows-msvc/release/nodepad.exe
```

发布前检查 PE 头为 AMD64 和 Windows GUI、导入表无动态 VC++ 运行库、全部 16 份着色器字节码已嵌入。0.3.0 的 Windows ZIP 包含 `nodepad.exe`、`main.cpp`、`hello.py`、`settings.json`、`周五 待办.txt` 和 `使用说明.txt`。Linux 压缩包使用 Linux 可执行文件和相同示例，保留执行权限。0.3.1 两个包增加 `alignment.txt` 与可选的 `nodepad-font.txt`，不打包系统字体。解压后比对程序字节并运行窗口检查。

Windows 目标自动化测试用 Wine 9 运行。窗口检查用 Xvfb 和 Wine 12.0-rc2，单独配置 DirectWrite、TextShaping 和文泉驿正黑字体，用 `GPUI_DISABLE_DIRECT_COMPOSITION=1` 切换显示方式，并用测试替身模拟 Wine 未实现的 Direct Manipulation 触控初始化。这些设置和组件只用于测试环境。交付的程序未修改 GPUI，压缩包不含兼容层。保留默认显示方式可在该环境复现 DirectX 初始化失败，检查系统错误对话框。

## 界面语言

`src/i18n.rs` 管理界面语言和文案。静态文案在 `messages!` 中成对添加，包含参数的提示由方法格式化。应用和 GPUI 组件共用 `zh-CN` 或 `en`。启动和切换时调用 `gpui_kit::component::set_locale`，窗口刷新时沿用各标签的编辑组件。

偏好保存在 `dirs::data_local_dir()` 下的 `Nodepad/locale`。只在切换时写入语言代码，通过同目录临时文件替换，独立于最近记录。用 `cargo test --locked i18n` 检查偏好读写，用 `cargo test --locked editor::tests::locale` 检查设置页、撤销、英文保存冲突与错误后的焦点。用 `cargo test --locked minimum_window_can_reach_settings` 验证最小窗口。测试不会改写用户的真实设置。

用 `cargo test --locked settings_choices` 检查中英文在常规、窄、矮和最小窗口中语言选项的等宽布局和两个开关的实际位置。用 `cargo test --locked settings_support_arrow_keys` 检查方向键、Tab、空格以及退出设置后正文焦点的恢复。

## 编辑器界面

- `src/editor/chrome.rs` 和 `src/editor/chrome/` 负责标题栏、视图菜单、工具栏和已打开文件树。快捷按钮与菜单将操作发送到当前文档的焦点句柄。布局保存在 `editor.json` 的 `layout` 字段。专注模式仅在内存中生效。
- `src/editor/find.rs` 管理每个标签的查找和替换输入框。字面模式通过 `set_search_query` 驱动 GPUI 的匹配、折叠展开与替换，使用 `search_session().is_active()` 判断查找状态。仅内置面板使用 `open` 标志。
- `Buffer::save_format` 表示待保存的编码、BOM 和换行，`Document::format` 记录上次读取或保存的格式。计算未保存状态和跳过重复保存时都比较两者。
- 用 `cargo test --locked editor::tests::chrome` 检查[工具栏、文件树、编码、查找与窗口边界](../tests/ui/chrome.rs)，用 `cargo test --locked toolbar_and_layout` 检查视图偏好写回和缺省值。完整模式提供另存为图标，按钮测试先通过视图菜单进入完整模式。

## 主题文件格式

[纸张](../themes/paper.json)列出完整字段，[淡紫色示例](examples/Lilac.json)只修改部分颜色。文件使用 UTF-8，可带 BOM，大小上限 64 KiB。顶层需要数字 `"version": 1`，以及 `light` 或 `dark` 中至少一项覆盖。省略的颜色沿用纸张主题对应模式的值。拒绝未知字段、空覆盖、版本不匹配和无效颜色。

| 字段 | 作用 |
| --- | --- |
| `background`、`foreground` | 正文和主界面底色与文字。两者须不透明且不同。 |
| `title_bar`、`surface`、`border`、`muted_text` | 标题栏、非活动标签与状态栏、分隔线、辅助文字。 |
| `accent`、`on_accent`、`hover` | 光标与活动标记、强调按钮文字、交互背景。 |
| `gutter`、`line_number`、`active_line` | 行号区、行号文字、当前行。 |
| `selection`、`word_match`、`bracket_match` | 编辑选区、同词提示、成对括号标记。建议用透明度保留文字可读性。 |
| `icons` | 标签和文件树的文件类型颜色。 |
| `syntax` | `keyword`、`string`、`function`、`number`、`comment`、`type` 六组语法色。 |

颜色写作 `#RRGGBB` 或 `#RRGGBBAA`，最后两位为透明通道。导出写出包含当前语法覆盖的两种完整模式。导入、导出均用同目录临时文件并拒绝覆盖重名文件。内置主题由 `include_str!` 或 `include_bytes!` 嵌入，不依赖运行目录。增加内置方案时同步更新 `BUILTINS`、`builtin` 及中英文显示名。

`editor.json` 的 `appearance.scheme` 存内置标识或本机主题目录下的 JSON 文件名。纸张省略此字段。明暗由 `appearance.theme` 决定，`appearance.palette` 的 `classic` 表示主题默认语法色。旧版无需迁移。自定义文件的导入和导出使用后台任务。打开下拉菜单时枚举名称，在启动、选择或重载时读取目标文件。主题在内存中同时保留明暗两份颜色，原文和已有标记范围在切换时复用。

运行 `cargo test --locked -- themes theme_selection_round_trips` 检查[主题文件和加载逻辑](../src/editor/themes/library.rs)、[窗口交互](../tests/ui/themes.rs)及偏好兼容。桌面检查从外观面板导入、导出，重启后确认颜色与文件名。用 Linux inotify 的 `IN_OPEN` 监视已安装的文件，输入、滚动、缩放和切换明暗时不应打开它，显式重载应打开一次。

## 窗口测试

[窗口用例](../tests/ui/mod.rs)从 `src/editor.rs` 的 `#[cfg(test)]` 入口加载，可以读取当前标签和选区。新增用例在 `tests/ui/` 下按功能分组，在 `mod.rs` 注册模块即可。基础单元测试保留在对应的源码模块。

- `cargo test --locked editor::tests::` 运行所有窗口测试。若要排查执行顺序的影响，在末尾加 `-- --test-threads=1`。
- `cargo test --locked editor::tests::search::` 只运行查找与替换用例。将 `search` 换成 `menus`、`buttons`、`focus`、`layout` 或 `tabs`，可分别检查文件菜单、保存和冲突按钮、焦点、窗口布局或标签操作。
- `cargo test --locked -- --list` 核对发现的测试。窗口用例在二进制目标内部编译，不能用 `--test ui` 单独选择。
- 测试窗口模拟鼠标和键盘，文件使用临时目录。系统文件框、输入法候选框、字体和图标的实际绘制仍需在桌面核对。
- 用 `Harness::menu` 按弹出菜单中的可见文案点击选项。若长菜单打开时目标在可见区域外，先在可见项上滚动，再调用 `click_menu_item`。示例见[窄窗口标签列表](../tests/ui/layout.rs)。

## 外观测试

- `cargo test --locked appearance` 运行[面板交互](../tests/ui/appearance.rs)和偏好用例，检查窗口实际行高、只读缩放、窄窗口控件、切换主题和配色、不同语法的 Tab 宽度、保存字节与偏好回退。
- 桌面另测鼠标点击标题栏的调色板图标以及 `Ctrl+,` 两条路径。先用 C++ 切换三套配色，再打开自动换行、空白和行尾。检查真实换行才出现折回箭头。试用另一款对齐字体，关闭并重开后检查设置，最后切回自动字体。Windows 须实测标题栏拖动、滚轮和系统主题通知。

## 代码编辑测试

- 运行 `cargo test --locked editor::tests::multi` 和 `cargo test --locked editor::tests::folds`，检查选区、撤销和保存、只读、组字、折叠菜单、跳行及查找联动。桌面验证还要检查 `Alt+单击` 的位置和 `Ctrl+Shift+[` 的实际键值。折叠后从标题行按向下键再编辑，对照磁盘行号确认跳过隐藏行。

- `cargo test --locked editor::tests::pairs` 验证光标、单次撤销、空对退格、换行、粘贴、模拟组字、只读、菜单、跨标签设置和匹配范围。实测时打开带中文的嵌套 C++ 文件，核对高亮和缩进线，再关闭补全，重启后确认输入左括号只添加一个字符。
- `cargo test --locked editor_preferences` 在临时目录检查编辑设置的写入、缺项和损坏回退。默认两项开启，缺项保留其他有效设置。

- `cargo test --locked editor::tests::lines` 用 GPUI 测试窗口执行按键和菜单操作。覆盖反选、中文、混合换行只读、组字保护、语法切换、保存和撤销。桌面验证时用带 BOM 的 CRLF 文件对比保存前后字节。

- 运行 `cargo test --locked language` 检查扩展名、回退和 21 种语法的示例。每个语法样本都要求产生至少一个带颜色的片段。分别在窗口中检查 Markdown 代码块、HTML/XML 属性和 JSON 键值的配色。
- 运行 `cargo test --locked editor` 检查缩进、撤销、行号、选区、跳转、语言切换和另存失败。运行 `cargo test --locked window_icons` 核对嵌入图标。
- 用[阶段 03 清单](plans/2026-12-16-单文件代码编辑.md#开发顺序与验收)复测发布包。输入两行相同数量的 `i` 和 `W`，末尾各加一条竖线检查等宽对齐，再打开中文注释样本确认字形。包含 BOM、CRLF 和制表符的源码只改一行，重开后与只改目标字节的预期文件比较。

### 中英文对齐检查

用 `cargo test --locked code_font` 检查字宽判定、字体优先级和回退。分别打开随包的 `alignment.txt` 和中英文混排的代码注释，用 100%、125%、150% 缩放检查末尾竖线横坐标。向“中文”后插入一个字母，保存、撤销、再保存，确认文件字节恢复。

[Notepad++ 的默认样式](https://github.com/notepad-plus-plus/npp-usermanual/blob/master/content/docs/preferences.md#style-configurator)为不同语言提供基础字体，[Sublime Text 的字体设置](https://www.sublimetext.com/docs/font.html)允许指定编辑字体。[VS Code 的字体测量实现](https://github.com/microsoft/vscode/blob/main/src/vs/editor/browser/config/fontMeasurements.ts)分别测量半角、全角、空格和数字。Nodepad 在创建编辑区时用 GPUI 的 `layout_width` 检查常用中英文字符。所有语言共用选中的正文字体，主题和菜单字体独立。使用字体本身的排版结果，保留编辑组件的光标定位和选区逻辑。

## 大文件与性能复测

- `Buffer::new` 在打开或重读时按 `document.text.len()` 判断。`LARGE_FILE_BYTES` 为 2 MiB。`large_file_wrap` 为 `None` 时读取普通标签共享的 `appearance.soft_wrap`，为 `Some` 时由本标签维护。`Editor::set_word_wrap` 统一处理各入口。编辑、切换标签和保存不重新分类。
- `cargo test --locked editor::tests::large_files` 运行[大文件窗口用例](../tests/ui/large_files.rs)。同时核对实际显示行数、普通标签偏好、阈值前后、文件尾修改、BOM 与换行、混合换行只读及中英文窄窗底栏。
- 用 `python3 scripts/performance_samples.py ../nodepad-samples` 在新目录生成[五份样本](../scripts/performance_samples.py)，约占 34 MiB，全部为 UTF-8、LF。目标已存在时会停止。样本不加入发布包。
- 分别用两个版本的解压程序打开同一份样本。使用相同的桌面、窗口大小和字体，把普通文件的自动换行设为开启。测量启动到首次编辑、连续翻页、文末输入和峰值内存。每次编辑后撤销并核对修改标记，退出后再启动。样本规格与取值方法见[性能对照](plans/2026-12-18-大文件与性能优化.md#发布程序对照)。Windows 实机另记重启后的首次启动、十次重复启动中位数、机器配置和缩放。
- 测试折行切换时打开 `long.txt`，点击底栏后等待重新排版。确认左侧行号疏密变化、标题没有星号、磁盘字节未变。关闭再打开应恢复不折行。检查 `small.cpp` 仍按普通文件的偏好显示。

## 正则查找与替换

- [查找栏](../src/editor/find.rs)分别维护每个标签的查询、替换和模式。正则查找时保留 GPUI 查找会话的大小写、全词状态，将字面查询置空，避免两套匹配同时绘制。关闭时释放高亮集合。
- [匹配与替换](../src/editor/find/pattern.rs)使用 `regex` 的 Unicode、多行模式。匹配结果保存 UTF-8 字节区间，按前后字符过滤全词。编辑后重算，切换主题只重绘。超过 10,000 处匹配时清空结果并提示，避免部分替换。
- 替换前检查引用，在原文上下文取出捕获组。选填组未命中时展开为空，未知组名或编号禁止替换。展开内容总量限制为替换区间字节数加 16 MiB。将首尾匹配间的内容合成一次编辑，到 GPUI 输入边界再换成 UTF-16 偏移。单次零宽替换跳过新插入的位置。
- 正则匹配和替换在当前线程执行，复杂表达式和长文档可能有延迟。用 `cargo test --locked editor::tests::search` 检查[当前文件查找操作](../tests/ui/search.rs)，用 `cargo test --locked window_icons_are_available_offline` 核对离线图标。发布后按[示例](usage.md#正则查找与替换)试用。

## 文件编码与换行

- [文件编解码](../src/document/encoding.rs)先匹配 BOM。无 BOM 且长度为偶数时，检查前 4096 字节中成对字节的单侧零值，至少两对且占三分之一时推断 UTF-16 字节序。其余按严格 UTF-8、GBK、GB18030 的顺序处理。固定读取编码时保留同编码 BOM，拒绝冲突。
- `encoding_rs` 的 GBK 和 GB18030 解码器接受相同的输入范围。读取后用候选编码回写并比对原始字节，区分 GBK 子集与四字节序列。对无法原样回写的映射拒绝读取。保存时拒绝替换和有损映射。UTF-16 用 Rust 的 `encode_utf16` 按所选字节序输出。转换整份文档需要额外内存。
- `Document::read_as` 保存本标签的手选读取方式。转换编码成功后，外部修改的重新加载沿用新编码。点击“自动识别”可重置。磁盘摘要始终覆盖原始字节。只有保存成功才更新格式基准，关闭时转码失败不会丢弃文档。
- `cargo test --locked encoding` 覆盖[字节用例](../src/document.rs)和[窗口操作](../tests/ui/encoding.rs)。实际试用包检查见[操作说明](usage.md#文件编码与换行)。

## 保存测试与本地归档

- 用 `cargo test --locked document` 验证格式和写入，用 `cargo test --locked editor` 验证操作、对话框响应和关闭保护。测试从临时目录创建样本，模拟写入中断、文件选择取消及保存期间继续编辑。
- 保存时创建同目录临时文件，写完后同步并替换目标。覆盖时复制普通文件权限，拒绝只读和非普通文件。文件替换可能改变文件标识、硬链接和平台特有元数据。
- 0.4.0 用 SHA-256 比较原始字节。加载时在去掉 BOM 和转换换行之前计算，保存时按写出的字节计算。切回窗口时后台检查。写回原路径或另存到同一路径时，在替换临时文件前复查目标。覆盖只允许用户确认过的磁盘版本，重新创建使用 `persist_noclobber`。已有文件的复查与替换间仍存在竞态，未使用跨进程锁。另存到其他路径的覆盖确认交给系统文件选择器。
- 运行 `cargo test --locked recent` 检查最近文件排序、持久化和清空。窗口单测使用内存记录。实测时用独立用户目录，按[阶段 04 清单](plans/2026-12-16-文件打开与管理.md#实现步骤与验收)复查拖放、读写失败、同长度外部改写和删除。
- 用 `cargo test --locked tab` 复查标签切换、批量打开、排序、滚动、重复路径、关闭保护和窄窗口。按[阶段 05](plans/2026-12-16-多标签编辑.md#步骤和验收)复测实际窗口。用 `cargo run --locked -- src/main.rs src/editor.rs src/main.rs` 检查只出现两个标签并选中第一项。
- `cargo test --locked editor::tests::prompts` 验证[提示操作](../tests/ui/prompts.rs)。已有用例使用 GPUI 的模拟对话框。新用例还显式安装 [Linux 提示视图](../src/editor/prompt.rs)，检查焦点、键盘、按钮、滚动与磁盘内容。正式程序只在 Linux 注册该视图。关闭、重读、冲突及错误共用原有的 `window.prompt` 返回索引，取消优先识别 `PromptButton::Cancel`。
- Windows 的打开、首次保存和另存为通过系统文件对话框完成。Windows 的确认提示保留原生实现。用独立 Wine 虚拟桌面发送按键前先确认警告窗口获得焦点。
- Linux 打开对话框、首次保存和另存为需要桌面文件选择服务。此次在 Ubuntu 24.04 上用会话 D-Bus、`xdg-desktop-portal` 和 `xdg-desktop-portal-gtk` 验证。X11 使用 Xvfb 和 Openbox，Wayland 使用无头 Sway 并禁用 Xwayland。检查时用临时目录保存，分别比对原件和副本的字节。具体覆盖范围见[工作日志](WORK_LOG.md#2026-12-16--020-linux-原生版验证)。
- 本地按版本放到 `releases/<版本号>/`，保存独立的 `nodepad.exe`、Windows 试用 ZIP、Linux 试用 tar.gz 和 Git 源码归档。项目的 `.gitignore` 已排除 `/target/` 和 `/releases/`，克隆后按同一目录组织试用包即可。打包时核对版本号与 `Cargo.toml` 一致，并对比解压后程序与构建产物。

### 程序图标

[程序图标](../assets/nodepad.svg)沿用[标题栏纸飞机](../src/nodepad.svg)。改图后从 SVG 分别导出 16、20、24、32、40、48、64、128、256 像素的透明 RGBA PNG，打包为[多尺寸 ICO](../assets/nodepad.ico)，将同一份 128 像素 PNG 保存为 [nodepad.png](../assets/nodepad.png)。这些产物随源码提交，普通构建无需图像工具。

- Windows 的 [build.rs](../build.rs) 按目标系统编译[资源文件](../assets/nodepad.rc)。GPUI 按编号 1 加载图标组。运行 `llvm-readobj --coff-resources nodepad.exe`，核对 GROUP_ICON 1、九个 ICON 和原有 MANIFEST。用 `cargo test --locked windows_can_load_the_gpui_window_icon` 在 Windows 目标检查实际加载。
- Linux 用 `cargo test --locked linux_window_has_an_offline_icon_and_desktop_id` 检查窗口选项。在 X11 用 `xprop WM_CLASS _NET_WM_ICON` 核对窗口。Wayland 依靠应用 ID `nodepad` 匹配[桌面文件](../assets/nodepad.desktop)，见[安装说明](usage.md#linux-试用注意事项)。
- 打包时检查两端程序均包含 128 像素 PNG 的原始字节，可拦截没有图标的同版本旧程序。仍需单独核对 Windows 资源组及原生桌面显示。

### 生成试用包

从 0.7.1 开始，在 Linux x86_64 上用 Python 3.11 或更高版本的标准库[打包](../scripts/package.py)。先按[交叉构建步骤](#交叉构建与试用包验证)准备好工具链与着色器，确保两次构建与打包使用同一 `CARGO_TARGET_DIR`。以下命令在项目根目录执行。

```sh
cargo build --release --locked
cargo build --release --locked --target x86_64-pc-windows-msvc
python3 -B -m unittest -v scripts.test_package scripts.test_performance_samples
python3 -B scripts/package.py
```

脚本从 Cargo.toml 读取版本，检查 ELF、PE 文件标记和帮助菜单中的版本字符串。输出到 `releases/<版本号>/`，已有目录会被拒绝。版本检查不能区分同版本的不同提交，打包前需从待交付提交重新构建。按上文独立检查 PE 架构、导入表和着色器。

两端均包含[使用说明模板](../scripts/使用说明.txt)生成的说明和十一份示例。0.8.0 增加四份编码样本，由 Python 编码器生成，打包单测对照固定字节。打包后核对 [main.cpp](examples/main.cpp)、[对齐样本](examples/alignment.txt)、[字体配置](examples/nodepad-font.txt)和[中文路径样本](examples/周五%20待办.txt)为 UTF-8 BOM 和 CRLF。[hello.py](examples/hello.py)、[settings.json](examples/settings.json) 与 [Lilac.json](examples/Lilac.json) 使用无 BOM 的 UTF-8 和 LF。解压后比对程序字节与执行权限，再按[集中验收清单](plans/2026-12-18-试用包与集中验收.md)验证。

源码包单独从已提交的 Git 版本生成。例如 1.0.0-rc.1 使用 `git archive --format=zip --prefix=nodepad/ -o releases/1.0.0-rc.1/Nodepad-1.0.0-rc.1-source.zip HEAD`。核对 ZIP 注释里的提交号、文件清单和内容，排除本地规则、协作记录、构建缓存及试用包。

打包脚本在版本目录生成 `SHA256SUMS`，包含两份二进制包和独立的 Windows 程序。核对源码归档后，在该目录执行以下命令补入源码校验值并检查四项。第一条命令只需执行一次。

```sh
sha256sum Nodepad-1.0.0-rc.1-source.zip >> SHA256SUMS
sha256sum -c SHA256SUMS
```

## 代码入口

- `src/main.rs` 读取启动参数、创建窗口并跟随系统外观。Windows 窗口创建返回错误时，通过 `MessageBoxW` 显示错误链。
- `src/code_font.rs` 读取可执行文件旁的字体偏好、测量字宽和选择正文字体。
- `src/document.rs` 按自动识别或手选编码读取文件，记录格式，拒绝混合换行写入，提供版本比较和临时文件替换逻辑。
- `src/editor.rs` 维护窗口、标签数组和当前索引。各标签持有独立的文档及编辑组件，切换只改变当前项和焦点。
- `src/editor/tabs.rs` 管理标签栏、溢出菜单、拖动排序和切换。以编辑实体标识跟踪排序前后的当前项。
- `src/editor/close.rs` 处理单项关闭和关窗。整窗确认结束前保留已选择放弃的正文，取消或保存失败时不删除标签。
- `src/editor/files.rs` 处理文件菜单、系统多选、拖放和批量打开。后台按绝对路径和可解析的规范路径去重，Windows 同时忽略 ASCII 字母大小写。
- `src/editor/save.rs` 处理保存快照、排队、另存路径冲突和保存后的关闭。`src/editor/external.rs` 处理外部变化、重新加载和保存冲突。
- `src/recent.rs` 用 `dirs::data_local_dir()` 定位用户数据目录，以 JSON 路径数组存储最近记录。位置和清空操作见[使用说明](usage.md#打开和切换文件)。
- `src/editor/lines.rs` 在正文获得焦点时处理行命令。按 UTF-8 字节偏移计算选区和相邻行，调用 GPUI 输入接口前转换为 UTF-16 偏移。将受影响的区域一次替换，保留撤销前的选区。行注释符号由 `src/language.rs` 按当前语法提供。
- `src/settings.rs` 用 Serde 读写本地数据目录下的 `Nodepad/editor.json`。保留 `auto_close` 和 `indent_guides`，新增 `appearance`，包含 `theme`、`palette`、可选的 `scheme`、`font`、`font_size`、`tab_width`、`soft_wrap`、`show_spaces` 和 `show_endings`。宽度 0 表示按语法选择。外观段格式错误时单独恢复默认值。保存时保留有效 JSON 对象中的其他顶层字段。编辑设置与界面语言共用临时文件替换逻辑。创建、重新加载及切换语法时按 `Language::is_code` 应用 GPUI 补全和参考线设置。
- `src/editor/themes.rs` 将颜色应用到窗口、代码语法和标记。内置和自定义文件处理见[主题文件格式](#主题文件格式)。
- `src/editor/appearance.rs` 管理跨标签显示设置。仅在系统模式响应系统外观通知。捕获正文内的 Ctrl 滚轮事件，避免缩放同时滚动。面板位于 `src/editor/appearance/panel.rs`，行尾绘制位于 `src/editor/appearance/endings.rs`，根据可见正文的物理行末坐标绘制折回箭头，跳过折叠区域。
- `src/editor/multi.rs` 用 `unicode-ident` 的 XID_Continue 判断标识符边界。按 UTF-8 字节从 Rope 逐字扫描，复用 GPUI 多选区与撤销机制。独立的范围标记随编辑失效，避免修改查找会话。自动高亮限制文档大小和标记数量，主动选择超过 1,000 项时保留原选区，防止只改掉一部分匹配。
- `src/editor/folds.rs` 用组件的语法折叠候选和显示映射处理当前块、全部折叠或展开。点击行号旁箭头后检查光标是否被隐藏。跳行与选词先展开目标所在的范围。桌面后端可能把 Shift 加方括号转换成大括号，两种事件都绑定到同一操作。
- `src/editor/brackets.rs` 按标签缓存 Tree-sitter 语法树。通过 `InputEditsEvent` 更新字节与行列偏移，切换语法时丢弃缓存。仅当单光标靠近括号时才按需从 Rope 分块解析，复用组件注册的语法。解析进度回调以 5 毫秒为预算，超时后跳过当前版本的高亮，下次编辑后可重试。用 `RangeDecorationCollection` 标记同一语法节点的两个定界符，范围变化时才通知重绘。
- `src/editor/indent.rs` 处理回车。JSON 单光标换行按字节扫描光标前的文本，不复制整份文件。双引号字符串中的括号与转义引号不参与层级计算。耗时随光标前的文本量增长，超大 JSON 尚未专项优化。
- `src/editor/preferences.rs` 通过「文件 → 设置…」打开 GPUI 对话框。界面语言和代码编辑开关直接使用当前编辑器的偏好。测试通过 `Harness::change_language` 进入设置页，关闭按钮在 `window.within("dialog")` 范围内查找，避免点到 Windows 窗口控件。
- `src/editor/navigation.rs` 管理底栏语法菜单和行号跳转。
- `src/language.rs` 定义后缀、语法标识和缩进宽度。XML、INI、PowerShell 使用各自语法包的高亮查询，其余使用 GPUI Kit 的配置。
- [窗口测试入口](../tests/ui/mod.rs)管理测试模块和公用的 `Harness`。模拟输入无法验证系统输入法的候选框位置。
