# 掌中无限阶段评审

本表随版本更新。回归对应具体提交，历史运行中的问题单独保留。

## 两生街 · e3e50f7

[网页记录](https://github.com/DeepShawn/project-infinity/actions/runs/51953444169) · [原生记录](https://github.com/DeepShawn/project-infinity/actions/runs/51953444166)

| 项目 | 状态 | 证据与边界 |
|---|---|---|
| 地表、城史、可切换历史、图册、来信 | 已完成并验证 | 本地 Rust 回归及浏览器回归。该提交的 Chromium 分片共 65 首过、1 重试通过、2 跳过。WebKit 21 首过、16 跳过。未通过首轮的项目为 WebGPU 编译器测试，当次未获得适配器 |
| Web 静态包 | 已完成并验证 | 子路径和离线回归，静态资源检查。此提交是开发分支，跳过 Pages 部署 |
| Windows、Linux、macOS 桌面自检 | 已完成并验证 | 工作流的 Debug 与 Release 构建，28 个数值实验、画面读回与窗口。Windows 是 DX12 软件渲染，Linux 为 llvmpipe，macOS 为虚拟 Metal 设备 |
| Android 包与引擎实验 | 已完成并验证 | 三种 ABI，调试 APK、未签名的 Release APK 与 AAB。x86_64 模拟器离屏 Vulkan 和 OpenGL ES 的读回与数值自检通过 |
| Android 前台交互 | 开发中 | 本轮窗口验收失败。实际日志和后续改动见下节 |
| iOS 模拟器 | 已完成并验证 | ARM64 模拟器的 Metal 图形读回、数值实验、标题画面及窗口帧日志。设备归档另行生成 |
| GitHub Pages 公开访问 | 存在技术限制 | 需要仓库开启 Pages，来源为 GitHub Actions。仅当正式地址通过远端资源检查才计入 |
| Android 和 Apple 正式签名 | 存在技术限制 | 开发分支不接收发行凭据。该轮只得到未签名 Android 发布包和待签名 xcarchive |
| 实体设备与热稳定性 | 未完成 | [真机表](devices.md)。浏览器视口和模拟器不等于手机 |

## Android 窗口故障复盘

在 `proof-android/logcat.txt` 中，进程 2632 的最后一个幂次帧标记为第 4 帧。它随后打印了工作线程的 `SELFTEST PASSED`。Android 报告触摸分发超时，截图 `touched.png` 与 `sideways.png` 均出现无响应弹窗。后来进程号变为 6579。旧脚本等待 128 帧超时后只打印文字，最后仍接受了先前的自检标志。它还假定了旧首页按钮的位置。无法从该日志确认具体阻塞的线程和底层驱动行为。

修订后的方案把离屏引擎实验与可交互窗口分成两次独立的系统运行。仪器测试只在 Debug 注册。窗口测试使用实际 OS 触摸、前后台回调、窗口方向、日志、截图与同一进程的连续性。原有错误日志重新传给新校验器会被明确拒绝。另以 Linux 的 X11 鼠标驱动复测共用界面。Android 的结论仍需新的模拟器证据。

## 落星信差 · 63950cd

[网页记录](https://github.com/DeepShawn/project-infinity/actions/runs/51957398966) · [原生记录](https://github.com/DeepShawn/project-infinity/actions/runs/51957398974)

- 已完成并验证。三个 Chromium 分片共 73 项首轮通过，2 项跳过。WebKit 22 项首轮通过，17 项跳过。此轮开发分支跳过 Pages。首次取火在沙盒第 250 拍。触控验收覆盖选取冲击、比较街道、第四维绕行和送达回信。
- 已完成并验证。下载并检查五个原生自检报告，Windows、Linux、macOS、Android 模拟器与 iOS 模拟器各有 29 项数值实验与基准相符。「落星信差」摘要均为 `bca4913a3365b0b5`。图形读回包括 DX12 软件渲染、Vulkan、GL 和 Metal，未要求像素逐位一致。iOS 归档未签名。
- 开发中。Android 独立引擎自检通过。第二个进程 6415 的画面到达第 256 帧，无应用无响应记录。三次触摸依次进入任务、开始碰撞、取火。系统设置写入旋转值后仍为 1080 × 2400，横屏等待超时。保留该次失败的结论。改用 WindowManager 直接控制默认显示器的朝向，并要求横屏与恢复前后的截图尺寸、进程和日志相符。
- 已复现并修订。另一次 Linux Chromium 本地运行中，旧版离线测试过早读了缓存。独立重现时，异步谓词返回的值仍为 false，尚无激活中的控制器。现在轮询实际解析的值与控制器，随后核对缓存归属与断网重开。软件 Vulkan 环境还出现过 WebGPU 可用而 WebGL 2 上下文无法创建的情形，需同时验证两种图形后端才能判断回退路径。
- 本地针对性复测。启用 SwiftShader 的 ANGLE 与 WebGPU 适配器后，两种接口均可创建。WebGPU 丢失两次后自动重载到 WebGL 2，着色器编译也通过。正式网页的缓存清理与断网重开在三个新建的 Chromium 上下文内均通过。

## 首次公开发布 · 68f122a

[公开游戏](https://deepshawn.github.io/project-infinity/) · [技术实验室](https://deepshawn.github.io/project-infinity/lab.html) · [网页运行](https://github.com/DeepShawn/project-infinity/actions/runs/51959659549) · [原生运行](https://github.com/DeepShawn/project-infinity/actions/runs/51959659438)

- 已完成并验证。2026-12-26 默认分支部署后，正式首页和 20 个文件与网页构建逐字节相同。Chromium 153.0.8010.12 的 360 × 720 触控视口实际从 HTTPS 正式地址打开首页，点击信差进入沙盒，取得约 3.507171 × 10³¹ 焦耳的星火。浏览器离线模式下刷新由已激活的 Service Worker 响应，回到信差保持阶段 1。恢复联网后实验室 29 项通过，全部与原生摘要相同。使用云端 Mesa 软件渲染。
- 已完成并验证。首次运行的 Chromium 第 1 片在触控送信流程的街景等待中超时。相同提交另一次构建的 20 个文件内容相同，触控流程通过。默认分支重新执行失败分片后，合并报告为 Chromium 73 通过、2 跳过，WebKit 22 通过、17 跳过。此处保留首次失败，不能把任务级重跑计为首次通过。
- 已完成并验证。子路径下将 e3e50f7 的离线副本升级至 68f122a，期间没有清理浏览器数据。此前手动加入一颗天体，暂停在第 124 拍。新缓存生效，恢复四个天体、2.7405 年和摘要 `e0fdce7cef1d0ad7`。再用同源 Linux 本地 0.2.0 打开旧网页导出的文件，四个天体正常显示，独立来信槽重新编码与网页导出逐字节相同。
- 已完成并验证。Android x86_64 模拟器进程 6450 从 1080 × 2400 转到 2400 × 1080，日志有前后台切换，返回后命中同一滤膜控制。打包包括调试 APK、未签名发布 APK 和 AAB。此轮 Windows、Linux 和 macOS 的引擎自检均通过。
- 存在技术限制。该轮 Linux 制品依赖 GLIBC_2.43 的数学符号，无法在 Debian 13 的 glibc 2.41 启动。后续构建固定在 Ubuntu 24.04 并用 readelf 核对所需版本。iOS 模拟器第一次在完成 29 个数值实验后进程退出，尚未生成图形报告，第二次排队因 GitHub 托管容量不足被取消。后续验证单列。未使用实体手机。

## 长途观测 · 0.2.1 本地检查

- 已完成并验证。Linux Rust 1.97 锁文件工作区 332 项通过，Clippy 检查工作区、Wasm 主模块和音频模块。13 项 Python 验收工具测试，ShellCheck 与 actionlint 通过。Android ARM64、Windows x64、iOS ARM64 设备和模拟器的 Rust 核心通过目标检查。
- 已完成并验证。正式包 20 个文件，入口压缩约 2351 KB。Chromium 定向回归 8 通过、1 项因后端不适用跳过，后续用更新的报告格式复测实验室、探索引导和断网重开 3 项通过。WebKit 开发包的定向验证 6 项通过、1 项按浏览器跳过。横屏、方形、小屏和桌面检查真实控件区域，另有安全区数值测试。
- 已完成并验证。Linux 本地窗口用 X11 真实事件完成取火、转屏，保持 120 秒后正常关闭。Vulkan 和 OpenGL 用 Mesa llvmpipe 读回五个场景。浏览器首次两分钟连续测量实际历时约 144 秒，在地表样本中发现只统计连续两张之间的间隔会遗漏边缘停顿，现单列两端和全段最大值。
- 已实现待验证。正式地址的自动触控复验、iOS 延迟自检和 Linux 运行库上限以各自产物为准。实体设备功耗、热限制和恢复仍未完成。半小时测量与发布工作流的两分钟验证分别记录。

## 长途观测 · 1e1e80a 与 Android 修订

[网页记录](https://github.com/DeepShawn/project-infinity/actions/runs/51964281156) · [原生记录](https://github.com/DeepShawn/project-infinity/actions/runs/51964281226)

- 已完成并验证。1e1e80a 的网页流程 16 项通过。Chromium 的五个分片共 76 项首次通过、2 项跳过。WebKit 23 项首次通过、18 项跳过。正式站点的 20 个文件与 Actions 构建相符。在另一环境的 Chromium 153.0.8010.12 复测触屏取火、断网重开与 29 个实验，通过。碰撞传入 3.507171 × 10³¹ J，「落星信差」摘要为 bca4913a3365b0b5。
- 已完成并验证。68f122a 的 iOS 自检重跑后通过，五个原生平台的安装包、归档和测试记录中共 92 份文件通过清单核对。1e1e80a 的 iOS 模拟器 8.4 秒记录标题触点，137.177 秒自检成功，137.216 秒记录恢复绘制后的第 7830 帧。设备归档未签名。Linux 下载制品最高要求 GLIBC_2.39，在 Debian 13 上可执行并报告对应提交。
- 已复现。1e1e80a 的 Android 发布检查在 API 26 项目中检出对 API 29 热状态监听器的引用。该次未发布 Android 包。修订后以 SDK 36、Build Tools 36.0.0、OpenJDK 21 及 1e1e80a 的三份引擎库重新打包。双重版本判断将创建和释放监听器隔离在独立类里。Release lint 为 0 错误、5 警告。保留的警告涉及系统返回键属性、全向显示、动态 ABI 列表和两个图标建议。
- 已完成并验证。本地生成的 8 个 APK 和 1 个 AAB 均通过架构与引擎库核对。Release APK 通过 16 KB zipalign 检查。对 68f122a 的已下载制品、Android 及 Linux 窗口记录重验通过。Rust 工作区 332 项、Python 15 项、Clippy、actionlint 和 ShellCheck 通过。
- 已实现待验证。最低系统的独立验证读取 API 版本，触屏取火，切入后台，再在原进程中恢复同一个任务。API 34 保留独立引擎自检、转屏及回到前台的检查。各自的实际结果见对应提交工作流。模拟器与软件渲染不构成真机性能承诺。

## 长途观测 · ca46920

[网页记录](https://github.com/DeepShawn/project-infinity/actions/runs/51966994179) · [原生记录](https://github.com/DeepShawn/project-infinity/actions/runs/51966994096)

- 已完成并验证。网页 16 项流程全部通过。Chromium 76 项与 WebKit 23 项首轮通过，合计另有 20 项按环境跳过。正式站点 20 个静态文件一致。独立 Chromium 触控取火、断网重开与 29 项实验通过。另见[半小时观测](../benchmark/endurance-0.2.1/)。
- 已完成并验证。Android 发布构建与 API 34 模拟器前台交互通过。API 26 模拟器可安装 APK，但系统拒绝清空日志。该项没有完成触控与恢复验证，后续改用只读取本次尾部事件的方式。
- 存在技术限制。最低系统、iOS、原生整体验收分别以对应任务为准。Apple 正式签名、商店上架和手机真机测试均未完成。

## 旅程行囊 · 0.3.0 本地检查

- 已完成并验证。Rust 工作区 337 项、Clippy 工作区和 Wasm、TypeScript、Python 验收工具 16 项、ShellCheck、actionlint 通过。另完成 Android ARM64、Windows x64、iOS ARM64 设备和模拟器的 Rust 目标检查。
- 已完成并验证。正式网页包入口压缩约 2362 KB，20 个文件。Chromium 的 6 项行囊与布局测试、WebKit 的 3 项行囊测试，以及 Chromium 对游戏中收到文件的单独检查均通过。覆盖小屏、横屏、导出预览、重启、切回本机和链接权限。
- 已完成并验证。Linux 原生版用 llvmpipe 检查 Vulkan 和 OpenGL 的实际读回，29 项实验通过。X11 的系统交互在 120.1 秒中记录 552 帧，最长间隔 2347 毫秒。测试环境为并发构建中的软件渲染，无声音设备，不能据此推断真实手机帧率或音质。
- 已完成并验证。正式网页在 Chromium 手机视口暂停三体世界，导出行囊。Linux Release 原生窗口从文件打开副本，进入沙盒并在创作室新增「两扇门」回声图纸，导出的副本带回浏览器。网页初存、桌面读入和导出、网页预览和打开均为第 115 拍、3 个天体、摘要 `29e2cedf051208e5`。图纸由 0 张变 1 张，第一格读回回声开关已启用。测试直接对系统窗口发送点击，完整操作记录由网页工作流另行生成。
- 已实现待验证。正式站点发布与其余原生目标需要分别核实 Actions 运行记录。暂未迁移临时房间和他人寄来的世界。签名与真机边界同上。
