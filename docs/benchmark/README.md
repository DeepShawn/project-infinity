# 测量方式与结果

- [0.33.1 贴身手册](guide-0.33.1/README.md) 核对原生阅读、查找、转向、关卡入口和书签。
- [0.33.0 一星五影](caustic-0.33.0/README.md) 逐项比对 12,740 种双星与光源配置，关掉标线后读回五个成像点。
- [0.32.1 行囊星印](postmark-0.32.1/README.md) 对照三份文件和五处星印，复核手机截图与原生窗口的格点。
- [0.32.0 先到的我](returning-0.32.0/README.md) 用四次多项式核对 4,165 种双门设置、6,667 条历史与 776 次先于入门的抵达。
- [0.31.0 引力渡口](jacobi-0.31.0/README.md) 在惯性系复算 2,376 次试飞，比较六类事件、终态和雅可比常数。
- [0.30.0 断星来信](detour-0.30.0/README.md) 枚举 17,800 种断站选择与 495,824 个可解前缀，对照 29 字节的原题和回信。
- [0.29.0 再转一圈](spin-0.29.0/README.md) 从三根移动的轴恢复旋量符号，复算 11,968 条闭环与 64 对大圆。
- [0.28.0 万象星盘](armillary-0.28.0/README.md) 用旋转矩阵遍历 279,040 条路线，逐步核对引航与闭环方向。
- [0.27.0 暗星天平](dark-star-0.27.0/README.md) 用独立轨道积分复核三关底片，遍历每组镜像与每个可用的相邻操作。
- [0.26.2 天幕回收](vault-0.26.2/README.md) 对照两版各九轮的纹理分配、双图形后端的画面复原与浏览器实际上传。
- [0.26.1 无光的天幕](flare-0.26.1/README.md) 交替两种顺序核对星系相撞的每一帧，比较日冕计算和海洋行星贴图。
- [0.26.0 第七星](meridian-0.26.0/README.md) 对照三镜交会与四次补拍，检查每一种镜位。
- [0.25.0 逆潮](undertow-0.25.0/README.md) 复查单声源与双灯的互易传播。
- [0.24.0 听阵与盲听寻址](sonar-0.24.0/README.md) 对照 2,044 次测量、248 种配置与 1,477 封来信，比较转门前后的两声和盲听解答。
- [0.23.0 声路与采样](aural-0.23.0/README.md) 比较四维斜射、门框遮挡和 51 个量尺位置。用离线触屏操作的音频指令复算实际立体声采样点。
- [0.22.1 透镜回收](reclaim-0.22.1/README.md) 对照共享缓冲区扩容前后的逐像素差异、原生内存警告和六场景耐久记录。
- [0.22.0 归光钟](clock-0.22.0/README.md) 从双精度光路到悬钟读数，复算 320 档、36 个边界样本、1,600 组相交查询和三站解集。
- [0.21.0 光子环](photon-0.21.0/README.md) 测量临界方向两侧的绕心角、落点和像素。列出双精度与片元预算各自的误差。
- [0.20.1 双界星谱](spectrum-0.20.1/README.md) 复算星雨和半格内的临界轨迹，在两种图形后端核验速度图。
- [0.20.0 一箭双界](sling-0.20.0/README.md) 复算三关的 10,086 条轨迹和速度图。
- [0.19.2 分段传输](parcel-0.19.2/README.md) 用同一份 Wasm 对比限速冷启动，核对各帧损坏时的中止行为。
- [0.19.0 绘海](reef-0.19.0/README.md) 复测五轮，每轮 321 张海图。分开记录解波、塔位搜索及题卡编解码。
- [0.7.1 地形逐帧对照](terrain-0.7.1/README.md) 复测地表与两生街。绘制调用、像素读回和单独计时分开记录。
- [0.2.1 半小时实测](endurance-0.2.1/README.md) 涵盖五个实时场景，含原始采样、统计口径和软件渲染限制。
- [正式实验室](https://deepshawn.github.io/project-infinity/lab.html) 可以导出本机 JSON。读数含义与降档条件见[性能架构](../architecture/performance.md)。
- [两生街基线，五轮 CPU 数据](baseline/results.md) 和[原始样本](baseline/samples.json)。采样时仓库在 `e3e50f7`，使用该轮开发过程中构建的 release 实验室可执行文件。二进制摘要与机器信息随数据记录。采样在共享 Linux x86_64 环境、固定逻辑核 2 上完成。CPU 配额与主机可见逻辑核数可能不同。
- [设备测试清单](../review/devices.md) 区分软件光栅器、模拟器和真实设备。以上吞吐量不能用于宣称手机帧率。不同运行时刻 CPU 竞争显著，比较时请先看逐轮范围。

## 复测

浏览器耐久测试在 `platforms/web` 运行。先构建网页并启动 `node serve.mjs 4173 /project-infinity/`。另一个终端执行以下命令，分钟数可选 2、10、30。

```bash
npx playwright install chromium
node endurance.mjs http://localhost:4173/project-infinity/ 30 test-results/endurance
```

此命令使用 360 × 720 的软件渲染视口，不缩短计时。每次完成采样先写 `partial.json`，正常结束后读取页面实际下载的 `report.json`，复算帧率并汇总到 `summary.md`。离开前台、停止和渲染失败不会得到完整测试结论。手动在手机上复测时请记录屏幕方向、系统设置和环境温度。

在根目录运行 `python3 benchmarks/measure.py --passes 5`。默认重新构建同源的实验室。Linux 上如需固定到一个可用 CPU，可按本机分配的核号运行下列命令。

```bash
cargo build --locked --release -p inf-game --example lab
taskset -c 2 python3 benchmarks/measure.py --binary target/release/examples/lab --passes 5 --out target/benchmark
```

网页 `lab.html` 可以逐项查看数值结果与曲线。画面测速运行同一套游戏，测试宇宙网、递归房间、星系相撞、地表和街景。原生 `--selftest` 使用 960 × 540 的离屏画布测试，等待队列完成后读回图像。窗口测试另走显示交换链。调试包、CPU 测速、离屏渲染与实际呈现有不同开销，报告应注明测量对象。
