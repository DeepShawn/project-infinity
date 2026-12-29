# 引力渡口 · 0.31.0 独立验算

从同一个发射点出发，初速为 0.60 至 1.24，每 0.02 一档，方向从 0° 至 355° 每 5° 一格。共 2,376 条航线。每次都运行到吸收边界或 t = 6，任务达成后也继续求解。[游戏说明与单位](../../research/jacobi.md)

## 两套计算

- 游戏在共转系用带近星细分的四阶 Runge–Kutta，每步检查事件。每条航线只从两个整数开始。
- [离线参照](../../../benchmarks/jacobi_inertial.py)把同一初始速度换算到惯性系。两颗星沿解析轨道移动，加速度只含它们的万有引力。用 DOP853，自适应步长上限 0.028，绝对容差为 2 × 10⁻¹³，相对容差为 2 × 10⁻¹²。记录穿越方向，再换回共转坐标检查窗口、目标和终点。
- [参照表](../../../benchmarks/jacobi.csv)包含速度、角度、结局、终点时刻、六个事件时刻及末态位置速度。零表示未发生事件，飞船出发时不在任何判定面上。表只供测试使用，网页与原生运行时不读取它。生成时采用 Python 3.12.14、NumPy 2.3.5、SciPy 1.17.0。文件 SHA-256 为 `6cc293f7d07c7e081a4ed4cfb12b179612a93924e169a75771a09c74ad14bb14`。

## 实测

[本次 Linux 输出汇总](oracle.json)与独立参照的终点种类、六个事件的有无全部一致。下表是这组参数里的最大绝对值，做了向上舍入。其他编译器或浮点库可有末位差别。

| 量 | 观测上界 | 验收要求 |
| --- | ---: | ---: |
| C 相对发射时的绝对偏差 | 6.899 × 10⁻⁹ | 小于 10⁻⁸ |
| 终点与事件时刻误差 | 2.516 × 10⁻⁹ | 小于 10⁻⁸ |
| 末态位置分量误差 | 5.436 × 10⁻⁹ | 小于 2 × 10⁻⁸ |
| 末态速度分量误差 | 2.214 × 10⁻⁸ | 小于 6 × 10⁻⁸ |

459 条飞满时间，1,425 条碰到主星，351 条碰到伴星，141 条离开星图。387 条经过 L1，其中 354 条进到伴星近区。57 条通过 L2，51 条通过 L3，4 条穿回 L1，9 条进入 L4 金圈。同一条航线可以经过多个事件面。

## 复现

在仓库根目录运行。默认检查使用已发布的参照表，无须安装 SciPy。

```sh
set -o pipefail
cargo test --locked -p inf-physics jacobi
cargo test --locked -p inf-game narrows
cargo run --quiet --locked -p inf-physics --example jacobi | python3 benchmarks/jacobi.py
python3 -B -m unittest discover -s tests -p test_jacobi.py
```

要独立生成新表，可使用下列命令。先输出至临时目录，保留原参照表。

```sh
work=$(mktemp -d)
python3 benchmarks/jacobi_inertial.py > "$work/inertial.csv"
cargo run --quiet --locked -p inf-physics --example jacobi > "$work/rotating.csv"
python3 - "$work" <<'PY'
import csv,sys
from pathlib import Path
from benchmarks.jacobi import compare
base = Path(sys.argv[1])
with (base/'rotating.csv').open() as a, (base/'inertial.csv').open() as b:
    print(compare(csv.DictReader(a), csv.DictReader(b)))
PY
```

这项对照覆盖有限的初速表、一次飞行和固定质量比。它没有给出任意三体问题或长期稳定性的误差证明。被带到普通沙盒里的探针具有质量和有限半径，后续的多体演化需要另测。
