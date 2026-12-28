# 0.26.1 · 无光的天幕

[实验原理与结果](../../research/flare.md) · [Vulkan](vulkan.txt) · [GL](gl.txt) · [中位数](medians.json)

在 Linux x86_64 上用 llvmpipe 19.1.7、两个光栅线程运行。两组都保留了第一次预热的画面对照，耗时只计算其后的帧。数值是同步读回时的墙钟毫秒。数组第一列为当前管线，第二列为强制生成天幕或完整求值的对照管线。原始文件仅筛选测试进程标准输出中与本次对照有关的行，按实际顺序拼接。

- 星系相撞的每项耗时是 180 × 360 的九帧合计。每次重新启动进程。先跳过和先生成两种顺序交替，各三轮。每轮两组十帧逐像素比较，共 12 × 10 对画面。
- 恒星着色器的每项耗时是 256 × 192 的一帧。相同设备和渲染目标，两条管线交替先行，各八次。每组加上预热共比较九对画面。
- 采集后另加了海洋行星回归。新测试在天幕计时结束后运行，恢复前后的地表检查另列在 CI 的 `terrain-readback`，不混入计时表。

## 复查和复测

先在仓库根目录运行 `python3 -B benchmarks/flare.py docs/benchmark/flare-0.26.1`。它检查每一拍的宇宙摘要、点数、画面差异、设备和顺序，拒绝漏测与重复组别。再与 `medians.json` 比较。其他设备复测时不需要达到同样的时间。

在安装了两种驱动、Xvfb 和 Rust 工具链的 Linux 环境中可生成一组新记录。脚本仅向新临时目录写数据。

```bash
set -euo pipefail
out=$(mktemp -d)
export LP_NUM_THREADS=2
for api in vulkan gl; do
  export INFINITY_TERRAIN_GPU="$api"
  for first in skip force skip force skip force; do
    INFINITY_CLASH_FIRST="$first" xvfb-run -a cargo test --locked -p inf-game --lib \
      invisible_sky_matches_forced_draws -- --ignored --nocapture |
      tee -a "$out/$api-raw.txt" |
      grep -E '^Clash (Gl |Vulkan |forced first |frame |elapsed )' >> "$out/$api.txt"
  done
  INFINITY_CORONA_TIMING=8 xvfb-run -a cargo test --locked -p inf-renderer --lib \
    terrain_matches_all_draws -- --ignored --nocapture |
    tee -a "$out/$api-raw.txt" |
    grep -E '^(Gl / |Vulkan / |corona |readback )' >> "$out/$api.txt"
done
python3 -B benchmarks/flare.py "$out"
```

## 浏览器

构建网页、安装 Playwright 所需的浏览器后，在 `platforms/web` 内运行下列测试。Chromium WebGPU 在 Linux 上需要显示服务。测试通过 Playwright 报告附上 `collision.json` 与 `home-sky.json`。两个附件分别记录双星系和三体场景中的实际纹理申请、裁剪区及绘制命令。前端可见的申请次数不等于显卡驱动的常驻字节数。

```bash
xvfb-run -a npx playwright test --project=phone-webgl --project=phone-webgpu tests/instances.spec.ts
BROWSER=webkit npx playwright test --project=iphone-webgl tests/instances.spec.ts
```
