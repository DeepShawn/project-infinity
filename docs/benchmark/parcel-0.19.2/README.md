# 0.19.2 分段传输实测

分两轮。先用 0.19.0 正式发布的模块选参数，再固定 0.19.1 的本地引擎，比较两套网页载入器。两轮的输入不同，分别列出 SHA-256。原理及取舍见[引擎按段抵达](../../research/parcel.md)。

## 首段和损坏隔离

[压缩取样](compare24.json) 的输入为 0.19.0 的 `assets/infinity_bg-CGoDdbR5.wasm`，共 5,493,900 字节。每列用普通 Zstandard 解码器还原，逐字节比较。原始模块摘要为 `f6efff89516032ba7452dd2d84d4f63490913a79f8dbfbfb62ba0d2646478171`。

| 打包环境 | 21 段合计 | 能交出首段时已读字节 | 损坏后及时中止 |
|---|---:|---:|---:|
| [Node 22.15.0，Zstd 1.5.6](probe22.json) | 2,053,263 | 97,578 | 21/21 |
| [Node 22.24.0，Zstd 1.6.0](probeRunner.json) | 2,053,233 | 97,540 | 21/21 |
| [Node 24.22.3，Zstd 1.5.7](probe24.json) | 2,053,233 | 97,540 | 21/21 |

“首段”列每次只给解码器一个完整压缩帧。另做任意块大小测试，网络将多个帧装在同一块时，已读字节可能更多。每次破坏一段中间的一个比特，验证已交给下游的部分全部正确，出错段未交出，上游取消，没有读取下一段。正常传输分别走流式编译和完整缓冲路径。压缩实现版本可能改变传输文件，解码结果必须完全一致。Node 22.15 和 22.24 生成的表格有 9 行不同，请勿在两次构建间混用分段表和模块。

```sh
# 安装本版 platforms/web 依赖后，在根目录执行
node --experimental-strip-types benchmarks/parcel.mjs "$WASM" --compare
node --experimental-strip-types benchmarks/parcel.mjs "$WASM"
```

## 限速冷启动

对照引擎用提交 `4f8839f` 本地 `web` 配置构建，共 5,497,082 字节，SHA-256 为 `65287d59f5424b9a7ba916f0edf883cc15dec2dcbf028affe6c36f5c6194e391`。Vite 分别构建 0.19.1 和 0.19.2 的网页入口。新入口使用 wasm-bindgen 的 `--omit-default-module-path`。两份发布目录中的引擎解码后摘要必须相同，脚本会先校验。构建工作目录可能改变 Wasm 内的错误路径，比较时要固定它。

| 逐文件 gzip 口径 | 旧入口 | 分段入口 | 节省 |
|---|---:|---:|---:|
| 引擎 | 2,325,702 | 2,055,224 | 270,478 字节 |
| 首屏总计 | 2,463,809 | 2,198,518 | 265,291 字节 |
| 离线总计 | 3,140,999 | 2,876,122 | 264,877 字节 |

压缩帧文件原长 2,054,591 字节。这里对两版文件再走同一套 gzip 统计，计入脚本、分段表和许可，模拟传输与部署服务的实际响应头可能有差异。

每次创建新浏览器，阻止服务工作线程复用缓存。共享 Linux x64 环境，Playwright 1.63.0、360 × 740 触屏视口、像素比 1、WebGL 2 低画质、Node 24.22.3。仅将引擎按 16 KiB 一块限速至 512 KiB/s，其他资源从本地服务器直接响应。计时从页面时间原点到首页已有画面且能定位「来信」按钮，再实际点击并断言进入来信、只请求一次引擎、没有页面异常。按轮次交替先后，每个浏览器 6 对。带逐段读数的入口和更早一轮分别测 24 次。以下是带读数的一轮。

| 原始样本 | 旧版中位数与范围 | 分段版中位数与范围 | 中位数下降 |
|---|---:|---:|---:|
| [Chromium 153](ring-chromium.json) | 5,577 ms，5,476–5,666 | 5,178 ms，5,073–5,580 | 7.2% |
| [WebKit 26.6](ring-webkit.json) | 5,379.5 ms，5,298–5,513 | 4,949 ms，4,840–5,093 | 8.0% |

```sh
# 在两个目录中，均按 README 的 Web 步骤构建。保留 0.19.1 的 target 和平台资源。
# 在 0.19.2 目录用该版生成的无默认网址绑定加载同一个已优化模块。
cp "$PREVIOUS"/platforms/web/src/wasm/infinity_bg.wasm platforms/web/src/wasm/
cp "$PREVIOUS"/platforms/web/public/wasm/audio.wasm platforms/web/public/wasm/
(cd platforms/web && npm run build)
node benchmarks/transfer.mjs "$PREVIOUS"/platforms/web/dist platforms/web/dist chromium 6
node benchmarks/transfer.mjs "$PREVIOUS"/platforms/web/dist platforms/web/dist webkit 6
```

早一轮尚未加外圈逐段读数。[Chromium](transfer-chromium.json) 的中位数从 5,601 ms 降到 5,001 ms，[WebKit](transfer-webkit.json) 从 5,461.5 ms 降到 4,885 ms。两轮基线本身也有波动。这里只比较每一轮内两种传输方式的观测值，不能把不同轮次之间的差异直接归因于界面改动。

复测请用临时目录并安装两个 Playwright 浏览器。上述对照构建仅用于计时，随后调整了失败提示语。发布包从当前源码重新构建，正式构建体积见[阶段评审](../../review/status.md)。这里没有模拟真实网络延迟、丢包、移动处理器或 CDN 缓存。实际主要收益会随设备、网络与浏览器编译策略变化。
