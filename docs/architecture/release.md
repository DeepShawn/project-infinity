# 构建、签名和交付

先确认 [版本记录](../../CHANGELOG.md)、[真机范围](../review/devices.md)、工作区版本、Web 包版本和 Xcode 版本一致。生成的包只对应打包它的提交。GitHub Actions 的 [网页工作流](../../.github/workflows/ci.yml) 和 [原生工作流](../../.github/workflows/native.yml) 是可执行的构建说明。

## Web

1. 根目录用 `tools/build-web.sh` 编译同源游戏和音频工作线程。在 `platforms/web` 运行 `npm ci` 和 `npm run build`。Vite 生成相对资源路径、离线清单、字体与两个页面。校验脚本检查静态引用和体积预算。
2. Playwright 使用 `/project-infinity/` 子路径运行 Chromium 的十六个 WebGL 分片（手机七组，横屏两组，平板四组，桌面三组）、两个 WebGPU 分片、两组长流程触控任务，以及两个 WebKit 分片，每台虚拟机运行一个浏览器工作进程以避免软件渲染互相争用。各 JSON 与 JUnit 报告随对应任务保存。构建时还分别对两个浏览器家族执行不带筛选条件的 Playwright 列表命令。发行前按项目名、文件、源码位置、嵌套组名和条目名逐项对照。任何遗漏或重复都会阻止发布。WebGPU 测试在 Xvfb 提供的完整 Chromium 窗口运行，ANGLE 和 Dawn 使用浏览器自带的 SwiftShader。渡星逐张检查合成窗口与 GPU 纹理读回，文件名分别为 `*.png` 和 `*.webgpu.png`。缩小后的像素会吞掉细笔画，检查点使用原始分辨率。脚本按报告分别列出首过、重试后通过、跳过与失败。
3. 默认分支还会检查 Pages 是否启用且源为 GitHub Actions。条件满足时部署实际通过测试的工件。未启用时会标注跳过，不能用整个工作流的绿色状态判断是否上线。
4. 发布后运行 `node tools/verify-pages.mjs dist https://站点/项目路径/` 核对实际响应。Service Worker 使用部署范围及内容版本标记缓存，同源多个仓库互不清理。重要内容不要只放在浏览器缓存里。

5. 另起只读任务用 Playwright 在正式网址启动验证。触屏操作触发碰撞，收集能量，断网重新加载，读取本机任务进度，保持断网重启，调节并发射冰星，检查会合后的时间线和摘要，再联网访问实验室并核对实验摘要。离线进入万象星盘，比较两圈交换前后的三个方向分量。再启动一次核对航线，并调回成功记录。切到干涉，组合两条方向相同、旋量相反的航线，交换两臂并调节相位，断网重开后逆序复测。切到断星，从画面导出原题，再断网打开它，验证反号和复通，重开回信、还原个人原稿。保留真实状态和截图到 `live-evidence`。发布成功与上线后验收分开报告。

跨平台迁移使用独立的干净浏览器和 Linux 存档目录。发布前检查 [行囊文件往返](journey.md) 的原生图纸修改、浏览器回读和五个状态摘要。[房间接力](relay.md) 在同一个工作流内独立走一遍文件往返。对照 `relay-trip.json` 中两次终点的拍数、房间位置和物理摘要，确认原生窗口中实际多走了一段路、旧路线保持不变、网页能重演新路线。

行囊完整路线会经过多个房间。发件网页把文件保存到磁盘后关闭，让 Linux 窗口和接收端单独使用软件绘图设备。整条路线的测试限时为 600 秒，包括两个浏览器环境和原生进程。各项点击等待、单个进程上限、性能基准与字节比对单独生效。

[渡星](harbor.md) 的第三次往返使用 `ferry-trip.json`。网页试飞一张航图，原生窗口从不同刻度开始亲自解题，导回两条历史的沙盒。报告核对位置、速度、过门与终点时刻、世界摘要、十四张原生窗口截图以及两个文件的长度与 SHA-256。再检查[光行时邮局](postlight.md)自选航线的各信到达时刻、先后顺序及点开乙信后取回的历史。只在两端都实际进入过去且历史摘要相符时通过。报告附 `ferry.infinity` 和 `infinity-orbits.infinity`，供手工交叉检查。

### 检查新版时本机副本仍可用

实际升级两版静态包，Chromium 在独立手册关闭后出现过一次长等待。切换静态目录后约 156 秒，本地 HTTP 日志才出现下一次 `sw.js` 请求。另一轮在关闭手册前等待上一次检查结束，请求立即到达。时间取决于浏览器和环境，不能按固定秒数判断无更新。

`platforms/web/src/install.ts` 把浏览器的 `registration.update()` 作为独立的查询。同一时间只发一条查询。保存与切换仍然互斥，修复或激活中的操作结束后会再次核对缓存。查验、修复和下载都读取当前注册的实际状态，校验不完整的候选不能重开。查新版时可以离开设置，也可重进页面发现缺件并修复。晚到的消息不得触发自动切换。

回归在私有浏览器上下文访问正式构建。测试服务器延迟第二版 `sw.js` 的 HTTP 响应，测试从本机缓存移除一个文件，通过游戏按钮修复，再发回第二版，等浏览器实际安装。单独验证旧页面仍在运行并出现「保存并重开」。实站两版之间的升级另测。

## Android

使用 JDK 21、Android SDK 36、Build Tools 36.0.0、NDK 29.0.14206865，并设置 `ANDROID_HOME`。编译器、Gradle 配置和程序入口分别见 `tools/build-android.sh`、`platforms/android/` 以及 `platforms/native/`。

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
tools/build-android.sh engine
tools/build-android.sh debug
tools/release-android.sh
tools/test-android.sh platforms/android/app/build/outputs/apk/debug/app-x86_64-debug.apk target/proof/android
API=26 tools/test-android.sh platforms/android/app/build/outputs/apk/debug/app-x86_64-debug.apk target/proof/android-26
```

模拟器测试需要可用的 KVM 和 Android Emulator。Debug 包中单独注册 `EngineCheck` 仪器测试，先在该进程完成同源引擎的数值实验、基准和离屏读回。随后单独打开原生游戏。窗口报告处于稳定位置的控件中心，驱动通过 ADB 发送真实系统事件。从取火、收集到屏幕转向、切后台和回到原信件，都要求是同一个窗口进程。一旦进程异常、无响应、没有切换页面或没有生成对应截图便失败。

任何核心代码变动后都要重新执行 engine 步骤。检查各 ABI 的 ELF 段和 APK 文件对齐。产物在 `platforms/android/app/build/outputs`。Debug 用调试签名，Release 在缺少凭据时显式标记 unsigned。AAB 用于分发流程，无法当作 APK 直接安装。

### Android 测试版并存

自 0.32.1 起，Actions 的 Debug APK 与原有测试版可以分别安装。两份应用各有完整的存储空间。旧应用里先导出行囊，保存到应用外的文件夹。在新图标下打开文件，看星印和记录，再进入副本。确认新的副本能重开、旧版独有的内容也另存好了，再决定是否清理旧应用。删除应用会同时删除其私有目录。正式 Release 仍需稳定的签名才能更新。

- 本地默认使用 `io.github.deepshawn.infinity.debug`。CI 通过环境变量 `INFINITY_DEBUG_SLOT` 为 Debug 追加 `.r<run_id>a<run_attempt>`，启动器名称显示版本、构建序号及尝试次数。两次托管构建可以使用不同的调试证书。Release 包名和签名流程保持不变。
- 原生工作流从同一份引擎生成两份 x86_64 Debug APK。一份用独立的 `ANDROID_USER_HOME` 和本地包名，另一份从公开的 Android 产物取得。检查器通过 aapt2、apksigner 及 APK 内的库逐一核对身份、签名和二进制内容。仅供实验的 `android-standby` 保留七天，里面包含 `original.apk` 与 `pair.json`。
- 在专用的空白模拟器上解压该目录，再给上方的测试命令传 `INFINITY_PAIR_DIR=/path/to/standby`。测试对两包分别执行一次安装，在旧包的私有目录留下标记，复查旧 UID、标记仍在、新 UID 不同且新应用没有该标记。随后在新包上运行实际窗口测试。重建模拟器会清空其数据，只在测试环境使用。两包同装不代表跨包自动迁移。
- 对模拟器中的调试包，只有两条只读命令在退出码为 255 时允许重读，即 `run-as … id -u` 及 `run-as … ls -1`。每次只能重读同一包的同一条命令，最多再读两次，三次共用原来 120 秒的时限。每次重读都写日志。UID 必须是本次读出的有效数字。其他退出码、超时、旧标记消失或出现在新包中都使测试失败。不得重复安装、写标记或使用上次结果代替当前读数。

### 发行凭据

如需发行签名，在可控的 GitHub Secrets 中设置二进制密钥库的 Base64 文本 `INFINITY_KEYSTORE_BASE64`、`INFINITY_KEYSTORE_PASSWORD`、`INFINITY_KEY_ALIAS`、`INFINITY_KEY_PASSWORD`。脚本只在临时目录解码，退出时清理。签名成功路径对 APK 运行 apksigner，对 AAB 运行 jarsigner 验证。

## iOS 与 iPadOS

GitHub 的 Mac 节点排队和模拟器内部安装是两件事。前者发生在检出代码前，可在该次工作流结束后只重跑未通过的任务。安装命令超时则检查本次模拟器的真实应用目录。只有版本、构建号、主程序和顶层动态库均与刚编译的应用匹配，且数据容器不存在旧自检记录，才能继续启动。校验结果留在 `installed.json`，不能替代模拟器内的自检。其他安装错误立即失败。

模拟器自检完成并实际再提交一帧之后，测试中的模拟器才把刷新率限制为每秒两帧，减少收集窗口证据时的资源竞争。该限制不影响自检测量、正常游戏或实体机。截屏命令超时会写入 `stages.txt`。若首次截屏不完整，保留原文件并向仍在运行的系统再请求一次。验收要求实际生成本次截图、完整 PNG 校验和像素行、活动进程、首页控件、自检报告及后续帧。发布前再次检查 `ios-window.json` 的摘要。

使用有对应平台 SDK 的 Apple Silicon Mac、Xcode 和 XcodeGen。平台壳将同源静态库链接到应用，使用 Metal。首次先生成工程，再构建模拟器或设备归档。

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cd platforms/ios
xcodegen generate
xcodebuild build -project Infinity.xcodeproj -scheme Infinity -configuration Debug -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' ARCHS=arm64 -derivedDataPath build/derived
cd ../..
tools/test-ios.sh platforms/ios/build/derived/Build/Products/Debug-iphonesimulator/Infinity.app target/proof/ios
tools/archive-ios.sh
```

缺少签名材料时只在 `platforms/ios/build/delivery` 输出待签名的设备归档。合法分发需要 `INFINITY_IOS_P12` 和 `INFINITY_IOS_PROFILE` 分别保存 p12 证书与 mobileprovision 的 Base64 内容，并由 `INFINITY_IOS_PASSWORD` 提供导出密码。脚本检查应用标识 `io.github.deepshawn.infinity`、证书身份、团队、期限与分发类型。临时钥匙串在退出时移除。仅上传归档或导出的 IPA。取得合法签名后还要验证实际渠道的安装与启动。工作流不会自动提交应用商店。

## 桌面与测试证据

Linux 在 Xvfb 下还会用系统鼠标完成同一段操作。需要 xdotool 与 ImageMagick，命令是 `xvfb-run -a -s "-screen 0 1280x800x24" python3 tools/window_check.py linux target/proof/touch target/release/infinity`。该检查使用临时存档目录。交付时会再次核对窗口日志、操作顺序、屏幕方向和逐张截图的校验值。常规启动时没有控件日志。

原生窗口还分别运行 `tools/dark_check.py` 、`tools/armillary_check.py` 与 `tools/spin_check.py`。三者共用 `tools/route_check.py`，从空目录启动，等待画面稳定，在系统窗口截屏并点击真实按钮。每一步都核对顺序、触点、窗口尺寸、图像摘要及日志里的测量值。万象星盘的回环先完成两圈，再交换、撤回和调回。用原始方向分量检验，平面上的针尖重合也不能误判。干涉端对每步的功率、符号和相位复算。报告见 `native-dark.json`、`native-ring.json` 和 `native-spin.json`。

断星的系统窗口验收在 `tools/detour_check.py`，会比较反号和复通时的三根指针、两端功率并调回成功路线。独立的 `tools/letter_check.py` 从网页导出的信中读题，在窗口按矩阵求解结果逐步落子，下载回信交回网页。`tools/evidence.py` 校验两端文件、步骤、截图和恢复后的原稿，收录 `native-detour.json` 与 `letter-trip.json`。

Windows 使用 MSVC，Linux 使用 GNU，macOS 使用 Apple Silicon。分别构建 Debug 和 Release，Windows 分开上传两个 EXE。Release 用 `--selftest` 做状态摘要、模拟基准和图形接口读回，用 `--window 12` 运行窗口。模拟器测试把游戏自己的报告和截屏取回。原生设备、模拟器、软件光栅器、浏览器视口应分栏解释。

签名 Secrets 只对受控的默认分支和受保护的版本标签开放，PR 和普通开发分支无法获取。凭据不应出现在代码、命令记录、日志及测试目录中。配置不全会失败。使用签名作业前由仓库所有者检查工作流和分支保护。

`tools/evidence.py` 读取同一运行的构建文件和报告，核对平台集合、版本、测试及签名标记。网页和原生各自生成 `TEST-REPORT.md`、`release.json`、`SHA256SUMS`、更新记录、字体许可与设备限制。按各自的 Actions 制品名将包解压到并列目录，在其父目录运行 `sha256sum -c 发行记录目录/SHA256SUMS`。校验值对应解压后的文件。

## 实验编号与发布版本

从 0.17.0 起，原生自检表保留实验的稳定编号。生成报告时核对平台、指令集、版本号、完整提交和实验逐项结果。网页部署后的检查再次读取 `live.json`。同一编号重复、名称表缺项、摘要互换、错误目标或旧报告都会导致检查失败。WebGL 与 WebGPU 的像素允许因驱动不同而有差异。这里比较的是可复算的模拟摘要。

检出所测的提交后，下载这次网页工作流的 `live-evidence`，解压出 `live.json`。再下载同一提交原生工作流的 `native-evidence.zip`，保持压缩状态。在工作区根目录运行以下命令。

```sh
python3 tools/trials.py live.json "$(git rev-parse HEAD)" native-evidence.zip
```

可省略最后一个参数来单独复测网页。核对依赖同一提交的 `tests/golden.txt`，原生报告还要能与归档清单中的字节数和 SHA-256 对上。程序只读取本地文件。它能识别漏项或误用旧制品，不能代替实际运行、签名验证或设备测量。

`cargo run --quiet --locked -p inf-physics --example returning | python3 benchmarks/returning.py` 核对时间门在整个可调范围内的历史。另有 Linux 窗口测试和行囊往返测试，从两球位置及各自的入场区间验证途中状态。详见[数值与事件](../benchmark/returning-0.32.0/)。

引力渡口对照两条按不同方程求解的轨迹。`cargo run --quiet --locked -p inf-physics --example jacobi | python3 benchmarks/jacobi.py` 核对 2,376 次发射。[复算方法与容差](../benchmark/jacobi-0.31.0/)独立于显示路径。Linux 的 `tools/narrows_check.py` 在实际窗口调整速度与方向、穿过五个事件面、切换视角并回看。测试工具用惯性系参考图核对时间、位置、速度变换和穿越方向。网页在断网后再打开相同发射，检查分支。行囊往返停在第一次过 L1 的精确时刻，验证参照、个人纪录和当前位置。

网页清单独立枚举全部用例。十三组 WebGL、两组 WebGPU、两组长行程和两组 WebKit 分别运行后比对每个用例及项目名。显式跳过和重试单独记数。
