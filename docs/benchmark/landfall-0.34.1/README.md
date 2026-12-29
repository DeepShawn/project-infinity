# 半途断网 · 0.34.1 的传输实验

[原理与恢复路径](../../research/landfall.md) · [给玩家的处理方法](https://deepshawn.github.io/project-infinity/wiki.html#offline)

## 先固定引擎，比较切法

两边都放入同一份 0.34.0 优化后的 Rust 模块，未压缩时 6,192,459 字节，SHA-256 为 `2998569918c32777ab8ffacb547d4a5775a106648b5105418b5642aca0b7e17b`。仅作传输对照。正式版本重新编译，大小会受手册内容、工具链、路径及版本字符串影响。

Node 24.22.3，Zstandard 1.5.7。每组先热身一次，解开五次，逐段比对内容。[六种参数](pace.json)的时间在本机静态输入上测得，不含联网和编译。单帧合计指该帧压缩前后大小之和的最大值，进程还需要其他内存。

| 首段 / 上限 KiB | 等级 | 帧数 | 总字节 | 首段字节 | 平均重收字节 | 单帧合计 B | 单帧 P95 ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| 256 / 256 | 16 | 24 | 2,352,846 | 97,577 | 49,635 | 380,596 | 14.67 |
| 128 / 512 | 19 | 14 | 2,292,975 | 51,711 | 92,763 | 727,120 | 21.69 |
| **128 / 768** | **19** | **10** | **2,263,758** | **51,711** | **127,746** | **1,076,260** | **38.06** |
| 128 / 1,024 | 19 | 9 | 2,243,615 | 51,711 | 169,204 | 1,442,022 | 46.14 |
| 128 / 1,536 | 20 | 7 | 2,222,648 | 51,714 | 213,445 | 2,131,616 | 57.22 |
| 128 / 2,048 | 21 | 7 | 2,211,877 | 51,714 | 287,697 | 2,840,647 | 99.85 |

[故障试验](faults.json)把不同长度的网络分块交给真实解压器。另将 10 帧逐帧翻转一个位，每次要求在损坏处停止读取。完整流编译后与原模块核对导入和导出，缓冲路径逐字节校验。

## 启动等待

Linux 软件 WebGL 2，360 × 740，DPR 1。只有引擎限为每秒 512 KiB，每 16 KiB 放行一段。其余资源回环提供。每个样本开新浏览器，禁止 Service Worker，五对交替先后。首页有画面且「落星信差」可点才记可玩时间，随后实际触摸并核对场景。下表均为中位数，单位 ms。左为旧版，右为本次候选。

| 样本 | 传输 | 首格点亮 | 首页可玩 | 启动期最长帧间隔 |
|---|---:|---:|---:|---:|
| [Chromium 153](startup-chromium.json) | 4,487 → 4,318 | 305 → 227 | 5,772 → 5,670 | 533 → 517 |
| [WebKit 26.6](startup-webkit.json) | 4,488 → 4,318 | 319 → 250 | 5,561 → 5,591 | 265 → 382 |
| [Chromium 外层 gzip](gzip-chromium.json) | 4,489 → 4,319 | 298 → 240 | 5,905 → 5,863 | 550 → 533 |
| [WebKit 外层 gzip](gzip-webkit.json) | 4,489 → 4,319 | 318 → 286 | 5,861 → 5,659 | 343 → 469 |

本例减掉 89,088 字节，首格提前。首页可玩时间受初始化、软件绘制和机器负载影响，WebKit 不加外层 gzip 的一组晚 30 ms，最长帧间隔也变长。另在 WebKit [逐段定位](stagesD.json)三对样本，从首格到末格前的帧间隔峰值中位数由 79 ms 降到 39 ms，最长停顿出现在最后一段交付附近或之后。这个观测不能拆出驱动、编译与资源创建各自的开销。不能据此承诺手机启动时间或帧率。

作为对照，[每秒 16 MiB 的五对 WebKit](fastD.json)首页可玩时间中位数为 1,769 → 1,763 ms，首格 167 → 153 ms，启动期最长帧间隔 621 → 270 ms。短时高吞吐下载时，多帧解压更容易挤到一起。这些数值只描述这一台测试机。

## 如何复查

```sh
# 在两份源码分别打包。将同一份优化模块和匹配的绑定放进两边再打比较包
node --experimental-strip-types benchmarks/landfall.mjs platforms/web/src/wasm/infinity_bg.wasm
node --experimental-strip-types benchmarks/parcel.mjs platforms/web/src/wasm/infinity_bg.wasm
node benchmarks/transfer.mjs /path/to/old/dist /path/to/new/dist chromium 5 identity 512
node benchmarks/transfer.mjs /path/to/old/dist /path/to/new/dist webkit 5 gzip 512
cd platforms/web
node --experimental-strip-types --test packets.test.mjs
npx playwright test --project=phone-webgl tests/transfer.spec.ts
BROWSER=webkit npx playwright test --project=iphone-webgl tests/transfer.spec.ts
```

浏览器测试让 HTTP 服务器在发送约一半后断开 TCP 连接。在这份样本中，Chromium 和 WebKit 都从 930,942 开始取到最后一个字节，只续收 1,332,816 字节。对应页面上的格子未被清空。另覆盖忽略 Range、错误偏移、第二次截断、离线副本损坏、解压线程无法创建与中途失败。真实手机切基站、长时间热降频与系统回收后的表现仍待实测。
