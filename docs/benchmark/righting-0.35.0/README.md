# 无火转身 · 0.35.0 验证记录

[玩家 Wiki](https://deepshawn.github.io/project-infinity/wiki.html#righting) · [练习题](https://deepshawn.github.io/project-infinity/#w=4oieVwHL34FICQkBS0VFTAMBAAA) · [物理模型和信封协议](../../research/righting.md) · [独立核对结果](oracle.json)

## 配重会不会偷推飞船

在 5 × 5 格中穷举 80 条有向边，每条试 31 个运动中的时刻。Rust 测试在每个时刻前后各走十万分之一步，直接用配重坐标差和船头角差估计速度。共 2,480 次，船体自转和两个配重公转的总角动量绝对值都低于 10⁻⁸。每一笔的起止处动能为零。原路折返、反向绕格、正反两圈相消也分别检查。

第二次核对使用 Python。读入 Rust 输出的 2,640 个姿态（含端点），用独立的半径表和铰链关系推算位置，对照角动量与动能。故意改动运动数据、提示或删记录会使校验失败。

## 五张关卡能否按提示走完

| 关 | 目标角 | 最少步数 | 有向面积 | 最短路线数 |
| --- | ---: | ---: | ---: | ---: |
| 1 | 4.5° | 4 | 1 | 1 |
| 2 | −9° | 6 | −2 | 2 |
| 3 | 22.5° | 10 | 5 | 1 |
| 4 | −31.5° | 12 | −7 | 1 |
| 5 | 49.5° | 16 | 11 | 1 |

从起点按步数构图，独立用多边形叉积求部分路径的面积。相同关号、步数、端点和累积叉积归为一个状态，保留通往它的路线条数。找到最先完成对接的全部路径后，倒序求最短剩余距离和可选的下一步。共核对 2,966 个状态，其中 5 个已对接，51 个可以得到方向提示，2,910 个在预算内已经无解。无解时要撤步，不能继续指一个无法完成的方向。

```sh
set -o pipefail
cargo test --locked -p inf-physics righting
cargo test --locked -p inf-game righting
cargo run --locked -q -p inf-game --example righting | python3 benchmarks/righting.py | diff -u docs/benchmark/righting-0.35.0/oracle.json -
python3 -B -m unittest tests.test_righting
```

## 从手册走到驾驶舱

本地发行构建的 Chromium WebGL 组合跑过 29 项，WebKit 8 项，Chromium WebGPU 3 项。组合还回归了双生星港与玩家 Wiki。浏览器测试直接从折叠解法读取五条原文，把每个方向换成一次点击。另测了连续拖动、键盘撤步、出题后换路线回信、从星港带入实测角和返回时的航线。单文件 Wiki 在两个浏览器系列、九种宽度、开关脚本下读取。完整站点缓存后，断网走完转身与回航，重新联网跑过 61 项实验。

Linux X11 的 Vulkan 窗口实走了一次借角。带入 31.586338096528°，完成闭合运动后的读数为 31.5°，偏差约 0.086338°，落在 0.4° 对接容差中。首轮测试发现两屏遥测的小数位不同，现统一打印到小数点后 12 位，运算保留原精度。另修正了窄屏标题间距。

这些是开发机及浏览器模拟结果。未测手机硬件、移动 GPU 功耗、持续帧率或苹果真机安装。
