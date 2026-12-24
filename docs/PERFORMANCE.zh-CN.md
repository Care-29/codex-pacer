# 性能测试：macOS arm64

[English](PERFORMANCE.en.md) · [项目首页](../README.zh-CN.md)

## 测试环境与版本

2026-12-24，Apple M4（10 核）、16 GiB 内存、macOS 26.6.2、arm64。两版本均为相同 release 构建配置，应用签名验证通过。

- **v0.1.0 发布版**（源码标签 [v0.1.0](https://github.com/Care-29/codex-pacer/tree/v0.1.0)）：二进制 SHA-256 `737b72a587c478c95fe3c8e1f42d3f7e1786565cba0eb85cc64e79128b22f3c1`。
- **未发布 RPC 重构候选版**（对应公开源码 [50f50b3](https://github.com/Care-29/codex-pacer/commit/50f50b35773d5eb231f50ec75c8602732ca2d12f)，内部版本号仍为 0.1.0）：二进制 SHA-256 `3fec2ebd7eb889e3f129fdef8a3f6301ee4ba7158d7542998cb707fc20a4370b`。

两者分别为已公开发布包与独立编译的未上传候选。发布 DMG 4.65 MiB、应用包逻辑文件大小 11.04 MiB；候选 DMG 5.09 MiB、应用包 11.10 MiB，均不含用户数据、独立 Codex 与系统 WebKit。

## 发布应用实测

| 场景 | 版本 | 通过 | 主进程 RSS：中位 / p95 / 峰值（MiB） | 主进程 CPU：中位 / p95 / 峰值（单核 %） | 完成时间：中位 / p95 / 最大（秒） |
|---|---|---:|---|---|---|
| 合成 UI 操作 | 发布版 | 3/3 | 96.16 / 106.55 / 107.20 | 4.21 / 27.29 / 54.84 | 8.133 / 10.338 / 10.338 |
| 合成 UI 操作 | 候选版 | 3/3 | 99.06 / 107.88 / 108.73 | 4.17 / 18.34 / 61.55 | 8.120 / 9.620 / 9.620 |
| 关闭窗口后模拟交付 | 发布版 | 3/3 | 104.30 / 104.86 / 104.86 | 0 / 68.08 / 68.08 | 1.236 / 1.284 / 1.284 |
| 关闭窗口后模拟交付 | 候选版 | 3/3 | 104.68 / 105.39 / 105.39 | 0 / 68.83 / 68.83 | 1.214 / 1.233 / 1.233 |

- 启动就绪（仿真 UI 首个 checkpoint，并非连接真实账号）：发布版 0.376 / 0.423 / 2.323 秒，候选版 0.380 / 0.393 / 0.947 秒（按最小/中位/最大列示）。缓存及同期负载未控制。
- 实际测试包以 `--ui-smoke` 和 `--background-smoke` 运行，隔离 HOME、内存 SQLite、仅合成任务。UI 涵盖草稿、保护、任务、主题、日期及恢复等操作。以脚本最后成功标记计算完成时间；后台用例包含定时等待。
- RSS 和累计 CPU 时间每约 0.2 秒读取一次，排除已退出进程；CPU 为相邻采样之间的 CPU 时间差/墙钟时间差，100% = 单个逻辑核。RSS/CPU 为合并样本的中位数和最近秩 p95。发布/候选 UI 各 114/111 个 RSS 样本、111/108 个 CPU 区间；背景每版本 18 个 RSS 样本、15 个 CPU 区间。观测到的进程树均仅主进程；独立 WebKit/XPC、WindowServer 等开销未归属，**以上不是应用总内存或总 CPU**。每版本仅 3 次运行，完成时间 p95 仅作描述。

两版本均通过，整体体验指标相近；少量样本变化不构成优化效果或回归的充分证据。此处没有实际 RPC 网络调用，不代表真实请求延迟改善。长期完全空闲 RSS/CPU、耗电、实际动画帧率、真实账号调度和独立 WebKit 开销均未得到可靠测量；隐藏 demo 启动未成功，因此没有用可见的第二窗口代替静置测试。

## 普通运行补充观测（本地开发构建，非上述 release 二进制）

新改造的本地开发构建正常运行，开始/结束时待发任务和未决尝试均为零；被动采样 75.14 秒，约 0.5 秒一次，共 135 个 RSS 样本、134 个 CPU 时间区间，不干预账号、窗口或任务。交互状态、系统同期负载不受控，因此不是长期受控空闲性能测试。

| 指标 | 中位 / p95 / 最大 |
|---|---|
| 主进程 RSS（MiB） | 93.81 / 94.88 / 94.88 |
| 可归属父子进程 RSS 相加（MiB） | 94.22 / 166.72 / 187.05 |
| 主进程 CPU（单核 %） | 1.80 / 3.62 / 12.52 |
| 已观测父子进程 CPU 下界（单核 %） | 1.80 / 3.68 / 12.52 |

9 个样本观察到子进程，最多 4 个。父子 RSS 相加会重复计入共享内存，并非实际独占总内存；短暂子进程可能漏采，CPU 是观测下界。独立 WebKit/XPC、WindowServer 仍未计，不能承诺整应用真实空闲或全进程资源；也不能与 release 合成操作作直接横向对比。

## 组件基准（发布源码）

纯离线数据。Rust release 核心使用内存 SQLite，全部为未来到期待发任务，每档 3 个独立 store × 30 轮，测 `fixture_tick` 扫描/计划耗时，不发起提交。

| 合成待发任务数 | 轮数 | 中位 / p95 / 最大（ms） |
|---:|---:|---|
| 0 | 90 | 0.049 / 0.091 / 0.143 |
| 10 | 90 | 0.120 / 0.145 / 0.200 |
| 100 | 90 | 0.692 / 0.733 / 0.768 |
| 500 | 90 | 3.229 / 3.378 / 3.493 |
| 1,000 | 90 | 6.346 / 8.861 / 10.605 |

原生 NSWindow 隐藏布局基准（clang `-O2`，6 主题 × 50轮，动画被测试模式禁用）：收缩 0.531 / 0.795 / 7.437 ms；双环离屏绘制 0.132 / 0.165 / 1.720 ms；恢复 0.580 / 0.910 / 4.454 ms（中位 / p95 / 最大）。正常 morph 配置为 0.22 秒；这些是 CPU 端组件耗时，不是完整动画帧延迟或 GPU FPS，也不是应用总资源使用。

同一组公开复现脚本在当前候选源码再次验证：两种隔离 smoke、300 次原生布局和 450 次合成调度均通过；1,000 待发的复测中位 / p95 / 最大为 6.21 / 6.64 / 7.45 ms。该复测不是受控跨版本性能差异实验。

## 复现

在仓库根目录，先构建要测试的 release app。以下只执行本地仿真，不连接真实账号或改用户任务。不要用普通启动或 `--panel-smoke` 替代。

```sh
# 指定刚构建的应用路径；每个版本使用独立输出目录。
python3 -B scripts/performance/measure.py '/path/to/Codex Pacer.app' \
  --runs 3 --out build/performance-results

mkdir -p build/performance-results
clang -O2 -fobjc-arc -fblocks -Wall -Werror -framework AppKit -framework QuartzCore \
  -I desktop/native scripts/performance/capsule-bench.m \
  -o build/performance-results/capsule-bench
build/performance-results/capsule-bench > build/performance-results/native.csv

CARGO_TARGET_DIR="$PWD/build/performance-results/scheduler-target" \
  cargo run --locked --release --manifest-path scripts/performance/scheduler/Cargo.toml
```

脚本输出每次运行的 CSV 及 JSON，便于复核。建议空闲环境复测、多次重复，并单独测量 WebKit 和能耗后再做整应用资源承诺。
