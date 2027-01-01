# 轻装启程 · 0.53.0

[格式](../../architecture/stow.md) · [预筛试验](../../research/stow.md)

## 使用同一份 Wasm 比较传输量

取 0.52.0 本地构建产生的 6,737,654 字节 Wasm。SHA-256 为 `51c0d97a17dfb7a2b8e39ddd53c43d4708055e5826ee7fb4abe28c4d4d604710`。下表只改变构建器与传输布局，单位为字节。

| Node | Zstandard | 直接压缩 | 分列后压缩 | 减少 |
| --- | --- | ---: | ---: | ---: |
| 22.15.0 | 1.5.6 | 2,378,666 | 2,253,500 | 125,166 |
| 24.22.3 | 1.5.7 | 2,378,032 | 2,246,356 | 131,676 |

两种构建器都处理 44 个完整的 128 KiB 代码块。输出共 27 个可校验组，23 组有还原标记。两个候选文件、未分列的对照文件均经独立程序还原后逐字节比较。Node 24 的两份网页只改变打包和解码代码，首屏按 gzip 计从 2,580,595 降至 2,449,717，离线目录从 3,280,559 降至 3,149,680。这里使用相同的 Wiki 和程序，以免正文、字库和版本变更影响差值。

## 复算

在仓库根目录用项目指定的 Rust、wasm-bindgen、Binaryen 和 Node 22.15+ 运行。重建其他版本会得到不同的压缩大小和校验值。

```sh
tools/build-web.sh
(cd platforms/web && npm ci && npm run build)
node --experimental-strip-types benchmarks/parcel.mjs platforms/web/src/wasm/infinity_bg.wasm --built
node --experimental-strip-types benchmarks/stow.mjs platforms/web/src/wasm/infinity_bg.wasm 9
python3 -B benchmarks/stow_verify.py platforms/web/dist/assets/infinity_bg-*.zst --check platforms/web/src/wasm/infinity_bg.wasm
python3 -B -m unittest discover -s tests -p 'test_stow.py'
```

- [传输回归](../../../benchmarks/parcel.mjs)核对部署字节，依次破坏每个压缩组。再保持传输字节完全不变，撤下每个非空还原标记，确认展开数据的校验能拦住错序。八种喂入试验包括非对齐长度、整个响应和逐组交付。最后比较流式编译的进出口，并核对整份模块的字节。
- [独立还原](../../../benchmarks/stow_verify.py)没有导入构建器、分组表或浏览器恢复器。Python 使用双端队列分别从两头取数。也可把下载的 `.zst` 路径交给它，添加 `--write recovered.wasm` 写到一个新文件。解压不会执行其中的程序。以已有原件核对时添加 `--check 原件路径`。
- [解码计时](../../../benchmarks/stow.mjs)先预热两轮，再交替切换先后顺序。每次完整解码一份模块，在计时区外与原件比较。使用进程 CPU 时间，包含 fzstd 与恢复次序，不含网络、Worker 通信、CRC、Wasm 编译和绘制。
- [浏览器比较](../../../benchmarks/transfer.mjs)接受两份含有相同解码结果的实际网页，按给定的 KiB/s 只给引擎响应限速。每轮启动一个新的浏览器，交替先后次序。程序检查是否进入主页且出现可点的入口。示例中的两个目录需要分别构建。

```sh
node --experimental-strip-types benchmarks/transfer.mjs path/to/regular/dist path/to/stow/dist chromium 3 identity 512
node --experimental-strip-types benchmarks/transfer.mjs path/to/regular/dist path/to/stow/dist webkit 3 identity 512
```

所有时间都只能描述运行记录时的测试环境。移动网络的丢包、实际设备的 CPU、浏览器调度、温度和散热可能改变结果。

## 让浏览器实际开局

[12 次独立冷启动记录](transfer.json)。Linux，Chromium 153.0.8010.12 与 WebKit 26.6，两个浏览器均走 Gl。每次使用全新浏览器。仅将引擎响应限速到 512 KiB/s，无额外内容压缩，其余资源由本机提供。每个浏览器做三对，先后顺序依次为原版、分列，分列、原版，原版、分列。每次都实际点开首页的信。

表中单位为毫秒，每列各取三次的中位数。响应一列是本机服务发送引擎的时长。其余列从导航开始计时，分别记录首格亮起、27 格全亮和首页绘制后出现可点的信。各列独立取中位数，不能相减来估算单个处理阶段的耗时。

| 浏览器 | 传输布局 | 首格 | 响应 | 全亮 | 首页 | 首页最短至最长 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Chromium | 原版 | 307 | 4,537 | 4,697 | 7,006 | 6,778–7,661 |
| Chromium | 分列 | 361 | 4,285 | 4,473 | 7,050 | 6,741–7,168 |
| WebKit | 原版 | 339 | 4,535 | 4,730 | 6,420 | 6,330–6,639 |
| WebKit | 分列 | 309 | 4,285 | 4,464 | 6,293 | 6,088–6,495 |

文件节省的字节在这个带宽下折合约 251 毫秒。两种浏览器都提前亮完 27 格，首页用时的区间均有重叠。Chromium 的首页中位数增加 44 毫秒，WebKit 减少 127 毫秒。样本小，启动还受到编译、图形管线和进程调度影响。这项改动以减少下载量为目标，实际手机的启动时间待测。
