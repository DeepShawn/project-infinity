# 分步练习 · 0.36.0 验证记录

[手机玩法](https://deepshawn.github.io/project-infinity/wiki.html#practice) · [设计与边界](../../architecture/lessons.md) · [录制与接手测试](../../../game/src/session/reel/cue.rs) · [浏览器操作](../../../platforms/web/tests/lesson.spec.ts) · [原生窗口](../../../tools/lesson_check.py)

## 能否在每个停点接手

先知在新建的标准房间内求解。录制器把得到的输入送入另一份房间模拟，剪到第一次胜利。再从初始状态出发，对每个标记比较逐拍重演和每批最多八拍的重演。接手后逐项核对世界摘要、人生数量和房间是否已经结束。然后让原记录继续直到验证终点。

|关卡编号|练习拍数|接手点|文件字节|
|---|---:|---:|---:|
|wake|378|2|538|
|fold|249|4|484|
|inside|1454|2|1207|
|stairs|529|2|656|
|walls|648|3|236|
|fourth|535|1|725|
|key|829|8|980|
|echo|2193|2|794|
|loan|1384|5|1093|
|lines|1113|4|2164|
|size|901|2|917|
|light|778|2|887|
|tilt|1591|7|520|
|law|584|2|577|
|palm|1050|2|1261|
|one|2050|6|1325|
|horizon|130|2|90|
|spindle|166|3|97|
|chime|349|2|84|
|tower|1010|6|561|
|合计|17921|67|15196|

本地 20 关和 67 个接手点通过。文件大小是当场录制的输入总量，安装包没有附带这批通关文件。工作线程往返、撤销后迟到的结果、越界关卡号另测。

## 失败记录与修正

- 第六关初次录制 共 621 拍。玩家第 535 拍就已抵达，剩下的转身生成了不能接手的停点。按首次抵达截断后核对全部 20 关，每个停点都早于胜利。
- 「平行线」倒流后，当场读取两层空间的断言失败。分叉先进入历史，下一拍才创建另一层。对两条分支都施加一个空输入，实际分别读到一层、两层。四个停点逐拍与分批重演相同，练习钟 1113 拍、房间钟 980 拍，[实验](../../../game/src/lab/trials/lesson.rs)摘要为 `9c040f42dc8fd07a`。
- 初次在 WebKit 视口从接手画面直接刷新，主页没出现「继续」。系统离页时才尝试写入，浏览器可能来不及提交。开始练习就调用原局的续玩保存逻辑，保留原有的关卡种类、两秒门槛和访客限制。测试在原局超过 144 拍后开始练习，接手、点继续、直接重载。没有额外触发隐藏事件，也没有调用存储的等待接口。两种浏览器均核对重载前后的续玩字节完全相同，再点「继续」回到非访客原局。

## 屏幕与离线回放

- Chromium 的手机、小屏、横屏、平板、桌面五种 WebGL 视口共通过 11 项。WebKit 的手机视口通过 7 项。软件 WebGPU 另通过 1 项。检查金圈位置、拿起方块、倒流分叉、第四个方向、接手通关、原局恢复和 Wiki 搜索。
- Linux 真实窗口的 Vulkan 和 OpenGL 路径均跑过 11 次操作和 8 次状态记录。按步骤播放、倒回、跳过和接手，最后对照原局。两者在开发过程中分别运行，整合版再重复测试。
- 本地离线回归里 91 步中有 85 步断网，18 次传输探测不可达。「换尺」从第 30 拍演示到第 71 拍，回到第一步后接手。接手前后的世界摘要都是 `fbae8aa9529d62dd`。退出练习回到原局第 48 拍。另查 62 项实验。该轮离线回归早于提前写入续玩记录的修正。
- 离线 Wiki 共 64 篇，单文件 77,893 字节。Chromium 和 WebKit 各检查 9 档宽度，分别开启和关闭脚本。无脚本仍能沿目录到达练习说明。

## 复测

```sh
cargo test --locked -p inf-game --lib every_annotated_stop_can_be_reached_and_taken_over -- --nocapture
cargo test --locked -p inf-game --lib the_same_gesture_can_leave_a_branch_or_an_echo -- --nocapture
cargo test --locked -p inf-game --lib cancelled_or_late_lesson_cannot_take_over_another_room
cargo build --locked -p inf-native
xvfb-run -a python3 -B tools/lesson_check.py target/debug/infinity target/lesson-proof
tools/build-web.sh
cd platforms/web
npm run build
npx playwright test tests/lesson.spec.ts --project=phone-webgl --project=iphone-webgl --workers=1
```

这里的浏览器均使用桌面软件渲染。没有测量真实手机的触感、散热、长时间运行速度或系统回收数据库事务的可靠性。练习不会授予过关进度，不能替代在原局动手解谜。
