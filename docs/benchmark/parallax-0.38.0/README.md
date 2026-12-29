# 两张底片的复算 · 0.38.0

[玩法](../../../platforms/web/wiki.html#parallax) · [观测条件](../../research/parallax.md) · [操作与编码](../../architecture/parallax.md) · [独立计算结果](oracle.json)

## 先找不到，再换一座城

最初选定洁娅的石碑时，连续更换观测年份仍找不到能够拍摄的邻星。重新检查行星极轴、纬度与候选恒星方向，烬笙在当地最高只有 −49.29°。在同一颗行星的凯娅兰可达 58.47°。第三次观测因此从洁娅开始，先查看这个几何限制，由玩家决定去北城，同一目标即可接续观测。南城没有放宽地平线条件。

## 观测与复算

下表给出每组视差最大的一对。夜号从一开始。飞行步数来自游戏按固定时间步调用原有航行代码，终点核对实际恒星地址、星系名称、飞行目标和路线队列。

| 城名 | 目标 | 两夜 | 张角（角秒） | 交点距离（光年） | 飞行步数 |
| --- | --- | --- | --- | --- | --- |
| 奇恒 | 霁舟 | 1 与 7 | 7.221817 | 3.526307 | 634 |
| 索娅 | 砚洲 | 10 与 9 | 3.893284 | 1.128115 | 639 |
| 凯娅兰 | 烬笙 | 2 与 12 | 1.778073 | 2.361020 | 631 |

- Rust 导出三组失传年代两侧的坐标样本、太阳和行星位置、观测者所在地的天顶方向、目标、每对底片和每个刻度的结果。Python 独立复算 72 个夜晚。48 个满足天色和高度条件，432 种组合中 161 对达到拍摄要求。
- Rust 用叉积求交和双参数反正切取夹角，Python 用 55 位十进制解最小二乘方程，用球面弦长复算夹角。距离偏差限值为 10⁻⁷ 光年，视差偏差限值为 10⁻⁸ 角秒。再逐项用二分法复算 18,676 个预测读数。每对合格底片恰有一个距离刻度合焦。这是对给定位置的二次计算，星表和轨道由游戏产生。
- 实验室另取南北两城的 108 对合格底片，最大测距误差 2.4 × 10⁻¹¹ 光年。宿主与 Wasm 摘要同为 `4b424907009e4ffe`。用已知一秒差距的目标、同方向或发散的两条视线检查求交边界。

## 真实输入

初版在 Linux 原生 GL 窗口点击测距盘后停在 6.0 光年，Chromium 中四条路线也都停在同一刻度。缩小到单元测试发现，一次轻点的按下与松开能处于两次重绘之间。修正后用鼠标、触摸、取消三种事件检查。再在同一 390 × 720 窗口中，分别用 Vulkan 软件驱动和原生 CPU 绘制，走 13 次点击、保存 11 个阶段。第七夜曝光，点到 3.6，再点减号到 3.5，合焦后飞抵霁舟。每步的测距盘与观测年代相同。


## 浏览器与断网

- Chromium 顺序跑完 8 例，包括横屏、小屏、平板和桌面布局、双片码回读、从 Wiki 进城拍摄并飞抵。Linux WebKit 触屏模拟跑完 4 例。WebGPU 在和另两个浏览器进程及编译任务并行时，曝光一步超过 200 秒用例上限。保持同一用例与上限，单独运行通过，约 2 分钟。耗时含软件绘图、读回和保存观测截图。
- 断网初测曾在地表准备好之前读取天顶高度。改为等待地面状态就绪，再从同一帧读取日期和构图。在本地子路径完整经过 95 步（89 步离线），核对 20 项传输、63 项实验。初见、回到过去、测距和定址四处的星仪状态与原生窗口逐项相同。地平线下的第二夜底片不可拍，第七夜可以拍。
- 随身 Wiki 含 66 篇、8 封邀请，在 Chromium 和 WebKit 的 280 至 1280 像素九档宽度检查搜索版和无脚本版。以上结果不能代表手机真机的速度、发热或兼容性。

## 复算方法

在仓库根目录运行以下命令。Linux 窗口检查需 Xvfb、xdotool 和可用的图形驱动。

```sh
cargo test --locked -p inf-universe parallax
cargo test --locked -p inf-game parallax
cargo run --locked -q -p inf-game --example parallax | python3 benchmarks/parallax.py
cargo build --locked -p inf-native --release
INFINITY_GPU=vulkan xvfb-run -a -s "-screen 0 1280x800x24" python3 tools/parallax_check.py target/release/infinity proof/parallax
INFINITY_GPU=paper xvfb-run -a -s "-screen 0 1280x800x24" python3 tools/parallax_check.py target/release/infinity proof/paper-parallax
```

Web 构建后，在 `platforms/web` 目录用 `npx playwright test tests/parallax.spec.ts --workers=1` 验证各浏览器。不同工程的用例筛选见 Playwright 配置。
