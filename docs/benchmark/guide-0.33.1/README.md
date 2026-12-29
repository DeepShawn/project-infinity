# 贴身手册 · 0.33.1

## 一份原稿，两种阅读方式

在 Linux x86_64 开发机上从 [网页原稿](../../../platforms/web/wiki.html)提取 40 篇条目、24 个站号和 5 张能直接进入玩法的题卡。编译进原生版的是 263 行、25,752 字节的 [UTF-8 记录](../../../game/src/app/guide/book.txt)。Rust 解码器把“提示”和“解法”各自排成可返回的页面。纯文本搜索可以找到提示中的线索，不索引解法。

```sh
python3 tools/guide.py --check
python3 -m unittest tests.test_guide
cargo test --locked -p inf-game --lib app::guide
```

- Python 的 4 项测试检查原稿同步、段落与实体、拒绝外部地址和无效链接、窗口记录里题目与阅读位置的匹配。
- Rust 的 6 项测试包含真实游戏地址解码和导航。分页实验采用 246 × 133、282 × 275、292 × 460、494 × 125、540 × 339 五种**可排版区域**，用固定宽度断行。重新拼接每页文字，与解码结果逐字比较。检查所有矩形的边界、重叠、最小 44 个逻辑单位的正文按钮高度和段落定位。实际字体度量另在原生窗口验证。

## 实际走一趟

```sh
cargo build --locked -p inf-native
INFINITY_GPU=vulkan xvfb-run -a -s "-screen 0 1280x800x24" \
  python3 tools/guide_check.py target/debug/infinity target/guide-visit
```

用 Linux 原生窗口的实际按钮坐标执行 21 次截屏检查。自首页打开目录，查「三步回家」的提示和解法，进入「断星来信」客题。返回时仍能读原文。在「一星五影」翻页，放书签，经目录回到该文，再取下。记录同时包含游戏输出的文章编号、层数、页数和题卡状态。首次菜单打开、显示题目、回主页也列入通用窗口路线，供 Android 模拟器复核。

另用 OpenGL 软件后端和 X11 键盘从 320 × 568 出发。按 H、F，输入 04，选择「一箭双界」并按 G。关闭并重新运行程序，通过书签找回原文。取下后，书签文件为空或不存在。测试还在阅读长文时将窗口改成 720 × 320 和 864 × 442，再转回竖屏。键盘过程和重启各复核 14、3 处导航状态。以上窗口行为与演示包在补充换机提示后分开复测。

## 浏览器与单文件手册

```sh
cd platforms/web
npm run build
npx playwright test tests/wiki.spec.ts --project=phone-webgl --workers=1
BROWSER=webkit npx playwright test tests/wiki.spec.ts --workers=1
node ../../tools/handbook.mjs dist ../../target/infinity-wiki.html
```

先按仓库说明构建 Wasm。初次验证在 Chromium 通过 6 项，WebKit 通过 3 项，包含停用存储后的「临时书签」。补充换机说明后，在 320 逻辑像素宽度、桌面、WebKit 手机视口分别展开「底片能一起带走吗」，检查旧版本拒收时的指导。已用 0.32.1 与 0.33.0 两份真实程序验证这段说明。

最后一次本地导出单文件为 50,045 字节。Chromium 与 WebKit 各用启用、关闭脚本两种设置，从本地文件打开。检查 280、300、320、360、390、425、640、812 和 1280 九种宽度，无横向溢出和文件外请求。启用脚本的两次均把书签放在「一星五影」，用搜索隐藏该文，再从书签重新进入，重载后仍可找到，随后转移和取下。关闭脚本仍能读全文与展开解法。系统限制本地文件存储时，书签可能只在本次打开期间可用。

## 仍待验证

模拟视口、Linux 软件绘制与系统模拟器不能回答真机上长时间阅读、异形安全区、系统字体缩放、中文输入法和屏幕阅读器是否好用。书签记录在设备上，不能通过行囊跨设备同步。正式网页和可安装包的范围以[发布核验](../../review/status.md)为准。
