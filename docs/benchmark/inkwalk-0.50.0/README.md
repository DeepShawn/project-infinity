# 画中迷城 · 0.50.0 复算

## 从画信到地图

在仓库根目录执行以下命令。第一行所用的 Rust 程序输出每封信的原始 `INK2` 段、16 组计数、32 个开口掩码、两个井位和整条路线。管道后的 Python 程序只从原始段重新造图，然后逐项比较。它用 Prim 算法逐棵扩展连通分量，和 Rust 的全图边排序及合并过程独立。

```sh
set -o pipefail
cargo run --quiet --locked -p inf-game --example inkwalk | python3 benchmarks/inkwalk.py | diff -u docs/benchmark/inkwalk-0.50.0/layouts.json -
python3 -B -m unittest discover -s tests -p test_inkwalk.py
cargo test --locked -p inf-dimension weave
cargo test --locked -p inf-game windpost::walk -- --nocapture
cargo test --locked -p inf-game two_pens_create_a_corridor_across_w -- --nocapture
```

[复算结果](layouts.json)覆盖 256 对单点、1 封满纸、128 封按坐标改变笔迹的画，以及从「一信两城」实际送出又添上第二份样字的画信。386 封信的 12,352 个开口掩码和路线相符，共 327 种布局、17 对井位。不同的画可能铺成同一座城。以下频次只描述这批输入。

| 最短步数 | 10 | 12 | 14 | 16 | 18 | 20 |
|---|---:|---:|---:|---:|---:|---:|
| 封数 | 80 | 144 | 115 | 33 | 13 | 1 |

## 从地图到街景

- [碰撞与回放](../../../game/src/windpost/walk/tests.rs)对样图的 32 格逐一检验 6 个方向，包含边界墙及反向换层。另用 12 张图走到出口并回放，最长的一次为 1,172 个物理步。再专门环顾、回头和重复进井，检查引导器能否从不同视角继续。
- 重走后的第一帧也要站稳。初版让角色从地面升到起点铜板上。第一个物理步离地 0.008 米，重走时在不同帧读到过 0.019956 米和 0.020000 米。这一版直接在起点铜板的上表面生成角色。[静止测试](../../../game/src/windpost/walk/tests.rs)逐步比较开头 120 拍的脚下位置，误差小于 10⁻¹² 米。相同输入下的实验指纹保持不变。
- 双样字的路线以 `x + 4z + 16w` 编号，依次为 `0 4 8 9 25 26 27 23 7 11 15`。实验室用 702 个物理步走完。单步最大位移约 6.05 厘米。物理步总数不包含等人思考或按键的时间。
- [X11 复测](../../../tools/inkwalk_check.py)使用独立复算的格号核对每一步的落脚点、两井、切面方向、已走格和原信。浏览器[操作用例](../../../platforms/web/tests/inkwalk.spec.ts)还在换层途中读取 W，分别确认两次经过中间位置。实际通过的环境按发布记录列出，模拟视口和软件图形驱动不代表手机实机。
