# 暗星天平 0.27.0 · 轨道复算

记录取自 Linux x86-64 上的共享核心和独立 Python 解算器。范围是这三关的完整离散参数表，包含新星场会避开的零步初始格。没有用每秒帧数或 GPU 画面判定物理解是否一致。

## 重现

在仓库根目录执行下列命令。脚本仅用 Python 3.10 及以上版本的标准库。对照文件为 [oracle.json](oracle.json)。

```sh
set -eo pipefail
cargo run --locked --quiet -p inf-game --example dark_star | python3 benchmarks/dark_star.py > dark-star.local.json
diff -u docs/benchmark/dark-star-0.27.0/oracle.json dark-star.local.json
cargo test --locked -p inf-game dark_star -- --nocapture
cargo test --locked -p inf-game dark_trails -- --nocapture
python3 -B -m unittest discover -s tests -p 'test_dark_star.py'
```

[导出器](../../../game/examples/dark_star.rs) 每行只写关卡、X 格、Z 格、质量下标、正负侧、仪器，以及六个时刻的整数读数。仪器 0 是相机，1 是光谱，2 至 4 依次沿 Y 推三颗亮星，5 至 7 沿 W 推。每个时刻的每颗亮星按 X、Z 排列，光谱会追加一列。脚本先验键集、列数和重复行，再进行比较。

[独立解算器](../../../benchmarks/dark_star.py) 从初值出发，用两个复数分别存储 XZ 和 YW，按实数距离计算成对引力。每天用经典 RK4 积分，不读取 Rust 的轨迹、合力或子步。初算读数与导出表不同，或离舍入边界不到 0.0001 个读数单位时，整组改用半日和四分之一日步长重算。两种加密步长都要与游戏整数相符。这里校验的是量化后的读数，不要求原始浮点数逐位相同。修改单个像素、漏行或重复行均有反例测试。

| 参数组合 | 底片数 | 不同底片数 |
| --- | ---: | ---: |
| 平面 | 81 | 81 |
| 视线深度，只有位置 | 810 | 405 |
| 视线深度，加入光谱 | 810 | 810 |
| 第四维，只有位置 | 810 | 405 |
| 第四维，分别沿 Y 推三颗星 | 每颗 810 | 每颗 405 |

第四维沿 W 推星的 2,430 张底片也逐个复算，合计 7,371 张，279,936 个整数，69 组加密步长。405 对镜像中，0 对无解，69 对只有一颗星可用，189 对有两颗，147 对三颗均可。每对都取最大分离量，最小 2 像素，最大 77 像素。对于这套初始条件，选取第零天在像面上最靠近候选位置的亮星覆盖 405 对。

## 相邻调整的可达性

Rust 测试 `the_local_hint_never_traps_the_player` 用每个目标与每个不同的起点做有序配对。忽略尚不能由相机分辨的正负号。逐一求出相邻步中弯曲差最低的一步，再按差值从小到大计算到达目标所需步数。差值只给提示使用，通关要逐项比对整数底片。

| 关卡 | 有序配对 | 非零差值范围 | 最小改进 | 最长路径 |
| --- | ---: | ---: | ---: | ---: |
| 平面 | 6,480 | 14–168 | 5 | 16 |
| 光谱 | 163,620 | 12–182 | 3 | 20 |
| 第四维 | 163,620 | 15–217 | 3 | 20 |

在 Linux 上安装 Xvfb、xdotool、ImageMagick、Mesa 后，可运行 `cargo build --locked -p inf-native`，再运行 `xvfb-run -a -s "-screen 0 1280x800x24" python3 tools/dark_check.py target/debug/infinity /tmp/dark-star-proof`，输出目录须为新目录。脚本经过实际窗口，从选择星图走到弱干预、换星、翻面、进入沙盒、改动与回看解答。原生窗口检查、浏览器自动化均不代替 Android 或 iOS 真机测试。

更多关于镜像、干预和局部最小值的实验见[研究记录](../../research/dark-star.md)。
