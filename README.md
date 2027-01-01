# PROJECT ∞ · 掌中无限

[直接游玩](https://deepshawn.github.io/project-infinity/) · [中文玩家 Wiki](https://deepshawn.github.io/project-infinity/wiki.html) · [技术实验室](https://deepshawn.github.io/project-infinity/lab.html) · [如何复测](docs/architecture/performance.md)

在一座城里找到一块石碑，回到它尚未立起的年代。改写那段历史，再回到同一个路口。把两种历史印在不同的空间切片上，画一扇门，走进去试试。

《掌中无限》是一款中文、触控优先的实验游戏。宇宙模拟、房间、时间线、人工生命、图纸和存档都在本机运行。Rust 工作区编译到 WebAssembly、Windows、Android 和 iOS。共享的 wgpu 渲染器使用平台图形接口，原生程序直接在系统上运行。

[开发计划](docs/plan/roadmap.md) · [变更记录](CHANGELOG.md) · [核验记录](docs/review/status.md) · [设备与限制](docs/review/devices.md) · [性能基准](docs/benchmark/README.md) · [构建记录](https://github.com/DeepShawn/project-infinity/actions)

## 开始玩

第一次玩，点游戏首页的 **Wiki** 或按 H，选[双生星港](https://deepshawn.github.io/project-infinity/wiki.html#twins)。也可以[直接练习](https://deepshawn.github.io/project-infinity/#w=4oieVwH2j4l1CAgBVFdJTgIBAA)。轻点蓝星，走两站，回到中央。换一条航线再回家，想办法把指北针送回金环正中。如果走偏了，点「重走回程」，再点「找镜港」。点「去星盘」后可以试试[三步回家](https://deepshawn.github.io/project-infinity/wiki.html#triangle)。想逛一逛就查[星盘 24 站](https://deepshawn.github.io/project-infinity/wiki.html#atlas)。查找框可以输入「回声」「换手机」或站号。金色解答要自己点开才会看到。网页游戏完成离线准备后，断网也能查。原生版随包提供同一套攻略。在想重读的文章标题旁点「放书签」，下次打开 Wiki 直接点书签。[获取单文件与维护说明](docs/architecture/handbook.md)

**[原生窗口黑屏时](https://deepshawn.github.io/project-infinity/wiki.html#softdraw)**　桌面版可加 `--paper` 启动，驱动不可用时也会自动尝试。由本地编译的 Rust 核心绘制，通过系统原生表面提交。[原理、开关和取样方法](docs/architecture/paper.md#原生窗口)。

**[网页黑屏时](https://deepshawn.github.io/project-infinity/wiki.html#softdraw)**　[用纸上星海开始](https://deepshawn.github.io/project-infinity/?gpu=paper)。不用清空网站数据。仍在原来的浏览器里打开，沙盒恢复后轻点右侧时间杆的圆钮继续。软件绘制采用省电画质，性能测试请看[实验室](https://deepshawn.github.io/project-infinity/lab.html?gpu=paper#film)。

**[画中寄影](https://deepshawn.github.io/project-infinity/wiki.html#duet)**　把一条红环脚步寄给朋友，等对方用白点接住两束光。打开回信，从第一束光接手，试试比紫菱晚两拍换层。也可以一个人玩 Wiki 里的示例。[信里有什么](docs/architecture/duet.md) · [独立核对两条路](docs/benchmark/duet-0.54.0/README.md)

**[画中追影](https://deepshawn.github.io/project-infinity/wiki.html#inkshadow)**　打开[流星来信](https://deepshawn.github.io/project-infinity/wiki.html#inkwalk)，完成一次「画中迷城」。在出口点「画中追影」，让刚才的自己带路。你能隔着两层纸，和自己的影子接住两束光吗？

**[地表裁剪](https://deepshawn.github.io/project-infinity/lab.html#film)**　选一档画质，点「开始放映」。比较地面和两生街的分区数，看看转身时有多少地形可以省去绘制。[怎么看](https://deepshawn.github.io/project-infinity/wiki.html#rates)

**[画中迷城](https://deepshawn.github.io/project-infinity/wiki.html#inkwalk)**　跟朋友轮流画一封信，沿着你们的笔迹进去走一圈。找到两处双环，从第四维绕到河对岸。一个人可以用两次样字。

**[寄画接笔](https://deepshawn.github.io/project-infinity/wiki.html#airmail)**　把一半月亮画在信纸上。点「寄画」，等对方找回月亮，再画上另一半寄回来。一个人也可以轮流用两支笔。

**[风写回信](https://deepshawn.github.io/project-infinity/wiki.html#windpost)**　从「谜题 → 一信两城 → 换信」借来一张纸。写一个字，让风带着它穿过整座城。试试把下面一排数字挪到和上排一样的位置，再点「回信」。

**[星河溯源](https://deepshawn.github.io/project-infinity/wiki.html#infall)**　轻触首页星点，等落点出现，点「星河溯源」。一片物质正汇进星团，另一片悄悄离开。拨一拨时间，找它们恰好各有六束穿过球面的那一刻。也许它从未发生过。试着证明你的猜想。

**[月影入城](https://deepshawn.github.io/project-infinity/wiki.html#dayfall)**　点「谜题 → 三城同刻 → 月影入城」。去苏玛，拖动时间，找太阳从月亮边上探出来的那一瞬。等它露出一半，点「留影」。把这一秒带回三座城，猜猜哪儿还在黑夜里。

**[引力蝴蝶](https://deepshawn.github.io/project-infinity/wiki.html#flutter)**　在沙盒的「开端」推两颗星，看第三颗星如何离开原来的轨迹。拖动距离曲线，进入任意一拍，把两种未来都带进时间树。想从自己的星系起步，到「存取」里打开同名入口。

**[帧率记录](https://deepshawn.github.io/project-infinity/wiki.html#rates)**　从首页设置点右上角，开始后退回去玩。回到「记录中」拖图看卡顿发生时的场景和画质。可把逐秒数据存为 CSV，拿同一段操作比较不同画质。默认关闭。

**[四维翻印](https://deepshawn.github.io/project-infinity/wiki.html#seal)**　方印送到了，模子却像另一只手。点「四维翻印」或[直接打开空台](https://deepshawn.github.io/project-infinity/#w=4oieVwE8RA62DAwBSEFORAYBAP8CA_w)。把三颗实珠转进同色空环。先试试只动 XY、YZ，再把珠子转进 W。留心起点和终点之间的白楔。点「出题」，可以把 72 种题目中的任意一种寄给朋友。

**[折返增重](https://deepshawn.github.io/project-infinity/wiki.html#foldway)**　从「谜题 → 一信两城」找到来信的主人，选「折返增重」。两座城市之间有两对门。带着一枚 12 千克的方印走一圈，回来时，手中的印有多重？点「取印」，按住直行，停在秤上方可以决定要不要放下。试试倒退穿过同一扇门。

**[一信两城](https://deepshawn.github.io/project-infinity/wiki.html#fix)**　[打开一封没有落款的信](https://deepshawn.github.io/project-infinity/#w=4oieVwEsxK1fCgoBQ0FMTAQBAAAB)。四座钟都收到了「请来广场」。在曲线上找两次四线过零，换一座听站对照预报，去那座城走一走。在「换信」里还能给朋友出题。

**[随手查](https://deepshawn.github.io/project-infinity/wiki.html#field)**　走到一半忘了下一步？长按画面里的返回箭头，房间内长按暂停。看到「松开查 Wiki」就松手，手册翻到这一关。关掉后接着走。有键盘时可按 F1。

**[星光藏书](https://deepshawn.github.io/project-infinity/wiki.html#library)**　[借两张底片去奇恒](https://deepshawn.github.io/project-infinity/#w=4oieVwG20DqeDQ0BRk9MSQcBAAAGIwAA)。让制镜图跟着光在两颗星之间来回跑。试着把回信的圆环停到金线里，寄出去，看看石碑会变成什么。点「看原来的城」，和同一年的广场对照。

**[失传的星仪](https://deepshawn.github.io/project-infinity/wiki.html#parallax)**　[从奇恒的石碑出发](https://deepshawn.github.io/project-infinity/#w=4oieVwF-P63YCAgBR0xBUwIBAA)，看同一座城两次造出星仪。选两个相隔数十年的夜晚，把蓝圈调到金点上。找到霁舟后，飞过去看看它的行星。

**[我来试](https://deepshawn.github.io/project-infinity/wiki.html#practice)**　在「谜题」进「醒来」，左上暂停，点「分步练习」。先看一步，再按左箭头退回去。「我来试」后点「继续」，自己拿起金圈里的方块。随时可以暂停，回到原局。

**[20 间房的攻略](https://deepshawn.github.io/project-infinity/wiki.html#room-index)**　在房间点左上暂停，再点「本关攻略」。先试文章开头的动作，卡住再展开提示。点「返回游戏」后选「继续」。暂停后也可以按 H。独立阅读时可查「第十关」或「平行线」。

**[无火转身](https://deepshawn.github.io/project-infinity/wiki.html#righting)**　[登船](https://deepshawn.github.io/project-infinity/#w=4oieVwHL34FICQkBS0VFTAMBAAA)，用配重转向。先从左下角围一格，试试看回到原点时船头指向哪里。在「双生星港」走完第一圈也能点「转身」，试着对准刚刚量到的偏角。想自己出题就去「自由画」。[转向原理与题卡格式](docs/research/righting.md)

**[一星五影](https://deepshawn.github.io/project-infinity/wiki.html#camera)**　从「星路」出发。拖动小图的红点，越过金线，让三个像变成五个。打开「时刻表」，点最晚到达的光，拍下一次长曝光。在「自由」里接入引力渡口，看看早发的信号能不能比晚发的更迟到。详见[成像原理](docs/research/caustic.md)。

**[先到的我](docs/research/returning.md)**　从「谜题」进入，选「自由」再点第二条历史。点三次「下一幕」，蓝球已经抵达桌沿。第四次才轮到金球进入那扇把它送回来的门。试着停在碰撞时刻，切到另一条历史看看。

**[引力渡口](docs/research/jacobi.md)**　从「星路」进入。红纹是探针此刻进不去的区域。试着把初速调到 0.70，看两颗星中间开一条缝。选「返航」，保留一条对照后把方向往回拨一格。用时间尺找出哪一发能回来。点「双线沙盒」可以改动两条历史。

**[断星来信](docs/research/detour.md)**　[直接接收断星原题](https://deepshawn.github.io/project-infinity/#w=4oieVwHsseg_EhIBTUlTUwwBAwEDBBAV______8)。原来经过 04 号站的一封信断了。从 01 出发，六步绕开它回到家。三根针都对准了，金灯却可能熄灭。复通后可把答案寄回去。想自己出题，从首页进入「万象星盘 → 断星」画一个六步闭环。

**[再转一圈](docs/research/spin.md)**　从「万象星盘 → 干涉」出发。先让三根轴都回到起点的方向，同时让金灯熄灭。走不通时点「引航」。在试验台可以把走过的闭环存作参照，再让另一条路线与它相遇。点中央两盏灯之间的位置切换相位。

**[万象星盘](docs/research/armillary.md)**　点首页上方「万象星盘」，按名字或编号选一站，再点中央晶体出发。切换到「回环」，从 01 出发，点亮着的星。带指北针绕一圈回家时，让针尖和右侧的白点同时落进金环。长按一颗亮星试航，滑到另一颗比较，松开不落子。走不通时点「引航」，试试能否把指北针带成指南针。

**[暗星天平](docs/research/dark-star.md)**　点首页标题进入「星路 → 暗星天平」。金点是三颗恒星的照片。拖动中央网格，或点 X、Z 下方的加减号，试着让模型的青线穿过金点。若翻面后两条轨道还是重合，打开光谱，或者回到第 16 天给一颗星施力。锁定后点「进沙盒」看两段历史如何分开。可以先点「？」看当前关的提示。

**[第七星](docs/research/meridian.md)**　从「星路 → 六站 · 第七星」出发。从船上看，远星可能在七个不同的距离上。任选两站借来望远镜，拖动刻度找出它有多远。转动星图，从侧面看看另外六个测距为什么会骗人。定星后点「四次补拍」，用四张模糊的照片测出邻星的距离。

**[逆潮](docs/research/undertow.md)**　进「星路 → 相位海 → 逆潮」。海峡对面有一座灯塔在求救。倒放两段录音，让水波回去寻找它。第三岸的救援船要去最亮的地方，还是绿环所在的地方？保存方位后，点「双灯求救」。先听混合声，滑动柱图选塔，消去它的回声，再听一遍。

**[听见第四维](docs/research/sonar.md)**　从「换尺 → 量尺 → 叩门」进入。选几只听筒，分清所有可能的敲击点。青橙两处的声音相同时，试着给其中一只听筒换个方向。最后一阵可以转门。分清后点「盲听寻址」，听一封没有地址的来信，试着找出它从哪里寄来。

**[叩门](docs/research/aural.md)**　进入第十八间「换尺」，打开量尺，在顶端点「叩门」。先在脚下敲一下，听两扇门后传回的声音。为什么看起来一远一近，声音却同时回来？点第二行单听，再把圆图向右拖半个直径。声音会转到左耳。移动敲击点或重接两扇门再听一遍。

**[归光钟](docs/research/bezel.md)**　从沙盒选「黑洞之宴」，点「归光钟」。拨动蓝色刻度，让光绕过黑洞，从身后追上自己。第二站要让两束不同路程的光同时抵达。可以拖动时间尺回看，或点「看光环」，从发射台的高度转动视角。按住轨道图拖动，沿半径放下一圈悬钟，查看两束光何时穿过它。回到沙盒改光速，看看一刻变成了多少秒。

黑洞移出画面后，副本最多保留 119 帧。想看它何时释放，可以到[技术实验室](https://deepshawn.github.io/project-infinity/lab.html)做耐久测试，导出数据，对比「黑洞之宴」和下一次「宇宙网」的 `lensBytes`。[读回方法和开销](docs/research/stable.md)

**[光子环](docs/research/photon.md)**　进入沙盒，选「黑洞之宴」并暂停。先取消工具、天体选中和重力罗盘。在黑洞中心按住约半秒，再向亮边缓慢拖动。观察指尖测光的轨迹是落入视界还是逃向远方。越贴近暗环的边缘，光越有机会绕过一整圈。松手收起测量，双指调整镜头。

**[一箭双界](docs/research/sling.md)**　点首页标题进入星路，选「一箭双界」。为两条历史里的探针选同一组初速，让它们分别飞入目标门。按住速度图查看附近五行五列。第三关需要留出四个方向的调整余量。轻点圆盘切换航线，横拖圆盘看两条时间线中的恒星离探针有多远。支持计算着色器时，[双界星谱](docs/research/spectrum.md)还能显出白点之间的命中带。长按发射再松手，试射一格内的星雨。看小窗里有多少白点在两界同时命中。试射不计分，轻点才正式发射。

**[绘海](docs/research/reef.md)**　[直接挑战手绘的 ∞ 海图](https://deepshawn.github.io/project-infinity/#w=4oieVwENnO1eIBYBUkVFRhoBAAAAADAGSAmEEEgJMAYABQEFJwXAAP8)。拖动金色刻度，让暗塔降到 30% 以下、明塔升到 170% 以上，解开后可以寄回你的相位。

要画自己的海图，点首页标题 → 星路 → 相位海 → 绘海。从海上起笔建岛，从礁石上起笔擦除。松手后等海面选出一对灯塔，按「寄出海图」分享。题卡只带海岸和塔位。找不到合适的塔时，给海水多留些通路。

**[相位海](docs/research/ripple.md)**　点首页标题进入星路，再点「相位海」。两束水波在三片海岸相遇。拖动金色刻度，让一座塔安静，另一座起浪。点海面放下探针，用蓝轴回看波峰经过的瞬间。第三岸要先接通两道门。达标后点「刻下潮印」。

**[重力罗盘](docs/architecture/compass.md)**　沙盒里打开「法则 → 重力罗盘」。拖动白点让星群落向手指，或倾斜手机改变重力。点圆心归零，倒回时间观察已有的轨迹。

**[星路 · 同一刻](docs/architecture/braid.md)**　点首页标题。让三颗星飞出边界，认出一枚四维晶体，留两道回声打开一扇门。三次发现会变成一张可以用手转动的底片。三颗星在不同时间发出的光，能不能落在同一个截面里？

**[世界校样](docs/architecture/axiom.md)**　点「沙盒 → 开端 → 世界校样」。三颗恒星沿八字轨道飞行。如果改变引力，它们还会留在那道圆里吗？试着找出一次越界，把初值寄给朋友。也可以点「我来出题」，改写条件，让朋友给你寄回一个反例。

**合唱时钟**　从房间星图进入第十九间，点右上角「时钟」。敲下去的回声会绕圈回来，试着让两个刻度都亮在金色星标上。第二十间多了两块踏板。先在原地合奏，等星门过去后点「倒回首拍」，把敲钟的任务留给过去的自己。

**四维拓印**　从房间入口打开「四维拓印」。拖晶体换视角，拨 XW 改变它在第四维里的朝向。第一题中间一刀看似已经吻合，试着看另外两刀。你还可以刻下三道截面寄给别人，题卡只需 97 字节。[出题与解题](docs/architecture/facets.md)

[接收三道截面，重建一枚正十六胞体](https://deepshawn.github.io/project-infinity/#w=4oieQwH-5UL5VlYBQ0FTVFABAdWbgKGlfrCKj5GQkLCMf4Vya4OBoWppioR7uLjHx8XFrq6ioqGhra2yspWVkZGUlIuLkZGX2YV2dYh_sY-FjoaAsHNvUm15f12iilt0fg) · [截面的数学](docs/research/facets.md)

**指星入海**　拖动首页中央的星图，双指捏合或旋转，把带光圈的星点转到眼前。轻触星点，等落点出现，再按「出发」。航行中轻触画面就能接管镜头。短途旅行保留原来的探索进度，喜欢这个世界可以在「地点」里收藏。详见[星图与航线](docs/architecture/prism.md)。

**[去玄舟丙寻找一身两祖](https://deepshawn.github.io/project-infinity/#w=4oieVwHcHPEtiQExAUFERFKCAQYAAAGAgAgBBlkBagEBAgAB94Iz8TUR6T-TdRxwokuWPwlk7y3b4OM_AAYBAdAICQAXAQnwP5N44XqnEUUJKAhYMS4UEOLjvwgQECscZ3m7Euk_AAAAQOF6lD8)**。可以在任意有动物的地方玩。等草木和兽群出现，点一只动物，选「追溯家谱」。从右边的今天往左拖，先看到两条线分开，再找第一次回到同一个编号的那一世。按「标记重逢」，再按「走进祖形」。[家谱的计算方法](docs/architecture/kin.md)。

第一次玩，推荐点主页左上角的 **落星信差**。希安向你要一粒火种。进入「撞出月亮」等行星相撞，收下星火。每一层滤膜让能量减为十分之一。降落后按住投递，试着给城市留下一处旧址，同时保住八成房屋。切换历史，去看看哪栋房子消失了。

拓好的城印有三层。用左拇指走路、右拇指环视，轻点底部圆盘可以把第四维转到手边。送到出口才能拿到回信章。图纸可以再编辑、试玩和寄给别人。任务占用独立的本机信件槽。

| 入口 | 第一次可以试什么 |
| --- | --- |
| 探索 | 双指张开，沿右侧尺度尺下潜。点金色路标找法则之核。落地后左手走、右手看，靠近晶体可继续进入微观。 |
| 沙盒 | 选「三体之舞」，拖动时间杆，倒回某一刻再投进一个天体。试试[「黑洞之宴」](docs/research/photon.md)[「星系相撞」](docs/research/flare.md)「环面宇宙」和自己的律文。 |
| 谜题 | 从第一间房出发。穿门、改变重力方向、离开当前三维切面，或者让过去的自己留下来压住踏板。 |
| 创作 | 打开「图册」选「纸背」。中间一整排都是墙。试着改变 W 找另一面。也可以从「空白」开始画。 |

- **两生街**　找一颗有人居住的行星。打开「年」，选聚落和「去那里」。点石碑或行人，沿「城史」找一个转折。按住征兆，等它落下。重算完成后用「换历史」对照同年的两条街。城镇中心按地区人口、知识和事件生成，行人是人口样本。
- **拓印**　点建筑，选择「拓成谜题」。三张图分别取材于始居、眼前、另一段历史或后续年代。切换 W−、W0、W+ 继续改画。编译时检查入口、出口与门的配对，通关需要亲自走到出口。
- **画房间**　选笔再点格子，拖动可以连画，撤销按整笔算。同色的门放两扇，再点转向。用眼睛看起点视野，用「试玩」进入真实房间。点标题改名。本机有三册，来信和拓印先放在临时图纸里。
- **来信**　主页左上角可以打开 `.infinity` 文件或粘贴分享码。收来的沙盒单独保留最近一份。分享码可以放在浏览器地址的 `#w=` 后。完整时间线请用文件传递，长链接可能被聊天软件截断。
- **设备**　主页右上角可调画质、音量、灵敏度和运动感应。画质依次是省电、标准、精致、极限，还可以选自动。传感器可选，拒绝权限后用屏幕操作。首次在线加载并缓存成功后可尝试离线重开。系统清理网站数据也会清除本地进度，重要作品请另存。

## 只寄出尽头，藏起走法

在「谜题」打开 **折光工坊**。三条横尺分别调整三座长廊的长度。点两扇门可以把它们接起来，多出来的两端会自动接好。观察门后的房间和每圈的倍率。试试「换一路」，看看同样三条长廊能量出几个不同的尽头。

点「试走」，接线会还原成三个各自循环的房间。打开量尺，把六扇门两两连好。每过一道门，尺子都按门宽的比例变长或变短。测到你的目标后留印，再向前走进光心。返回工坊点「寄出」，可以导出文件、复制题码或分享链接。

[直接解一封三重廊题笺](https://deepshawn.github.io/project-infinity/#w=4oieQwExXjHEDQ0BV0VGVAcBBQcKzvh6) · [数学和验证](docs/research/loom.md) · [存档、分享与复测](docs/architecture/loom.md)

## 从两段历史借来同一次日食

「谜题 → 三城同刻」的三座城在同一颗星球上。一架星仪已经拆了。可以先点「去苏玛」看看城里的广场，再退回镜前，给九千多年前的另一座城留下一本书。

点三面镜子，分别选择原史或留书后的历史。拖动曲线或用 ±1 秒按键，寻找左右两侧日面一进一出、中间完全被月影吞没的那一刻。两侧遮光率相差最多 2.5 个百分点时，按「拍下同刻」。换了设备也可以用旅程行囊带上底片。

[观测点的选择](docs/research/umbra.md) · [星历、广场和底片](docs/architecture/umbra.md)

## 在潮汐里收集落日

在「谜题」打开 **潮汐信标**。先拖动潮线选出发时刻，用左右按钮微调。潮退时步行去镜滩取镜，涨潮后乘船穿桥，再带着灯芯绕外海返航。水太浅会搁浅，太高会撞桥。遇险可以倒行 5 分钟，看看哪一段出了问题。点「图例」查看通行条件。

当落日正好照入镜片，点亮塔上的信标。选择「登陆原址 · 探索」，走近刚才的塔，改变时间或向外缩到整颗行星。海面由这一刻的恒星与卫星位置计算。技术实验室「日月与潮线」可独立复算水位。三段航行记录也能放入旅程行囊。

[潮汐模型](docs/research/tide.md) · [画面、航线和复验方法](docs/architecture/tide.md)

**更新和离线**　首次连网后打开「设置 → 离线与更新」。等到显示「离线副本已备好」再断网。少了文件可以连网点「修复副本」。新版本下载完毕时，首页会提示。先关闭其他游戏和实验室标签页，再点「保存并重开」。旧版入口还没有这个按钮时，可在联网后等候下载完成，关闭全部游戏标签页再打开。清除浏览数据前，先到「来信 → 旅程行囊」导出进度。[更新实验和限制](docs/research/offline.md)

## 用一把尺量到无穷

打开「谜题」的第十七间 **量到无穷**。点量尺，先看甲站，再换到反向的乙站。拨动圈数，看看光沿同一条回廊向两端走时，每多一圈会增加多少米。每站留下一印，回到房间向前走进光心。

第十八间 **换尺** 需要把两间房连成一条回路。四个按钮写着门名和门宽。点两扇门可以缝合，连点同一扇门可拆开。只在测到十六米时留印。也可以在中途暂停，选「房间接力」把半条路交给别人。

旧房间和图纸试走也能用随身尺。量尺打开时时间暂停，拖动准星可以测门后的一堵墙或一件真正挡住去路的物体。亮色段来自实测，淡色段是在几何关系保持不变时的推算。

[测量原理、关卡和限制](docs/architecture/ruler.md) · [验证方法](docs/research/ruler.md)

## 收到一颗星的三个过去

打开「渡星」上方的 **光邮**。在慢介质里，冰星可以追过自己的信。试着放慢信号，让后发的乙比甲早到至少 10 拍。点「发信」，听两声钟响，看看先后次序。再试「同刻」和「三影」。

- 金色菱形是收信站。彩环从各次发信的波面切出，向外传播。白环只在冰星轨迹有记录时出现。
- 收发图上，横坐标是发信时刻，纵坐标是收信时刻。上下拖动图中的水平线。每个交点都指向一个过去的像。特别矮的画面可以用下方时钟。
- 送完信，点甲、乙、丙任一封回执，可以精确跳到它的接收时刻。也可以点星图上的像或下方编号，进入那一拍的沙盒。保留修改请导出文件。返回邮局再点「合焦」，回到几封信平均到达的时刻。
- 如果想给自己的宇宙发信，先在渡星中规划航路，然后打开「光邮」选「自选」。中断试飞进入邮局时，已有航路会保留，收信站使用按相同参数推算到终点的完整轨迹。

[传播、成像和存档边界](docs/architecture/postlight.md) · [实验与关卡参数](docs/research/postlight.md)

## 把两颗星的相遇做成谜题

1. 在首页打开「渡星」。冰星从蓝线出发，经过双环进入另一个宇宙。把下方的刻度向右调，让位置差和速度差都在右侧容限之内，再点「发射冰星」。点「助航」可获取方向提示。
2. 在「双星潮」调节飞出速度，在「第四轴」朝 W 方向转弯。双指捏合看近处，旋转双指改变 W 投影，点 W 可隐藏这一分量。光看三维位置容易错过彼此，点左上角的列表可查实际偏差。
3. 飞行时可暂停、慢放，拖动回看。点「临时沙盒」从当前一拍继续模拟。要保留改动，点右上角列表，选「存取」里的「存成文件」。
4. 「出题」会用你亲自试飞的终点作为目标。点「复制航图」或「导出」，对方从首页的来信打开。列表里的「航图册」可再取出最近四张不同的自制航图。[航图原理](docs/architecture/harbor.md)

## 把走到一半的房间交给朋友

1. 在「谜题」点第十间「平行线」，走几步，点右下角沙漏，点亮「留下这条线」，把时间拨回一半，选「从此刻重活」。也可以直接在第一间尝试接力。
2. 暂停，点「房间接力」。拖动刻度或用左右两端的减号、加号逐拍调整。时间尺上的竖线表示一次倒流，蓝色标出四维转向。点「导出」保存 `infinity-relay.infinity`。
3. 收件人在首页打开来信，选择这个文件。用「到终点」核对原记录，或选一拍「从这里接手」。接手后点「继续」走自己的路线，可再次寄出。独立尝试不会解锁本机的谜题。

记录只包括这一段游戏的操作和房间来源，自制房间会带上图纸。不包含声音、传感器原始数据或个人旅程。可携带至多十分钟模拟输入，转向密集或反复改律时也可能提前达到记录上限。详见[重演规则](docs/architecture/relay.md)。

## 换设备继续玩

1. 在首页点左上角的来信图标，选「旅程行囊」，核对天体、时刻、图纸和信差进度。点「导出行囊文件」，在系统保存界面确认。行囊会包含你写的律文、坐标名和图纸，只交给你信任的人。
2. 在另一台设备打开来信，选「打开 .infinity 文件」。预览后可以退出，点「进入这份旅程」才会启用独立副本。沙盒会暂停在保存的时刻。
3. 主页副标题「旅程副本」表示正在玩导入的世界。回到「旅程行囊」可再次导出或切回本机。同一设备只保留一份副本，再换入前先导出上次的修改。

在「旅程行囊」或预览页点「星印」。寄出和收到时的星图应该一样，图下的四组字符也可以用来核对。点一项可以看它自己的星图。点「看当前」对照本机正在玩的旅程，再点「看文件」翻回去。差异清单逐项比较实际内容，游玩时长与设备偏好不参与。星印无法证明文件的来源。[核对范围与格式](docs/research/postmark.md)。

GitHub 的 Android 调试包按构建使用不同应用标识，原来的调试包可保留。各自的存档目录彼此独立。想继续刚才的进度，先导出行囊，进入新包后导入，确认世界和星印无误再移除旧包。正式发行与本地调试的应用标识保持不变。

[打开来信](docs/research/intake.md)时，游戏只读取你选择的文件。云盘可能需要先下载。导入上限为 64 MiB，个别格式更小。读取时显示已读量，知道总量时还有进度条。关闭或返回会取消接收。系统仍在等待云盘时，可能需要稍等才能再选。中途失败时请保留原文件，待同步完成后重新选择。

文件不带设备设置、临时试玩的图纸、收到的沙盒和来信。若预览中出现「续行」，可在另一台设备选「继续上次的房间」。重演至相同时刻并核对状态后才能接手。含续行的行囊需要 0.4.0 或更新版本，含航图册的行囊需要 0.5.0 或更新版本。含潮印的行囊至少需要 0.18.0，含手绘礁石的行囊至少需要 0.19.0，含双界发射记录的行囊至少需要 0.20.0。归光钟校准记录从 0.22.0 起可读，含听阵记录的行囊需要 0.24.0 或更新版本。含逆潮方位或双灯记录的行囊需要 0.25.0 或更新版本。含第七星记录的行囊需要 0.26.0 或更新版本。含暗星天平记录的行囊需要 0.27.0 或更新版本。含万象星盘回环的行囊需要 0.28.0 或更新版本。含干涉记录的行囊需要 0.29.0 或更新版本。含断星创作的行囊需要 0.30.0 或更新版本。含引力渡口记录的行囊需要 0.31.0 或更新版本。含先到的我记录的行囊需要 0.32.0 或更新版本。详见[文件格式与边界](docs/architecture/journey.md)。

## 刚刚降落时

[走到玄舟丙的岔路口](https://deepshawn.github.io/project-infinity/#w=4oieVwHcHPEtiQExAUFERFKCAQYAAAGAgAgBBlkBagEBAgAB94Iz8TUR6T-TdRxwokuWPwlk7y3b4OM_AAYBAdAICQAXAQnwP5N44XqnEUUJKAhYMS4UEOLjvwgQECscZ3m7Euk_AAAAQOF6lD8)。想看一座城怎样长大，点「往弥朗」，落地后再点「城史」。想去引力房间，点金色菱形，等镜头转过来后触碰圆环。菱形上的小箭头告诉你该往哪边转，细线连着被界面遮住的目标。[地表路标的测试方法](docs/research/bearing.md)

从地址直达一颗星球，地表先由粗到细覆盖，脚下的物种和地块在本机算出。试试在[实验室](https://deepshawn.github.io/project-infinity/lab.html)运行「地平线」。两条曲线在相同请求上限下追踪最深的地形层。[测量方法](docs/research/horizon.md)解释了为什么请求轮数不能直接折算为帧率。

## 网速慢时

[启动时的内圈与外圈](https://deepshawn.github.io/project-infinity/wiki.html#offline)分别显示接收和逐段校验的进度。内圈先走、外圈稍后追上都正常。首屏完成后进设置，确认「离线副本已备好」再断网。开发者可[独立提取并核对引擎](docs/benchmark/stow-0.53.0/README.md)。

首次下载引擎断线时，先别刷新。网页会自动再试一次。看到「续传」就会从上一个亮起的格子继续，服务器不支持时会从头读取。已安装的引擎损坏时，请联网再点「再试一次」。通过完整性校验后，修复的副本可以断网重开。详见[断线恢复实验](docs/research/landfall.md)。

网页先显示首页需要的字。其余中文轮廓下载完成之前，内置点阵可以直接显示关卡和提示。断网前建议在「设置 → 离线与更新」里核对副本，确认所有文件都在。详见[两份字库](docs/research/lettering.md)。

## 在本机运行

使用 `rustup` 读取 [rust-toolchain.toml](rust-toolchain.toml) 锁定的编译器。Web 构建需要 Node.js 22.15+（建议使用 24，构建时使用 Node 的 Zstandard 压缩器）和 npm。下列命令用于 x86-64 Linux，在仓库根目录开始。工具脚本会下载并校验 wasm-bindgen 与 Binaryen。其他主机可自行提供对应版本的 `WASM_BINDGEN` 和 `WASM_OPT` 可执行路径。

```bash
mkdir -p target
tools/setup-web.sh > target/web.env
set -a
source target/web.env
set +a
tools/build-web.sh
cd platforms/web
npm ci --no-audit --no-fund
npm run build
node serve.mjs 4173 /project-infinity/
```

在生成 Wasm 绑定并安装依赖后，运行 `npm run check` 可单独检查前端、测试和[正式站断网路线](platforms/web/live.mjs)。`npm run build` 会先执行这一步。Playwright 传给页面的函数在浏览器里执行，引用外部变量时要显式传参。

浏览器打开 [本机游戏](http://localhost:4173/project-infinity/) 或 [技术实验室](http://localhost:4173/project-infinity/lab.html)。实验室可以核对数学、物理、碰撞、时间分支、程序化生成、城镇与存档，再分别做 CPU 基准和 GPU 读回。直接双击 HTML 无法提供浏览器所需的 Wasm、Worker 与离线缓存环境。

部署只上传 `platforms/web/dist/` 的内容。资源使用相对路径，正常游戏无需特殊响应头、后端、账号或外部 API。首次部署需在 [Settings → Pages](https://github.com/DeepShawn/project-infinity/settings/pages) 将 Source 设为 **GitHub Actions**，随后从默认分支运行 [构建与测试](https://github.com/DeepShawn/project-infinity/actions/workflows/ci.yml)。以「发布并核验 GitHub Pages」步骤给出的实际网址和核验结果为准。

### 原生桌面

Linux 需要系统图形驱动、窗口、ALSA 等开发依赖，Ubuntu 安装项见 [原生工作流](.github/workflows/native.yml)。Windows 使用 x64 MSVC 工具链和 Windows SDK。macOS 使用 Xcode 命令行工具。

```bash
cargo run --locked --release -p inf-native
cargo run --locked --release -p inf-native -- --selftest --out target/proof
cargo run --locked --release -p inf-native -- --window 12 --out target/proof/window
```

Windows 的可执行文件在 `target/release/infinity.exe`。可将一个分享码、完整地址或 `.infinity` 文件路径作为第一个参数。可选 `INFINITY_DATA` 指定存档目录，`INFINITY_GPU` 指定支持的 dx12、vulkan、metal 或 gl。

### 手机原生

[构建与签名](docs/architecture/release.md) 列出 Android Gradle、NDK、iOS XcodeGen、模拟器、设备归档和可选 Secrets。缺少发行凭据时，Android Release 包和 iOS 设备归档都会标注待签名。iOS 的 xcarchive 无法直接安装。

## 回归与开发

```bash
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p inf-web -p inf-worklet --target wasm32-unknown-unknown -- -D warnings
python3 -m unittest discover -s tests -v
cargo run --locked --quiet -p inf-game --example sling | python3 benchmarks/sling.py
python3 benchmarks/measure.py --passes 5
python3 benchmarks/phase_sea.py | diff -u tests/phase-sea.csv -
python3 benchmarks/reef.py | diff -u tests/reef.csv -
cargo run --locked --release -p inf-game --example reef
cd platforms/web
npx playwright install --with-deps chromium webkit
CI=1 xvfb-run -a -s "-screen 0 1280x1100x24" npx playwright test
CI=1 BROWSER=webkit npx playwright test
```

浏览器回归会自行启动 4173 端口的子路径服务器，运行前关闭占用该端口的手动预览。先完成正式 Web 构建。跨端模拟摘要在 [tests/golden.txt](tests/golden.txt)。修改游戏中文文本时应重建并实看两个字库。

- [引擎总览](docs/architecture/overview.md) 与 [确定性和数据边界](docs/architecture/determinism.md)
- [阶段零可行性](docs/research/phase-0-feasibility.md)、[十二项玩法研究](docs/research/chronicle.md)、[图纸实验](docs/research/chamber-workshop.md) 与 [落星信差](docs/research/courier.md)
- [贡献与验证约定](AGENTS.md) 与 [字体许可](assets/fonts/OFL.txt)
