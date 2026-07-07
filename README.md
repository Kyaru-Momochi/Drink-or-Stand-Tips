# Drink or Stand Tips

一个体积很小的 Windows 桌面提醒工具，用于分别间隔提醒喝水和站立活动。

## 功能

- 后台托盘常驻运行
- 喝水和站立两套独立计时器
- 置顶游走提醒窗口，必须手动关闭
- 配置面板可调整启用状态、间隔、提醒文案、窗口尺寸和游走速度
- 支持当前用户开机启动，默认关闭
- 配置保存到 `%APPDATA%\DrinkTips\config.json`
- 单实例运行，重复启动会唤起已有实例

## 下载

从 GitHub Releases 下载 `drink-tips.exe` 后直接运行即可。

## 默认配置

- 喝水提醒：30 分钟
- 站立提醒：60 分钟
- 喝水文案：`该喝水了`
- 站立文案：`该站起来活动一下了`
- 开机启动：关闭

## 从源码构建

需要 Windows 10/11、Rust 工具链，以及 Windows 资源编译器 `rc.exe` 或 `llvm-rc.exe`。

```powershell
cargo build --release
```

构建产物位于：

```text
target\release\drink-tips.exe
```

如果系统没有 Rust，可以先安装：

```powershell
winget install --id Rustlang.Rustup -e
```

## 开发验证

```powershell
cargo fmt -- --check
cargo test
cargo build --release
```
