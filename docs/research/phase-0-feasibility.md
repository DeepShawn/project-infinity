# 阶段零：跨平台技术可行性

目的：在写引擎之前，先回答"一套 Rust + wgpu 代码能不能真的在所有目标平台上编译、链接、画出东西"。
验证用的是一个最小程序：HDR 离屏目标、模板缓冲、三维纹理、实例化绘制，画完读回像素比对。

| 平台 | 编译 | 链接 | 实际运行 | 说明 |
|---|---|---|---|---|
| Linux 原生（Vulkan） | ✅ | ✅ | ✅ 像素读回一致 | 软件 Vulkan（lavapipe） |
| Web / WebGPU | ✅ | ✅ | ✅ Chromium | 软件渲染的 Chromium，不是真机 |
| Web / WebGL2 | ✅ | ✅ | ✅ Chromium | 同一份 WGSL，由 naga 转成 GLSL ES 3.0 |
| Android arm64 | ✅ | ✅ `.so` | ❌ 未在设备上运行 | 本机没有 KVM，模拟器放到 CI |
| Windows x86-64 | ✅ | ✅ `.exe` | ❌ 未运行 | 交叉编译（MinGW）；运行放到 CI |
| iOS arm64 | ✅ `cargo check` | ❌ | ❌ | 链接需要 Xcode，放到 CI 的 macOS |

**没有在任何真实手机上测试过。** 后续文档里凡是"已验证"都指上表这种含义的验证。

## 结论

- 图形：wgpu 31 一份 WGSL 覆盖 WebGPU、WebGL2、Vulkan、DX12、Metal。WebGL2 没有存储缓冲和计算着色器，
  所以核心画面只用顶点/片元管线；计算着色器只作为可选增强。
- 体积：空引擎 WASM 经 `wasm-opt -Oz` 后 gzip 约 886 KB，其中大半是 naga 与 wgpu。可以接受。
- 线程：GitHub Pages 不能设置 COOP/COEP，因此 `SharedArrayBuffer` 只能当作增强，不能当作前提。
  重活（地形、宇宙网）写成可序列化的任务，原生用线程执行，网页用独立 Worker 执行。
- 确定性：所有超越函数走 `libm`，不开 fast-math。同一份模拟在 x86、ARM、WASM 上逐位一致；GPU 结果从不参与规则判定。

## 踩过的坑

| 现象 | 原因与处理 |
|---|---|
| Windows 链接报 *export ordinal too large* | 调试版 `cdylib` 导出过多符号；只有网页和 Android 需要 `cdylib` |
| wasm-bindgen 找不到 `target_features` | `strip = true` 把它删了；网页配置改为由 wasm-opt 清理 |
| 纹理描述符缺字段 | wgpu 31 新增 `texture_binding_view_dimension` |
