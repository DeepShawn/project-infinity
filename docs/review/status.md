# 0.2.0 阶段评审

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
