# 测量方式与结果

- [两生街基线，五轮 CPU 数据](baseline/results.md) 和[原始样本](baseline/samples.json)。采样时仓库在 `e3e50f7`，使用该轮开发过程中构建的 release 实验室可执行文件。二进制摘要与机器信息随数据记录。采样在共享 Linux x86_64 环境、固定逻辑核 2 上完成。CPU 配额与主机可见逻辑核数可能不同。
- [设备测试清单](../review/devices.md) 区分软件光栅器、模拟器和真实设备。以上吞吐量不能用于宣称手机帧率。不同运行时刻 CPU 竞争显著，比较时请先看逐轮范围。

## 复测

在根目录运行 `python3 benchmarks/measure.py --passes 5`。默认重新构建同源的实验室。Linux 上如需固定到一个可用 CPU，可按本机分配的核号运行下列命令。

```bash
cargo build --locked --release -p inf-game --example lab
taskset -c 2 python3 benchmarks/measure.py --binary target/release/examples/lab --passes 5 --out target/benchmark
```

网页 `lab.html` 可以逐项查看数值结果与曲线。画面测速运行同一套游戏，测试宇宙网、递归房间、星系相撞、地表和街景。原生 `--selftest` 使用 960 × 540 的离屏画布测试，等待队列完成后读回图像。窗口测试另走显示交换链。调试包、CPU 测速、离屏渲染与实际呈现有不同开销，报告应注明测量对象。
