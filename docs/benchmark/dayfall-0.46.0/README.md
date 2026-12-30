# 0.46.0 · 月影入城

## 逐秒复算

在默认落脚点，取星球当地年份 11760 + (3181200 + t) / 31557600，t 从 0 到 720，两端都算。每秒读一次日月位置、一次真实站位对应的引擎预测。每座城 721 个时刻，共 2,163 次。详细数据见 [oracle.json](oracle.json)。

| 城市 | 出现偏食的第一秒与最后一秒 | 全食采样数 | 峰值遮挡率 | 满足任务的秒数 |
|---|---|---:|---:|---|
| 科贡斯 | 364，630 | 0 | 94.59058% | 408，409，410，585，586 |
| 娜玛港 | 594，616 | 594 | 100% | 605 |
| 苏玛 | 431，459 | 431 | 100% | 445 |

相对 19:40:00 计时。最大误差数组依次为日、月角半径对应的弦长，月心横、纵坐标（日半径为单位），面积占比和日心高度（弧度）。Python 用独立的弓形数值积分，[方法与假设](../../research/dayfall.md)列出了共享输入。面积占比最大绝对误差约 1.36 × 10⁻¹⁰ 以内。严禁用表中的秒数代替游戏判定。走动以后要按新站位计算。

```bash
cargo run -p inf-game --example dayfall --locked | python3 benchmarks/dayfall.py
cargo test -p inf-universe --locked eclipse::ground
cargo test -p inf-game --locked dayfall
python3 -m unittest discover -s tests -p 'test_dayfall.py'
```

## 读回画面

固定两圆的角半径为 0.003 弧度，沿直径取 9 个偏移。使用每种后端自己的无遮挡读数作分母。统计红通道大于 125 的像素，对照几何剩余面积，用亮区重心检查月亮方向。另查全食时的最亮像素，避免色调映射掩盖轮廓错误。

```bash
cargo test -p inf-renderer --locked measure_actual_solar_silhouettes -- --nocapture
for backend in vulkan gl; do
  INFINITY_TERRAIN_GPU=$backend cargo test -p inf-renderer --locked terrain_matches_all_draws -- --ignored --nocapture
done
```

Linux x86_64 本地软件光栅化测量，CPU 直接绘制、Vulkan 和 GL 共 27 幅图，亮区比例与几何值的最大差约 0.00764。最初的 Vulkan 试验在完全重合时仍有 152 个亮点。修正两条边缘的相关覆盖后，三条路径在全食时都测得 0 个亮点，红通道峰值分别为 0、1、1。这是合成校准场景。实际关卡另外从城市落脚点采样，并通过窗口、触摸和断网测试核对。

## 实际操作

校准场景通过后，苏玛街头又发现一处差异。相同站位的第 445 秒应有 48.895% 日面可见。初测 Chromium 手机视口的 WebGL 2 截图，亮区比值达到 61.320%，辉光越过了月缘。关闭对日滤镜的辉光，对同一时刻重新取像并归一化，Chromium 得到 48.959%，WebKit 得到 48.984%。现在实际游玩还要检查全食、无遮挡和半食截图，半食的亮区比值与几何值相差须小于 4 个百分点。浏览器在 Linux 上运行，这项校验不能代表手机上的观感或帧率。

网页走 `platforms/web/tests/dayfall.spec.ts`，原生窗口走 `tools/dayfall_check.py`，检查街景、对日、调时、写入、退回相册和重新打开。浏览器不同图形路径、移动视口和各原生平台的结果单列在[版本核验](../../review/status.md)。手机真机、功耗及持续帧率仍需设备实测。
