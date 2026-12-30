# 星光藏书 · 0.39.0

[玩家手册](../../../platforms/web/wiki.html#library) · [观测条件和时间方程](../../research/library.md) · [游戏与数据](../../architecture/library.md) · [独立计算汇总](oracle.json)

## 寄得太早，会怎样

三座城用相同的历史演化规则。在当地星仪还在的那一晚发出图纸，每次折返都重新计算行星和城镇的位置。这里用两夜视差最大的一组底片。年号四舍五入到百万分之一年，程序按原值归入十年期。

| 城 | 发出年 | 圈数 | 收到年 | 读图与后果 |
| --- | ---: | --- | --- | --- |
| 奇恒 | 11440.416804 | 5 | 11475.679880 | 上一期还没有印刷术，没能照图制镜 |
| 奇恒 | 同上 | 6 | 11482.732443 | 留住制镜术，11480 这一期的石碑换成星仪 |
| 索娅 | 11717.915910 | 2 | 11722.428331 | 同一期失传，水井依旧 |
| 索娅 | 同上 | 6 | 11731.453212 | 保住下一期 |
| 凯娅兰 | 11331.250262 | 7 和 12 | 11364.304547、11387.914751 | 两封信都读懂了，11390 年代又失传，后半段空缺 |
| 凯娅兰 | 同上 | 7 和 15 | 11364.304547、11402.080873 | 失传仍然发生，第二封在失传后才到，保住后半段 |

## 独立复算

- [Rust 实验](../../../game/examples/library.rs)逐对导出定址后实际折返点、发射和接收位置、光程和时刻。[Python](../../../benchmarks/library.py)使用 52 位十进制精度累加每一段的距离，核对 161 对底片的 2,879 次往返。奇恒 246 次、索娅 190 次、凯娅兰 2,443 次。按微秒记，最大残差 341，检查上限 1 毫秒。该误差只描述对给定轨道数据的数值复算。
- 对原始轨道另外检查到达前后各十分之一秒的残差符号，再用 99 组匀速移动的接收者与解析解对比。第一个目标年代各需一次抵达，凯娅兰另需一次。逐对核对这 269 个目标都能被实际光路命中，同一目标的多次抵达只计一次。
- 每对底片都由程序选出能照顾全部目标年代的发信计划。同一座城同一组收件年代的历史只需演算一次，覆盖 161 对。分别核对早到、过早失传、两封都读懂却没保住第二段、图纸到达前的知识和人口不变、空计划和重复圈数被拒。
- 早期实验用原有的普通信号，奇恒两端有星仪，中间四期都没有。沿接收事件往下查，加入只携带制镜术、要求原有计数和印刷知识的图纸事件。最终仍然会自然失传。凯娅兰的两组结果可复现这一区别。

## 操作和画面

- Linux 窗口按实际命中区操作。最早一次纯 CPU 跑通后修改了早到提示，一次 Vulkan 复测在重负载下未能在窗口关闭前走完。保留这次记录，随后重跑。又根据小屏截图扩大双信读数，重新构建。最终 CPU 与 Vulkan 软件驱动各在 110 秒窗口完成 25 次输入、23 个观测点。对比城史时刻、接收计划、地标、掩码和胜负。动物在屏幕上的投影位置与飞行停住时的镜头缩放随帧时变化，不要求整幅画面逐像素相等。
- 使用最后一次调整后的 Chromium WebGL 2，覆盖 320 像素宽、横屏、手机、平板、桌面共 8 条操作路径。WebKit 的 iPhone 视口跑 4 条。另用禁用图形加速的 Chromium 断网刷新，打开 Wiki 和分步练习。单文件手册在 Chromium 和 WebKit 的 9 种宽度下检查有脚本和无脚本模式，答案默认折叠。

- 在 WebGPU 软件适配器上从两封信开始，读回错误圈数、调整、重新发信、成功与复查的 5 份画面。保留逐项触控和读回，用时约 5 分 24 秒，含模拟、等待和截图。
- 完整子路径测试经过 98 个检查点，其中 92 个在断网后完成。21 次独立探测均不可达，64 项实验通过。奇恒原史与新史在同一天的地标掩码分别为 33 和 49。断网版 10 处寄信与收信的读数、当地年份与 Linux CPU、Vulkan 以及双窗口复测逐项相同。第 64 项实验 `library` 的 Wasm 摘要是 `c90c8b19acdb3a23`。
- 上述计时来自共享的 Linux 运行器。未在实体手机上测试，不能推算手机帧率、功耗和触摸延迟。

## 复算方法

在仓库根目录执行。Linux 窗口测试使用 Xvfb、xdotool 和 ImageMagick。

```sh
cargo test --locked -p inf-universe repeater
cargo test --locked -p inf-game parallax
cargo test --locked -p inf-game library
cargo run --locked -q -p inf-game --example library | python3 benchmarks/library.py
cargo build --locked -p inf-native --release
INFINITY_GPU=paper xvfb-run -a -s "-screen 0 1280x800x24" python3 tools/library_check.py target/release/infinity proof/paper-library
INFINITY_GPU=vulkan bash tools/window-pair.sh target/release/infinity proof twins library
```

正式网页构建后，在 `platforms/web` 中执行 `npx playwright test tests/library.spec.ts --workers=1`。WebKit 另用 `BROWSER=webkit`。复测时请使用新的证据目录。
