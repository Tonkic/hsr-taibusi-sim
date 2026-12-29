# 太卜司 · HSR Taibusi Sim

[![Windows Development Build](https://github.com/Tonkic/hsr-taibusi-sim/actions/workflows/windows.yml/badge.svg)](https://github.com/Tonkic/hsr-taibusi-sim/actions/workflows/windows.yml)

**《崩坏：星穹铁道》非官方战斗模拟、行动轴规划与配装优化工具。**

用同一套队伍和随机种子比较不同出手顺序，检查每一步的战技点、能量和伤害变化。Rust 负责结算与搜索，Svelte 和 TypeScript 提供浏览器工作台。界面以中文为主。

An unofficial **Honkai: Star Rail combat simulator and build optimizer**. Compare action sequences, inspect individual turns and search for team loadouts. The Rust engine runs locally; the browser UI is in Chinese.

## Windows x64 下载 · Download

[下载最新桌面版 · Latest release](https://github.com/Tonkic/hsr-taibusi-sim/releases/latest) · [全部版本 · All releases](https://github.com/Tonkic/hsr-taibusi-sim/releases)

- **安装版**：选择 `-setup.exe`。**免安装版**：解压 `-portable.zip`，保留 `runtime` 目录并运行 `taibusi.exe`。
- **工作台**菜单可切换合成演示与本机演算，也可在浏览器中打开同一服务。首次使用默认空目录时显示演示。实际演算需另备授权数据。
- Windows 需要 WebView2。当前程序未签名，请用 `Get-FileHash` 对照 `SHA256SUMS.txt` 核对下载内容。不要下载自动生成的源码包来安装。

Choose the installer or extract the entire portable ZIP and launch `taibusi.exe`. Both use WebView2 and include a scripted demo. Binaries are unsigned; verify the supplied SHA-256 checksums.

日常提交只做测试或生成保留 7 天的 [开发构建](https://github.com/Tonkic/hsr-taibusi-sim/actions/workflows/windows.yml)。正式版仅由维护者手动发布。Development builds are not releases.

## 试用 · Try it

| 模式 / Mode | 适合 / Use it for |
| --- | --- |
| **模拟预览 / Demo** | 用合成样例完成一次普攻、回看结果。Only a scripted first turn; no game data or Rust installation required. |
| **本机演算 / Local engine** | 实际搜索、复算和配装。Requires compatible, separately obtained data and encounter files. |

在仓库根目录使用 Node.js 24 运行以下命令，或在 Codespaces 中执行并以 **Private** 方式打开端口 15174。Run from the repository root:

```sh
npm ci --prefix frontend
npm --prefix frontend run preview:cloud
```

打开 `http://127.0.0.1:15174/`，保持 E1 为目标，按两次 **F** 确认普攻，再按 **R** 查看变化。Press **F** twice, then **R** to inspect the simulated turn.

## 真实演算 · Run the engine

从 [Windows Actions](https://github.com/Tonkic/hsr-taibusi-sim/actions/workflows/windows.yml) 的成功构建下载程序，或自行编译。完整数据、账号、游戏文件、攻略和美术资源不随项目发布。模型只覆盖已实现的规则，模拟结果不是官方结算。

Windows builds are available as workflow artifacts. Bring your own authorized data. The engine listens on loopback only. Simulation results are model estimates, not official game calculations.

[安装、使用与开发文档 · Documentation](llmdoc/start.mdx)

## 声明 · Notice

非官方玩家项目，与 HoYoverse 无隶属关系。请勿在问题反馈中附带个人导出、UID、访问令牌或本机路径。

Not affiliated with or endorsed by HoYoverse. Game names and assets belong to their respective owners. See `crates/engine/MODEL4-NOTICES.txt` for upstream rule credits. No license for third-party game assets or data is granted here.
