# 画中追影 · 0.52.0 复算

## 从两支笔到两次相遇

在项目根目录执行以下命令。

```sh
set -o pipefail
cargo run --locked --quiet -p inf-game --example inkwalk -- --shadow | python3 benchmarks/inkshadow.py | diff -u docs/benchmark/inkshadow-0.52.0/appointments.json -
python3 -B -m unittest discover -s tests -p 'test_inkshadow.py'
cargo test --locked -p inf-game shadow -- --nocapture
cargo test --locked -p inf-game touch_sheets_fit_short_tall_square
```

[Rust 采样](../../../game/examples/inkwalk/shadow.rs)使用[画中迷城的 386 封信](../inkwalk-0.50.0/README.md)。每封先按其唯一简单路径走，再分别在第一条路口折返 1 次、4 次和 41 次。最后一种必定超过 32 步。输出原始画信、折返次数、保留的旧路与省略步数、两次相遇、按提示走出的新路和从起点一直等到错过后的回退时刻。

[独立程序](../../../benchmarks/inkshadow.py)从画信里的墨点重建街道。裁去两端以外的叶节点得到旧路。用每拍可到达的格子集合重新选出相遇点。从最后一束光向前递推，遇到相约的一拍只留下指定的格子。检查新路的每一步都相邻或原地等待，仍能准时接到两束光。回退必须停在仍然容许从起点出发的最晚一拍。

## 测量

[结果](appointments.json)包含 1,544 条路线。反向逐拍累计 487,467 个可继续完成目标的「格子、拍号」组合。这些组合按每条路线分别计数，并未要求每个中间状态都能从起点到达。长路共收起 24,220 步折返。

| 两次相遇中，井口之外的次数 | 采用最短路的画信 |
| --- | ---: |
| 0 | 1 |
| 1 | 309 |
| 2 | 76 |

这些是合成样本，实际来信的比例可能不同。任意双色画信都有解的依据见[可达条件](../../research/inkshadow.md)。

| 旧路 | 第一次相遇 | 第二次相遇 | 从起点一直等待后退回 |
| --- | --- | --- | --- |
| 两次样字，十步 | 第 4 拍，9 | 第 10 拍，31 | 第 1 拍 |
| 两次样字，开头多一次折返 | 第 6 拍，9 | 第 12 拍，31 | 第 3 拍 |
| Wiki 流星来信，十四步 | 第 4 拍，9 | 第 14 拍，31 | 第 1 拍 |

流星来信是额外验证。测试从内置手册解开同一封画信，独立检查 Wiki 的两次接光。故意缩短脚步、跳过一格、改掉相会时刻或纸层、捏造回退位置均会被拒绝。十二步的实验还记录两条路每一拍的平面距离和纸层差。它的原生和 Wasm 状态摘要均为 `95d4276e93466312`。

## 比较浏览器和原生窗口

[窗口记录](window.json)取自 Linux 的 X11 操作，绘制接口为 Vulkan，驱动为 llvmpipe。保留初始、晚一步、回退和重新走完十步的共 13 个观察点。旧街景的落地物理拍号可能因点击时间而变，追影只读取已经落地的格号。

从网页工作流的 `live-evidence.zip` 和原生工作流的 `proof-linux-x64.zip` 解出对应的操作日志。下面的两个参数分别指向解出的 `live.json` 和 `inkwalk/inkwalk.json`。也可单独检查一份记录或一次传入多份。

```sh
python3 -B benchmarks/inkshadow_replay.py live.json inkwalk/inkwalk.json
python3 -B -m unittest discover -s tests -p 'test_inkshadow_replay.py'
```

[对照程序](../../../benchmarks/inkshadow_replay.py)用上一版迷城独立重建的通路、相遇约束和逐拍可达集，核对各次点击后的 13 个字段。每格的邻接位共 32 个，即使玩家没走过的岔路也会核对。浏览器还要有 3 张断网截图的记录和一次失败的网络探测。窗口记录按键名排序后的 SHA-256 为 `7684605a2a94d62fa6cf39221d693fd9c90d9ea164c4baf4a48e044f859359d6`。测试逐一翻转 416 个邻接位，确认每次都会报错。
