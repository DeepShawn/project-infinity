# 掌中无限 · 开发约定

同一套模拟、同一套关卡和存档，运行在浏览器与原生设备上。玩家可以从手机触屏完成每个核心动作。已发布的世界地址可能被另一个版本、另一种处理器或另一种语言的用户打开。

## 从哪里开始

- 先读 [总览](docs/architecture/overview.md)、[里程碑](docs/plan/roadmap.md) 和与改动相关的测试。沿用现有 Rust 工作区及平台适配层。
- 玩法和触控在 `game`。平台接口是 `game/src/app/mod.rs` 的 `Host`。浏览器壳在 `platforms/web`，原生通用壳在 `platforms/native`，Android、Windows 和 iOS 的打包、资源与桥接分别在对应目录。
- 模拟以固定步骤和种子为准。超越函数使用 `inf_core::m`。不把 GPU 的像素、容器遍历顺序、可见帧数或墙钟的随机差异写进玩法状态。任何改变旧存档结果的改动都应说明迁移或版本处理。
- 宇宙坐标先以双精度减去观察者位置，再把相对坐标传给 GPU。保留 WebGL 2 的可用路径。用同一份 WGSL 跑浏览器与原生验证。
- 改动玩法、入口、按钮或存档流程时，同步维护[玩家 Wiki](platforms/web/wiki.html)和[实际操作测试](platforms/web/tests/wiki.spec.ts)。从游戏首页走通写下的路线，谜底默认折叠。修改全文后运行 `python3 tools/guide.py` 和 `python3 tools/font.py`，确保原生手册、字体与网页一致。发布方式和单文件导出见[手册文档](docs/architecture/handbook.md)。
- 输入文件、世界地址和律文来自其他人。解析前限制长度，验证结构、数值和引用有效性。律文只使用资源受限的游戏指令。存档留在玩家设备，不把代码、世界或传感器数据发回服务器。
- 新的中文界面文字应运行 `python3 tools/font.py` 并检查实际显示。若提示缺少点阵，运行 `python3 tools/font.py --unifont /path/to/unifont.hex` 同时生成轮廓与备用点阵。编译产物、测试截图、签名证书和密码均不进版本库。

## 验证与交付

1. 为修改增加能复现问题的最小实验。先做定向验证，再检查已有功能回归。真实输入、可复算的数值和实际读回的图像都可以用作证据。
2. 执行 `cargo test --workspace --locked`、`cargo clippy --workspace --all-targets --locked -- -D warnings`，并对 wasm32 的 inf-web 与 inf-worklet 执行相同静态检查。平台依赖和具体命令见 README 及两个 Actions 工作流。
3. 涉及界面时，构建正式网页，验证子路径、离线刷新、纵横屏和触摸区域。分开报告 WebGL 2、WebGPU、桌面原生、模拟器和真实设备结果。自检或基准失败时保留日志，调查原因后重跑。
4. 只有先确认算法变化、人工核对行为和跨平台复现，才更新 `tests/golden.txt`。不能靠抬高性能预算、关闭测试或替换为预制结果来过关。
5. 发布附版本、变更记录、校验值、测试范围和已知限制。所有签名材料从受保护的 Secrets 注入。缺少签名时标注待签名，明确归档与安装包的区别。
