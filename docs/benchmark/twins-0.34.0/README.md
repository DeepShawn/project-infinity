# 双生星港 · 0.34.0 的可复算检查

## 题目空间

```sh
cargo test --locked -p inf-game --lib twins
cargo run --quiet --locked -p inf-game --example twins | python3 -B benchmarks/twins.py
python3 -B -m unittest tests.test_twins
```

[独立程序](../../../benchmarks/twins.py)从顶点和三角形的几何关系生成可选站号，用四维平面旋转运输切向量，不调用 Rust 引擎的整数递推。搜索全部可达后缀，再比较引擎给出的下一步指引。每一个中间位置都要比对，包含错误航线。

| 项目 | [本机记录](oracle.json) |
|---|---:|
| 起点 | 24 |
| 去程 | 576 |
| 完整尝试 | 8,064 |
| 成功 | 576 |
| 含起点、终点的前缀 | 20,952 |
| 有正确提示的前缀 | 1,728 |
| 方向向量差的实测上界，向上取整 | 1 × 10⁻¹⁵ |
| 最接近正北的失误 | 8.496045333° |

所有成功路线通过整数向量判定。另由星盘的旋量表示独立交叉检查。对 01 的 24 个去程、336 条完整路线，实验室图表取去程 02 → 12 → 01 的 14 种回程。按站号次序排列，唯一命中在第 9 条，镜港是 15 和 22。独立程序也得到这个顺序。

## 实际操作

```sh
cargo build --locked -p inf-native
INFINITY_GPU=vulkan xvfb-run -a -s "-screen 0 1280x800x24" \
  python3 -B tools/twins_check.py target/debug/infinity target/twin-visit
tools/build-web.sh
cd platforms/web
npm run build
npx playwright test --project=phone-webgl tests/twins.spec.ts tests/wiki.spec.ts
```

- Linux x86_64 上由 X11 注入窗口坐标，从首页 Wiki 进入练习。22 次操作中故意以错误次序回家，读到 63.172676193056°。打开指引再走，指针分子变为 `[-729,729,0,0]`。去正式星盘，原解题记录不变。退出后回到同一手册页。
- 按钮和棋盘投影在 WebGL 的手机、小屏、横屏、平板、桌面窗口检查。Chromium WebGL 的练习和手册共 19 项，WebGPU 手机视口 2 项，WebKit 手机视口 6 项，均通过，禁用自动重试。长按试航、滑到另一颗星、键盘操作、出题和回信分别在支持的项目中验证。
- 本机子路径上的服务工作线程缓存整套网页。离线进入 Wiki 再从原文进练习，逐步检查三次提示和两次归家。整条回归路线包括 86 幅截图，其中 80 幅在断网后，18 次独立 HEAD 请求因实际断网失败。60 项实验与基准逐项相符。
- 单文件攻略在 Chromium 和 WebKit 各用开启与关闭脚本两种方式直接打开。9 档宽度从 280 到 1,280 像素。共 41 篇文章、24 个站号、6 张题卡。只读攻略可离线使用，单文件中的练习入口需要可用的正式站。
- 第二轮 WebKit 回信测试曾把同页锚点跳转当成重新载入。两局的终点相同，测试在换页前就尝试重开，未能确认导入结果。现将收件前的旧局退到第 5 步，验收导入后第 6 步的完整路径、重开后的空盘和返回后的第 5 步。保留首轮失败记录，不延长超时。

以上是开发机、模拟视口和软件图形后端的记录。手机真机的帧时间、发热和操作舒适度仍待验证。GitHub 提交和线上版本另在[核验记录](../../review/status.md)登记。
