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

## Ubuntu 24.04 开发与测试

本次在已有编译工具和图形运行库的容器中使用 Rust 1.100.1。容器基础镜像未预装 Rust，可按 [Rust 安装说明](https://rustup.rs/)安装稳定版。若新终端找不到 Cargo，先运行 `. "$HOME/.cargo/env"`。以下命令补充常用构建依赖。

```sh
sudo apt-get update
sudo apt-get install build-essential pkg-config clang llvm libfontconfig-dev libwayland-dev libxkbcommon-x11-dev libx11-xcb-dev libssl-dev libzstd-dev libvulkan-dev
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
```

运行窗口还需要可用的图形会话、图形驱动和中文字体。实际启动方法见[使用说明](usage.md)。内存有限时可设置 `CARGO_PROFILE_DEV_DEBUG=0` 减少调试信息。

以下命令可在 Linux 上检查 Windows 目标的应用和测试代码，需要 LLVM 提供的 `llvm-rc`。

```sh
rustup target add x86_64-pc-windows-msvc
cargo check --locked --all-targets --target x86_64-pc-windows-msvc
```

这项检查不会生成 Windows 可执行文件。Windows 发布版还需要编译 Direct3D 着色器并链接程序。

## 代码入口

- `src/main.rs` 读取启动参数、显示读取错误、创建窗口并跟随系统外观。
- `src/document.rs` 读取 UTF-8 文件，判断混合换行，在内存中整理换行符。
- `src/editor.rs` 负责标题栏、文本区、只读状态和试用提示。
- `src/editor/tests.rs` 在 GPUI 测试窗口中验证输入和快捷键。模拟输入无法验证系统输入法的候选框位置。
