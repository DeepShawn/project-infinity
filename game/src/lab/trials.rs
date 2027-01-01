use super::{Notes, Report, Trial, brief};
use crate::{bot::Bot, chamber::{Chamber, DT}, levels::{build, stage}, sandbox::{World as Table, book::BOOK, realm::Finger, scenes::{Recipe, find}}};
use inf_core::{codec::Codec, jobs::Jobs, noise, save::{Kind as Saved, Save}, *};
use inf_life::{fauna::{self, Genome, Role}, folk::{self, Fate, Gifts, History, STEP, STEPS, Sign}};
use inf_dimension::{Hyperplane, Kind, Polytope, Section, maze::Maze};
use inf_physics::{cosmos::{Body, BodyKind, C0, Cmd, Collide, Cosmos, Event, G0, Input}, force::Force, orbit, rigid::{self, Arena, Rigid, Shape, Solid}, swarm::{Rules as Bonds, Swarm}};
use inf_spacetime::{Gate, GateNet, Multiverse, Timeline, World};
use inf_universe::{atom::{Orbital, line}, galaxy::Galaxy, planet::{Air, Climate, GRID, Land, TileId}, rules::Rules, system::System, web::grow};

const SHAPES: &str = "数与形";
const PULL: &str = "引力";
const SPACE: &str = "空间";
const TIME: &str = "时间";
const WORLDS: &str = "世界";
const WORDS: &str = "律文与存档";

pub const TRIALS: &[Trial] = &[
    Trial { id: "bits", group: SHAPES, name: "逐位一致的数学", about: "六万次正弦、对数、乘方。每台设备都必须得到同样的每一位，否则倒流和分享都无从谈起。", run: bits },
    Trial { id: "turns", group: SHAPES, name: "四维旋转", about: "四维空间里有六个旋转平面，可以同时朝两个互不相干的方向转。连转四万次，空间不能走样。", run: turns },
    Trial { id: "seal", group: SHAPES, name: "四维翻印", about: "转动九十度，起点和终点都安全。金珠会先在哪个角度擦到白楔？", run: seal::trial },
    Trial { id: "slice", group: SHAPES, name: "超立方体的切片", about: "用三维空间去切边长为 2 的超立方体。所有切片的体积加起来，必须正好是 16。", run: slice },
    Trial { id: "cells", group: SHAPES, name: "六种正多胞体", about: "四维里只有六种完美的形状。数它们的顶点和棱，再用切片量出超体积，与公式比较。", run: cells },
    Trial { id: "facets", group: SHAPES, name: "四维拓印", about: "同一块超立方体转向两侧，中层完全一样。用另外两刀分辨方向，再从四封印模来信逐格求解。", run: facets::trial },
    Trial { id: "braid", group: SHAPES, name: "星路 · 同一刻", about: "用十种三体开局留下三束不同时的信号，转动切面让它们同时出现。逐个求出一张底片与三条星轨的全部交点。", run: braid::trial },
    Trial { id: "maze", group: SHAPES, name: "四维迷宫", about: "三维里走不通、四维里走得通：四十座迷宫，每一座都验证两遍。", run: maze },
    Trial { id: "parallax", group: PULL, name: "失传的星仪", about: "同一颗邻星，在南城从不升起。在北城拍下两张底片，能测出多远？", run: parallax::trial },
    Trial { id: "righting", group: PULL, name: "无火转身", about: "从配重的位置反算角动量。船头已经转过，为什么整个机构仍然没有净角动量？", run: righting::trial },
    Trial { id: "caustic", group: PULL, name: "一星五影", about: "让光源跨过双星焦散。用引力造成的光程差，把同一艘船不同时刻的三次闪光拍进一张底片。", run: caustic::trial },
    Trial { id: "narrows", group: PULL, name: "引力渡口", about: "在同一张零速曲线上调转五度。测量双星间的开口与穿越时刻，核对同一能量下两条轨道的不同结局。", run: narrows::trial },
    Trial { id: "kepler", group: PULL, name: "开普勒轨道", about: "一颗很扁的行星绕三百圈。能量不能漏，位置要与四百年前的公式对得上。", run: kepler },
    Trial { id: "rain", group: PULL, name: "星雨容差", about: "甲乙各抵达 45 次，为什么只有 9 对双中？逐对核对相同初速，再看半格与整格的差别。", run: rain::trial },
    Trial { id: "bezel", group: PULL, name: "归光钟", about: "在五倍视界半径处向两侧发射光脉冲，追上公转的接收台。晚发四分之一刻，两束光仍会命中，时钟还能对上吗？", run: bezel::trial },
    Trial { id: "photon", group: PULL, name: "光子环", about: "两束相差不到万分之一度的光，一束落进视界，另一束绕过两圈去往无穷远。用相机到黑洞的距离计算分界角。", run: photon::trial },
    Trial { id: "sling", group: PULL, name: "一箭双界", about: "同一初速，在两份三星历史里飞向不同的门。把初速前后左右各挪一格，还能同时抵达吗？", run: sling::trial },
    Trial { id: "reef", group: PULL, name: "绘海", about: "画一段礁石，在新的海岸上寻找两座灯塔，寄一道只有唯一解的题。对方能复算并寄回答案吗？", run: reef::trial },
    Trial { id: "ripple", group: PULL, name: "相位海", about: "同一座海岸，两个信号源。改变它们的相位，穿过一对门，在一座灯塔平息波动，在另一座让波动变强。", run: ripple::trial },
    Trial { id: "axiom", group: PULL, name: "世界校样", about: "七档引力与七档初速，从同一条八字轨道推演 49 年样本。实测哪些能推翻猜想，再用一封回信独立复算。", run: axiom::trial },
    Trial { id: "eight", group: PULL, name: "三体「8」字", about: "三颗同样重的星追着彼此走一个 8 字。走完一圈，要回到出发的地方。", run: eight },
    Trial { id: "mercury", group: PULL, name: "水星近日点", about: "把光放慢五十倍，椭圆自己会转起来。转多快，爱因斯坦算过。", run: mercury },
    Trial { id: "closed", group: PULL, name: "会闭合的轨道", about: "引力随距离变化的方式有无数种，只有平方反比和弹簧能让轨道首尾相接。", run: closed },
    Trial { id: "tree", group: PULL, name: "树与逐对求和", about: "一千两百颗星，两两相加要一百四十万次。用树只要一小部分，误差必须小于百分之一。", run: tree },
    Trial { id: "crash", group: PULL, name: "碰撞守恒", about: "两颗行星迎面相撞，碎成许多块。质量和动量一点也不能少。", run: crash },
    Trial { id: "tide", group: PULL, name: "日月与潮线", about: "在岫舟丙的镜滩等十个小时，分开计算每个天体的贡献。看潮水何时越过滩头，逐分钟试走三段水路。", run: tide::trial },
    Trial { id: "dayfall", group: PULL, name: "月影入城", about: "走到三座城的街上，同一秒能看见多少太阳？看看忽略站位会差多少。", run: dayfall::trial },
    Trial { id: "umbra", group: PULL, name: "三城同刻", about: "在同一颗星球推演两种历史，比较星仪的位置。逐秒寻找两地日面遮光率相等的时刻，用积分复核。", run: umbra::trial },
    Trial { id: "gates", group: SPACE, name: "穿门再穿回来", about: "三千扇大小不一、朝向任意的门。走过去再走回来，必须站在原处；也不能把人变成镜像。", run: gates },
    Trial { id: "fall", group: SPACE, name: "永远下落", about: "地上一扇门，天上一扇门，连在一起。小球落了十秒还没落地，速度正好是 g 乘以十秒。", run: fall },
    Trial { id: "stack", group: SPACE, name: "四维积木", about: "五块超立方体叠在四维的地面上，五秒后还要立着；墙在我们这一层挡得住球，隔壁那一层挡不住。", run: stack },
    Trial { id: "twins", group: SPACE, name: "双生星港", about: "封住去程的两个星港，遍历所有三角回程。哪一条能令球面上的指北针归零？", run: twins::trial },
    Trial { id: "detour", group: SPACE, name: "断星来信", about: "一颗星熄灭后，六步复通一封星信。检验两条罗盘相同、光强相反的回信。", run: detour::trial },
    Trial { id: "spin", group: SPACE, name: "再转一圈", about: "比较一圈和两圈的旋量。在参照臂上加相位，看同路与双生的金灯如何交替明暗。", run: spin::trial },
    Trial { id: "armillary", group: SPACE, name: "万象星盘", about: "走过四维球面上的两条三角航线。交换两圈的顺序，测量指针方向与北方的夹角。", run: armillary::trial },
    Trial { id: "dark-star", group: SPACE, name: "暗星天平", about: "从三颗星的弯曲轨道称出暗星。把一颗亮星推向第四维，比较两条镜像历史。", run: dark_star::trial },
    Trial { id: "meridian", group: SPACE, name: "第七星", about: "借两座远方观测台排除近星。再移动相机，比较同排与对角线补拍的误差，重测另一颗星。", run: meridian::trial },
    Trial { id: "undertow", group: SPACE, name: "逆潮", about: "倒放两只水听器的录音。跨海峡找灯塔，再试着消去更响的一声。最后一名会升到第一名吗？", run: undertow::trial },
    Trial { id: "sonar", group: SPACE, name: "听见第四维", about: "在普通空间安放两只听筒。给一扇门的出口转向，能听出八十一个四维位置的差别吗？", run: sonar::trial },
    Trial { id: "aural", group: SPACE, name: "叩门", about: "在换尺的测站拍手，聆听从背后回来的声音。拆开回廊再缝合，对照两种尺度下的到达时间。", run: aural::trial },
    Trial { id: "ruler", group: SPACE, name: "量到无穷", about: "向同一回廊的两端各量一次。改接两间房，检验为什么一间长八米、一间长十四米，却能组成只有十六米的无限回廊。", run: ruler::trial },
    Trial { id: "foldway", group: SPACE, name: "折返增重", about: "手还在城门这边，方印已经到了另一座城。逐拍比较实际质量和按人的身长推算的质量。", run: foldway::trial },
    Trial { id: "flutter", group: TIME, name: "引力蝴蝶", about: "向外推两颗星，让第三颗星的两条未来相隔一个直径。只差万分之一，结论会变吗？", run: flutter::trial },
    Trial { id: "inkwalk", group: SPACE, name: "画中迷城", about: "把两幅样字变成两层街道。金笔的两岸被截断了，沿第四个方向换到青笔再走回来。", run: inkwalk::trial },
    Trial { id: "duet", group: TIME, name: "画中寄影", about: "送出真实脚步，再读回白点的走法。在第一束光处接手，原地多等两拍，再去接最后一束光。看看两种走法何时只隔着一张纸。", run: duet::trial },
    Trial { id: "inkshadow", group: TIME, name: "画中追影", about: "在原路上多走一次折返。错过第一束光后，回到最后能赶上的一拍。两个人接光时，平面距离为零，隔着一层纸。", run: inkshadow::trial },
    Trial { id: "airmail", group: TIME, name: "寄画接笔", about: "从第一封画信里找回金色的样字，添上青笔再寄回。看两种颜色如何同格相碰，各自回到原画。", run: airmail::trial },
    Trial { id: "windpost", group: TIME, name: "风写回信", about: "把样字吹进奇恒。第 240 拍送错门，先逆转这次失误，再从正确的门回来，墨点连方向也能还原吗？", run: windpost::trial },
    Trial { id: "fix", group: TIME, name: "一信两城", about: "一束短讯，四座钟，两个发信地点。多听一座钟就能排除另一座城吗？", run: fix::trial },
    Trial { id: "library", group: TIME, name: "星光藏书", about: "两封信都读懂了，星仪还是消失了。把第二封留到下一次失传后再送到。", run: library::trial },
    Trial { id: "returning", group: TIME, name: "先到的我", about: "同一颗球从同一起点出发。让年长的自己撞开眼前的路，比进门更早抵达终点。", run: returning::trial },
    Trial { id: "rewind", group: TIME, name: "倒流", about: "让三体世界走三千步，途中不断有人插手。然后随便回到其中两百个时刻，每一位都要和当时一样。", run: rewind },
    Trial { id: "fork", group: TIME, name: "分岔", about: "在过去改动一件事。新的历史要不一样，旧的历史一位也不能动。", run: fork },
    Trial { id: "revise", group: TIME, name: "改律即改史", about: "把律文里的一个数改掉，让同样的手指再活一遍；改回来，必须回到原来的那段历史。", run: revise },
    Trial { id: "ferry", group: TIME, name: "渡星 · 镜像航路", about: "同一拍穿越到另一条历史，分别向正负 W 转动相同角度。量一量三维位置完全重合的两颗冰星究竟相隔多远。", run: ferry::trial },
    Trial { id: "postlight", group: TIME, name: "光邮 · 同刻三影", about: "将收信站沿 W 移动半个天文单位。先追踪每封信的传播，再从同一收信时刻往回看，找出一颗冰星的三个过去。", run: postlight::trial },
    Trial { id: "lesson", group: TIME, name: "分步练习", about: "把「平行线」的每个动作画在两只钟上。回到同一拍，一次留下分支，另一次只留下回声。", run: lesson::trial },
    Trial { id: "relay", group: TIME, name: "一室双钟", about: "踏进平行空间，退到它诞生之前。逐拍重演同一段操作，在第 49 拍反向走，核对两条路线的终点。", run: relay::trial },
    Trial { id: "chime", group: TIME, name: "双生钟楼", about: "同样三次敲击，第一次独自合奏，第二次把钟交给过去的自己。对照每一拍的回声、踏板和门锁。", run: chime::trial },
    Trial { id: "bots", group: TIME, name: "机器人解谜", about: "不带答案地解开四间房：折叠空间、四维钥匙、与过去的自己合作、向未来借东西。", run: bots },
    Trial { id: "systems", group: WORLDS, name: "从种子到恒星系", about: "两百个恒星系，只从种子长出来。同一个种子，永远是同一片天空。", run: systems },
    Trial { id: "land", group: WORLDS, name: "从行星到脚下", about: "同一片地面，从一千公里到一米逐层长出细节。相邻的地块之间不能有缝。", run: land },
    Trial { id: "horizon", group: WORLDS, name: "地平线", about: "相同的镜头、地形和十六个请求位。从空缓存降落，跟随四分树，看两种次序需要多少轮才露出地表。", run: horizon::trial },
    Trial { id: "bodies", group: WORLDS, name: "由重量长成的身体", about: "同一个祖先，放到轻重不同的世界里演化。没有人告诉它们答案，但越重的世界，腿必须越粗。", run: bodies },
    Trial { id: "infall", group: WORLDS, name: "星河溯源", about: "围住星团，追踪 12 束汇入的物质和 12 束离开的物质。两边恰好都过了六束的时刻存在吗？", run: infall::trial },
    Trial { id: "prism", group: WORLDS, name: "指星入海", about: "还原一次轻触，沿镜头射线找到星系团。穿过六种尺度，落地再从地址核对同一颗星球。", run: prism::trial },
    Trial { id: "kin", group: WORLDS, name: "一身两祖", about: "重演 44 世竞争，逐个核对每一对身体参数的来源。共同的祖形在当世赢过吗？", run: kin::trial },
    Trial { id: "annals", group: WORLDS, name: "一万两千年", about: "一颗星球上的人从第一堆火活到最后。给他们一个征兆，之前的历史一位也不能动，之后的要重新发生。", run: annals },
    Trial { id: "streets", group: WORLDS, name: "两生街", about: "同一条街，落星改变了其中一段历史。回到前一个十年，建筑要分毫不差。再让行人倒行，脚步必须原路返回。", run: streets },
    Trial { id: "courier", group: WORLDS, name: "落星信差", about: "让两颗行星相撞。把同一粒星火用不同的滤膜送到希安，数清街道上的旧址，去另一页历史回信。", run: courier::trial },
    Trial { id: "web", group: WORLDS, name: "宇宙网", about: "从几乎均匀的开端，让三维的波自己长成丝与结。", run: web },
    Trial { id: "atom", group: WORLDS, name: "氢原子", about: "电子云不是画出来的：波函数要归一，发出的光要落在实验室量到的波长上。", run: atom },
    Trial { id: "swarm", group: WORLDS, name: "原子的海", about: "六百个原子在盒子里互相推拉。能量与动量都要留在盒子里。", run: swarm },
    Trial { id: "script", group: WORDS, name: "律文虚拟机", about: "一段律文在小屏上跑生命游戏。它的记忆也是宇宙的一部分，所以也要逐位一致。", run: script },
    Trial { id: "save", group: WORDS, name: "存档", about: "写下来、读回来，一位不差；随便弄坏一个字节，都要认得出来。", run: save },
];

fn wild(r: &mut Rng, k: f64) -> M4 { Rot4::exp(Biv4::from_arr(core::array::from_fn(|_| r.range(-k, k)))).mat() }
fn thin<T: Copy>(v: &[T], n: usize) -> Vec<T> { let k = v.len().div_ceil(n).max(1); v.iter().step_by(k).copied().collect() }

// ---- shapes ---------------------------------------------------------------------------------------

fn bits() -> Report {
    let (mut n, mut r) = (Notes::new(), Rng::new(1));
    let (mut a, mut b) = (0.0f64, 0.0f64);
    for _ in 0..60_000 {
        let (x, y) = (r.range(-40.0, 40.0), r.range(1e-6, 1e6));
        let (s, c) = m::sincos(x);
        a = a.max((s * s + c * c - 1.0).abs());
        b = b.max((m::exp(m::ln(y)) / y - 1.0).abs());
        n.h.f64s(&[s, c, m::tan(x), m::atan2(s, c), m::exp(x * 0.1), m::ln(y), m::log10(y), m::pow(y, 0.37), m::cbrt(y), m::acos(s), m::tanh(x * 0.05), y.sqrt()]);
        n.h.f64(noise::fbm3(5, v3(x, y * 1e-4, c), 3, 0.5));
    }
    n.fact("算了", "78 万个数").below("sin² + cos² 与 1 相差", a, 4e-16).below("先取对数再取指数，相差", b, 4e-15);
    n.done()
}
fn turns() -> Report {
    let (mut n, mut r) = (Notes::new(), Rng::new(2));
    let mut q = Rot4::ID;
    for _ in 0..40_000 { q = Rot4::exp(Biv4::from_arr(core::array::from_fn(|_| r.range(-0.3, 0.3)))) * q }
    let a = q.mat();
    let e = a.t().mul_m(&a);
    let mut worst = 0.0f64;
    for i in 0..4 { for j in 0..4 { worst = worst.max((e.c[i][j] - (i == j) as u8 as f64).abs()) } }
    n.h.f64s(&a.c.iter().flat_map(|c| c.arr()).collect::<Vec<_>>());
    // Two turns at once that never fall into step: a point wanders over a torus without coming back.
    let gold = 0.5 * (1.0 + 5f64.sqrt());
    let path: Vec<V4> = (0..900).map(|i| { let t = i as f64 * 0.05; Rot4::exp(Biv4 { xy: t, zw: t * gold, ..Biv4::ZERO }).apply(v4(0.8, 0.0, 0.6, 0.0)) }).collect();
    let away = path[200..].iter().map(|p| (*p - path[0]).len()).fold(9.0, f64::min);
    let long = path.iter().map(|p| (p.len() - 1.0).abs()).fold(0.0, f64::max);
    n.below("与正交相差", worst, 1e-10).below("行列式与 1 相差", a.det() - 1.0, 1e-10).below("长度走样", long, 1e-13);
    n.must(away > 0.02).fact("双旋转最近时离起点", brief(away));
    n.plot("x", "z", true, vec![("一点在双旋转里的路", path.iter().map(|p| [p.x, p.z]).collect(), false)]);
    n.done()
}
/// Volumes of the sections of a body along a direction, and their sum.
fn cuts(frame: M4, span: f64, steps: usize, mut cut: impl FnMut(&Hyperplane, &mut Section)) -> (Vec<[f64; 2]>, f64) {
    let (mut o, mut sum) = (vec![], 0.0);
    let ds = 2.0 * span / steps as f64;
    for i in 0..steps {
        let t = -span + ds * (i as f64 + 0.5);
        let mut s = Section::default();
        cut(&Hyperplane { origin: V4::ZERO, frame }.shifted(t), &mut s);
        let v = s.volume();
        sum += v * ds;
        o.push([t, v]);
    }
    (o, sum)
}
fn slice() -> Report {
    let mut n = Notes::new();
    let h = 0.5f64.sqrt();
    let along = M4::ID;
    let edge = M4 { c: [V4::Y, V4::Z, v4(h, 0.0, 0.0, -h), v4(h, 0.0, 0.0, h)] };
    let long = M4 { c: [v4(0.5, 0.5, -0.5, -0.5), v4(0.5, -0.5, 0.5, -0.5), v4(0.5, -0.5, -0.5, 0.5), V4::splat(0.5)] };
    let mut lines = vec![];
    for (name, off, f) in [("沿棱", "沿棱切，总和与 16 相差", along), ("沿面对角线", "沿面对角线，相差", edge), ("沿体对角线", "沿最长的对角线，相差", long)] {
        let (v, sum) = cuts(f, 2.05, 820, |p, s| { s.add_box(p, V4::ZERO, V4::splat(1.0), &M4::ID); });
        n.h.f64s(&v.iter().map(|p| p[1]).collect::<Vec<_>>());
        n.below(off, sum - 16.0, 0.02);
        lines.push((name, thin(&v, 200), false));
    }
    let mut s = Section::default();
    s.add_box(&Hyperplane { origin: V4::ZERO, frame: long }, V4::ZERO, V4::splat(1.0), &M4::ID);
    let g = s.signature();
    n.must((g.faces, g.corners) == (8, 6)).fact("正中一刀", format!("{} 个面、{} 个角：正八面体", g.faces, g.corners)).below("它的体积与 32/3 相差", g.volume - 32.0 / 3.0, 1e-9);
    n.plot("切在哪里", "切片体积", false, lines);
    n.done()
}
fn cells() -> Report {
    let (mut n, mut r) = (Notes::new(), Rng::new(8));
    let mut lines = vec![];
    for (k, name, count, want) in [(Kind::Cell5, "五胞体", (5, 10, 5), 25.0 * 5f64.sqrt() / 384.0), (Kind::Cell8, "八胞体", (16, 32, 8), 1.0), (Kind::Cell16, "十六胞体", (8, 24, 16), 2.0 / 3.0),
        (Kind::Cell24, "二十四胞体", (24, 96, 24), 2.0), (Kind::Cell120, "一百二十胞体", (600, 1200, 120), 4.193_126_5), (Kind::Cell600, "六百胞体", (120, 720, 600), 3.862_712_4)] {
        let p = Polytope::new(k);
        let (v, sum) = cuts(wild(&mut r, 3.0), 1.0, if p.normals.len() > 128 { 24 } else { 100 }, |h, s| { p.section(h, &Sim4::ID, s); });
        n.h.f64s(&v.iter().map(|p| p[1]).collect::<Vec<_>>());
        let e = sum / want - 1.0;
        n.must((p.verts.len(), p.edges.len(), p.normals.len()) == count && e.abs() < 0.012);
        n.fact(name, format!("{} 顶点 {} 棱 {} 胞，超体积差 {}", p.verts.len(), p.edges.len(), p.normals.len(), brief(e.abs())));
        lines.push((name, v, false));
    }
    n.plot("切在哪里", "切片体积", false, lines);
    n.done()
}
fn maze() -> Report {
    let mut n = Notes::new();
    let (mut flat, mut open, mut steps, mut most) = (0, 0, 0, 0);
    let mut long = vec![];
    for seed in 0..40 {
        let z = Maze::generate(seed, [5, 5, 3], 0.03, true);
        flat += z.solve(z.start, z.goal, true).is_some() as u32;
        if let Some(p) = z.solve(z.start, z.goal, false) { open += 1; steps += p.len(); most = most.max(p.len()); for c in &p { n.h.u64((c[0] | c[1] << 8 | c[2] << 16) as u64); } long.push([seed as f64, p.len() as f64]) }
    }
    n.must(flat == 0 && open == 40).fact("留在三维里能走通", format!("{flat} 座")).fact("经过第四方向能走通", format!("{open} 座")).fact("平均要走", format!("{} 步，最长 {most} 步", steps / 40));
    n.plot("种子", "最短的路", false, vec![("步数", long, true)]);
    n.done()
}

// ---- gravity ----------------------------------------------------------------------------------------

fn pair(p: V4, v: V4, mass: f64) -> Cosmos {
    let mut c = Cosmos::new(1);
    c.laws.relativity = false;
    c.laws.softening = 0.0;
    c.laws.collide = Collide::Pass;
    c.add(Body::new(BodyKind::Star, 1.0, 0.0));
    c.add(Body::new(BodyKind::Rock, mass, 0.0).at(p, v));
    c
}
fn apart(c: &Cosmos) -> (V3, V3) { ((c.bodies[1].pos - c.bodies[0].pos).xyz(), (c.bodies[1].vel - c.bodies[0].vel).xyz()) }
fn kepler() -> Report {
    let mut n = Notes::new();
    let e = 0.6;
    let (p, v) = orbit::state(1.0, e, 0.3, 0.0, 0.0, 0.0, G0);
    let mut c = pair(p.ext(0.0), v.ext(0.0), 1e-12);
    let start = c.bodies[1].vel.len2() * 0.5 - G0 / c.bodies[1].pos.len();
    let (mut drift, mut worst) = (vec![], 0.0f64);
    for k in 1..=300 {
        for _ in 0..40 { c.advance(0.025, None) }
        let (r, u) = apart(&c);
        let q = (0.5 * u.len2() - G0 / r.len()) / start - 1.0;
        worst = worst.max(q.abs());
        drift.push([k as f64, q]);
    }
    let (r, _) = apart(&c);
    n.h.f64s(&[r.x, r.y, r.z]);
    n.below("能量漂移", worst, 1e-4).below("走过一千九百个天文单位后，离公式的位置", (r - p).len(), 0.2).fact("轨道", format!("偏心率 {e}，三百圈"));
    n.plot("圈", "能量误差", false, vec![("误差", drift, false)]);
    n.done()
}
fn eight() -> Report {
    let mut n = Notes::new();
    let mut c = Cosmos::new(1);
    c.laws.g = 1.0 / G0;
    c.laws.relativity = false;
    c.laws.softening = 0.0;
    c.laws.collide = Collide::Pass;
    let (a, b) = (v4(0.970_004_36, 0.0, -0.243_087_53, 0.0), v4(-0.932_407_37, 0.0, -0.864_731_46, 0.0));
    for (p, v) in [(a, b * -0.5), (a * -1.0, b * -0.5), (V4::ZERO, b)] { c.add(Body::new(BodyKind::Star, 1.0, 0.0).at(p, v)); }
    let (e0, from) = (c.energy(), c.bodies[0].pos);
    let period = 6.325_913_98;
    let mut path = [vec![], vec![], vec![]];
    for _ in 0..240 { for _ in 0..4 { c.advance(period / 960.0, None) } for (p, b) in path.iter_mut().zip(&c.bodies) { p.push([b.pos.x, b.pos.z]) } }
    let back = (c.bodies[0].pos - from).len();
    n.h.f64s(&c.bodies.iter().flat_map(|b| b.pos.arr()).collect::<Vec<_>>());
    n.below("走完一圈离起点", back, 2e-3).below("能量漂移", c.energy() / e0 - 1.0, 1e-4).below("重心走动", c.bodies.iter().fold(V4::ZERO, |s, b| s + b.pos).len(), 1e-9);
    let [x, y, z] = path;
    n.plot("x", "z", true, vec![("甲", x[..80].to_vec(), false), ("乙", y[..80].to_vec(), false), ("丙", z[..80].to_vec(), false)]);
    n.done()
}
fn mercury() -> Report {
    let mut n = Notes::new();
    let (a, e, slow) = (0.387_098, 0.205_63, 0.02);
    let (p, v) = orbit::state(a, e, 0.0, 0.0, 0.0, 0.0, G0);
    let year = m::pow(a, 1.5);
    let run = |rel: bool| {
        let mut c = pair(p.ext(0.0), v.ext(0.0), 1e-12);
        (c.laws.c, c.laws.relativity, c.max_sub) = (slow, rel, 1);
        let mut turned = vec![];
        for k in 1..=10 {
            for _ in 0..4000 { c.advance(year / 4000.0, None) }
            let (r, u) = apart(&c);
            let q = orbit::elements(r, u, G0).peri;
            turned.push([k as f64, m::atan2(-q.z, q.x) * 180.0 / m::PI]);
        }
        turned
    };
    let (with, without) = (run(true), run(false));
    let got = (with[9][1] - without[9][1]) / 10.0;
    let c = C0 * slow;
    let want = 6.0 * m::PI * G0 / (c * c * a * (1.0 - e * e)) * 180.0 / m::PI;
    n.fact("每圈转过", format!("{got:.4}°")).fact("爱因斯坦的公式", format!("{want:.4}°")).below("相差的比例", got / want - 1.0, 0.03);
    // Undo the slowing: 415 turns in a century, 3600 seconds in a degree, 2500 times less.
    n.fact("换算回真实的光速", format!("每世纪 {:.1} 角秒（天文学家量到 43.0）", got * 3600.0 * 415.2 * slow * slow));
    n.plot("圈", "近日点方向（度）", false, vec![("相对论", with, false), ("牛顿", without, false)]);
    n.done()
}
fn closed() -> Report {
    let mut n = Notes::new();
    // From nearest to farthest and back: π/√(3−n) twice, for a pull that falls as 1/rⁿ.
    let turn = |k: f64| {
        let mut c = pair(V4::X, v4(0.0, 0.0, -m::TAU * 1.03, 0.0), 1e-12);
        c.laws.force = Force::Power(k);
        let (mut angle, mut last, mut was, mut rising, mut turns) = (0.0, 0.0, 1.0, true, vec![]);
        for _ in 0..12_000 {
            c.advance(5e-4, None);
            let (r, _) = apart(&c);
            let a = m::atan2(-r.z, r.x);
            angle += wrap_angle(a - last);
            last = a;
            let d = r.len();
            if rising && d < was { rising = false } else if !rising && d > was { rising = true; turns.push(angle) }
            was = d;
        }
        if turns.len() < 2 { f64::NAN } else { (turns[turns.len() - 1] - turns[0]) / (turns.len() - 1) as f64 * 180.0 / m::PI }
    };
    let (mut dots, mut worst) = (vec![], 0.0f64);
    for i in 0..9 {
        let k = -1.0 + 0.4 * i as f64;
        let k = if i == 8 { 2.0 } else { k };
        let (got, want) = (turn(k), 360.0 / (3.0 - k).sqrt());
        worst = worst.max((got / want - 1.0).abs());
        n.h.f64(got);
        dots.push([k, got]);
    }
    n.below("与理论相差的比例", worst, 0.01).fact("平方反比（n = 2）", format!("{:.1}°：一圈正好闭合", dots[8][1])).fact("弹簧（n = −1）", format!("{:.1}°：半圈就闭合", dots[0][1])).fact("其他", "椭圆自己转，画出玫瑰");
    n.plot("引力随距离的次方 n", "远近一次转过的角度", false, vec![("量到的", dots, true), ("理论", (0..60).map(|i| { let k = -1.0 + 0.05 * i as f64; [k, 360.0 / (3.0 - k).sqrt()] }).collect(), false)]);
    n.done()
}
pub(super) fn cluster(count: usize, seed: u64) -> Cosmos {
    let mut c = Cosmos::new(seed);
    c.laws.relativity = false;
    c.laws.collide = Collide::Pass;
    c.laws.softening = 0.05;
    c.max_bodies = 6000;
    let mut r = Rng::new(seed);
    for _ in 0..count { let p = r.unit3() * (r.f64().sqrt() * 5.0); let v = r.unit3() * 0.8; c.add(Body::new(BodyKind::Rock, r.range(0.5, 1.5) / count as f64, 0.0).at(p.ext(0.0), v.ext(0.0))); }
    c
}
fn tree() -> Report {
    let mut n = Notes::new();
    let mut c = cluster(1200, 3);
    let exact: Vec<V4> = c.bodies.iter().map(|b| c.field(b.pos, Some(b.id))).collect();
    let quick = c.pulls();
    let mut off: Vec<f64> = quick.iter().zip(&exact).map(|(a, e)| (*a - *e).len() / e.len()).collect();
    off.sort_by(f64::total_cmp);
    n.h.f64s(&off);
    let rms = (off.iter().map(|v| v * v).sum::<f64>() / off.len() as f64).sqrt();
    // With helpers the sum is done in another order, but has to come out the same.
    let (mut a, mut b) = (cluster(700, 4), cluster(700, 4));
    let j = Jobs::new(4);
    for _ in 0..3 { a.advance(0.01, None); b.advance(0.01, Some(&j)) }
    n.below("误差", rms, 0.01).below("最坏的一颗", off[off.len() - 1], 0.08).must(a.hash() == b.hash()).fact("多线程与单线程", if a.hash() == b.hash() { "逐位相同" } else { "不同" });
    n.plot("星（按误差排队）", "误差", false, vec![("误差", thin(&off, 200).iter().enumerate().map(|(i, v)| [i as f64 * 6.0, *v]).collect(), false)]);
    n.done()
}
fn crash() -> Report {
    let mut n = Notes::new();
    let mut c = Cosmos::new(5);
    c.laws.relativity = false;
    for (x, vx) in [(-0.02, 3.0), (0.02, -3.0)] { c.add(Body::new(BodyKind::Rock, 3e-6, 30.0).at(v4(x, 0.0, 0.0, 0.0), v4(vx, 0.0, 0.02 * vx, 0.0))); }
    let (m0, p0) = (c.total_mass(), c.momentum());
    let mut hits = 0;
    for _ in 0..80 { c.tick(&Input { dt: 2e-4, cmds: vec![] }); hits += c.events.iter().filter(|e| matches!(e, Event::Impact { vapour: true, .. })).count() }
    let mut big: Vec<f64> = c.bodies.iter().map(|b| b.mass / m0).collect();
    big.sort_by(|a, b| b.total_cmp(a));
    n.h.u64(c.hash());
    n.must(hits > 0 && big.len() > 4).fact("碎成", format!("{} 块，外加 {} 粒尘", big.len(), c.dust.len())).fact("最大的一块", format!("占 {:.0}%", big[0] * 100.0)).below("质量相差", c.total_mass() / m0 - 1.0, 1e-12).below("动量相差", (c.momentum() - p0).len() / (3e-6 * 3.0), 1e-9);
    let at = c.bodies[0].pos;
    n.plot("x", "z", true, vec![("碎块", c.bodies.iter().map(|b| [b.pos.x - at.x, b.pos.z - at.z]).collect(), true), ("尘", (0..c.dust.len()).map(|i| [c.dust.x[i] as f64 - at.x, c.dust.z[i] as f64 - at.z]).filter(|p| p[0].hypot(p[1]) < 0.3).take(400).collect(), true)]);
    n.done()
}

// ---- space ------------------------------------------------------------------------------------------

fn gates() -> Report {
    let (mut n, mut r) = (Notes::new(), Rng::new(4));
    let (mut back, mut mirror, mut size) = (0.0f64, 0.0f64, (9.0f64, 0.0f64));
    let mut all = Sim4::ID;
    for _ in 0..1500 {
        let mut g = |s| { let k = r.range(0.2, 4.0); Gate { space: s, pos: v4(r.range(-9.0, 9.0), r.range(-9.0, 9.0), r.range(-9.0, 9.0), r.range(-2.0, 2.0)), rot: wild(&mut r, 3.0), half: v3(k, k * 1.5, k), link: None } };
        let (a, b) = (g(0), g(1));
        let (go, home) = (a.map_to(&b), b.map_to(&a));
        let p = v4(0.3, 1.0, -2.0, 0.5);
        back = back.max((home.point(go.point(p)) - p).len());
        mirror = mirror.max((go.r.det() - 1.0).abs());
        size = (size.0.min(go.s), size.1.max(go.s));
        all = go.then_after(&all);
        // A long way through many gates is one map of its own; keep its scale within reason.
        all = Sim4 { s: 1.0, r: all.r.ortho(), t: all.t * (1.0 / (1.0 + all.t.len() * 0.01)) };
        n.h.f64s(&go.r.c[0].arr()).f64s(&go.t.arr());
    }
    n.h.f64s(&all.r.c[2].arr());
    n.below("走回来离原处", back, 1e-9).below("与不翻面相差", mirror, 1e-9).fact("一扇门能把人变成", format!("{:.2} 倍到 {:.1} 倍大", size.0, size.1));
    n.done()
}
fn ground(four: bool) -> Arena { Arena { solids: vec![Solid::new(0, v4(0.0, -1.0, 0.0, 0.0), v4(50.0, 1.0, 50.0, 50.0))], net: GateNet::default(), gravity: vec![v4(0.0, -9.81, 0.0, 0.0); 4], four, air: 0.0, spin: 0.15, grip: 1.0 } }
fn fall() -> Report {
    let mut n = Notes::new();
    let mut a = ground(false);
    a.solids.clear();
    // One gate lies on the ground and opens upwards, the other hangs above it and opens downwards.
    let mut up = Gate { space: 0, pos: V4::ZERO, rot: M4 { c: [V4::X, V4::Z, V4::Y, V4::W] }, half: v3(1.0, 1.0, 50.0), link: None };
    if up.rot.det() < 0.0 { up.rot.c[0] = V4::X * -1.0 }
    let down = Gate { pos: v4(0.0, 6.0, 0.0, 0.0), rot: M4 { c: [up.rot.c[0] * -1.0, up.rot.c[1], V4::Y * -1.0, V4::W] }, ..up };
    a.net.gates = vec![up, down];
    a.net.connect(0, 1);
    let mut b = [Rigid::new(0, 0, v4(0.1, 3.0, 0.2, 0.0), Shape::Ball(0.2), 1.0)];
    let (mut speed, mut low, mut high, mut trips) = (vec![], 9.0f64, -9.0f64, 0);
    for k in 0..600 {
        let from = b[0].pos;
        rigid::step(&mut b, &a, DT, 6);
        let (space, _, through, times) = a.net.travel(0, from, b[0].pos);
        if times > 0 { b[0].map(&through, space); trips += times }
        low = low.min(b[0].pos.y);
        high = high.max(b[0].pos.y);
        if k % 6 == 5 { speed.push([(k + 1) as f64 * DT, -b[0].vel.y]) }
    }
    n.h.f64s(&b[0].pos.arr()).f64s(&b[0].vel.arr());
    let v = -b[0].vel.y;
    n.fact("十秒后的速度", format!("{v:.2} 米/秒")).below("与 g·t 相差的比例", v / 98.1 - 1.0, 0.01).must(low > -1.0 && high < 7.0).fact("它一直待在", format!("{low:.1} 到 {high:.1} 米之间")).fact("却落了", format!("{:.0} 米，穿过门 {trips} 次", 0.5 * 9.81 * 100.0));
    n.plot("秒", "下落速度（米/秒）", false, vec![("速度", speed, false)]);
    n.done()
}
fn stack() -> Report {
    let mut n = Notes::new();
    let a = ground(true);
    let mut b: Vec<Rigid> = (0..5).map(|i| Rigid::new(i, 0, v4(0.02 * (i % 2) as f64, 0.5 + 1.001 * i as f64, 0.0, 0.01 * i as f64), Shape::Box(V4::splat(0.5)), 10.0)).collect();
    for _ in 0..300 { rigid::step(&mut b, &a, DT, 6); }
    let lean = b.iter().enumerate().map(|(i, x)| (x.pos.y - 0.5 - i as f64).abs().max(x.pos.x.abs()).max(x.pos.w.abs())).fold(0.0, f64::max);
    n.h.f64s(&b.iter().flat_map(|x| x.pos.arr()).collect::<Vec<_>>());
    let mut wall = ground(true);
    wall.gravity = vec![V4::ZERO];
    wall.solids = vec![Solid::new(0, v4(3.0, 0.0, 0.0, 0.0), v4(0.2, 5.0, 5.0, 1.0))];
    let mut lines = vec![];
    let mut past = [false; 2];
    for (k, (w, name)) in [(0.0, "在我们这一层"), (2.0, "在隔壁那一层")].into_iter().enumerate() {
        let mut b = [Rigid::new(0, 0, v4(0.0, 0.0, 0.0, w), Shape::Ball(0.4), 1.0)];
        b[0].vel = v4(4.0, 0.0, 0.0, 0.0);
        let mut p = vec![];
        for i in 0..120 { rigid::step(&mut b, &wall, DT, 6); p.push([i as f64 * DT, b[0].pos.x]) }
        n.h.f64s(&b[0].pos.arr());
        past[k] = b[0].pos.x > 4.0;
        lines.push((name, p, false));
    }
    n.below("积木最多歪了（米）", lean, 0.1).must(past == [false, true]).fact("三米处的墙", format!("w = 0 {}，w = 2 {}", if past[0] { "穿过去了" } else { "挡住了" }, if past[1] { "从旁边过去了" } else { "挡住了" }));
    n.plot("秒", "球走了多远", false, lines);
    n.done()
}

// ---- time ---------------------------------------------------------------------------------------------

fn bytes(c: &Cosmos) -> Vec<u8> { let mut w = Writer::default(); c.save(&mut w); w.buf }
fn size(c: &Cosmos) -> usize { bytes(c).len() }
fn table(id: &str, seed: u64) -> Cosmos { Recipe::new(find(id).expect("a scene"), seed, 300).build() }
fn rewind() -> Report {
    let (mut n, mut r) = (Notes::new(), Rng::new(6));
    let first = table("eight", 3);
    let mut t = Timeline::new(first.clone(), 45, 24 << 20);
    let mut seen = vec![first.hash()];
    let mut kept = vec![];
    for k in 0..3000u64 {
        let cmds = if k % 150 == 77 { vec![Cmd::Add(Body::new(*r.pick(&[BodyKind::Rock, BodyKind::Ice, BodyKind::Gas]), 1e-6 * r.range(1.0, 50.0), 1.0).at((r.unit3() * r.range(1.0, 4.0)).ext(0.0), (r.unit3() * 3.0).ext(0.0)))] } else { vec![] };
        t.step(Input { dt: 0.004, cmds });
        seen.push(t.now.hash());
        if k % 60 == 0 { kept.push([k as f64 / 60.0, t.bytes() as f64 / 1024.0]) }
    }
    let mut wrong = 0;
    for _ in 0..200 { let k = r.below(3001) as u64; t.seek(k); wrong += (t.now.hash() != seen[k as usize]) as u32 }
    n.h.u64(seen[3000]).u64(seen[1500]);
    let whole = size(&t.now) * 3000 / 1024;
    n.must(wrong == 0).fact("回到 200 个时刻", if wrong == 0 { "每一位都一样".into() } else { format!("{wrong} 个不一样") }).fact("记住五十秒用了", format!("{:.0} KB", t.bytes() as f64 / 1024.0)).fact("要是每一步都存下来", format!("{whole} KB"));
    n.plot("秒", "历史占用（KB）", false, vec![("快照", kept, false)]);
    n.done()
}
fn fork() -> Report {
    let mut n = Notes::new();
    let mut m = Multiverse::new(Timeline::new(table("eight", 5), 45, 24 << 20));
    let go = |m: &mut Multiverse<Cosmos>, k: usize, cmds: Vec<Cmd>| { let mut c = Some(cmds); let mut at = vec![]; for _ in 0..k { m.cur_mut().step(Input { dt: 0.004, cmds: c.take().unwrap_or_default() }); at.push(m.cur().now.bodies[0].pos) } at };
    let old = go(&mut m, 1200, vec![]);
    let end = m.cur().now.hash();
    m.cur_mut().seek(600);
    let k = m.fork().expect("room for another line");
    m.switch(k);
    let one = Body::new(BodyKind::Rock, 1e-9, 1.0).at(v4(5.0, 0.0, 0.0, 0.0), V4::ZERO);
    let new = go(&mut m, 600, vec![Cmd::Add(one)]);
    let other = m.cur().now.hash();
    m.switch(0);
    m.cur_mut().seek(1200);
    let same = m.cur().now.hash() == end;
    let gap: Vec<[f64; 2]> = old[600..].iter().zip(&new).enumerate().map(|(i, (a, b))| [i as f64 / 60.0, m::log10((*a - *b).len().max(1e-18))]).collect();
    n.h.u64(end).u64(other);
    n.must(same && other != end).fact("旧的历史", if same { "一位未动" } else { "被改了" }).fact("放进去的", "一颗十亿分之一太阳重的石子").fact("十秒后，一颗恒星偏离", format!("10 的 {:.0} 次方天文单位", gap[599][1]));
    n.plot("分岔后的秒数", "偏离（10 的几次方）", false, vec![("蝴蝶的翅膀", thin(&gap, 200), false)]);
    n.done()
}
fn ruled(id: &str) -> Table {
    let l = BOOK.iter().find(|l| l.id == id).expect("an example");
    let mut w = Table::new(Recipe::new(find(l.scene).unwrap(), 1, 0), 1);
    w.live(DT);
    w.teach(l.text, false).expect("an example that compiles");
    w
}
fn revise() -> Report {
    let mut n = Notes::new();
    let mut w = ruled("chimes");
    let text = w.text().to_string();
    let mut r = Rng::new(9);
    for k in 0..900 { if k % 60 == 30 { let f = Finger { what: 0, at: v4(r.range(-8.0, 8.0), 0.0, r.range(-8.0, 8.0), 0.0), from: V4::ZERO, on: 0 }; let _ = w.touch(f); } w.live(DT) }
    let (tick, was, count) = (w.tick(), w.now().hash(), w.now().bodies.len());
    let other = text.replacen("0.35", "0.6", 1);
    let other = if other == text { format!("{text}\n法则.引力 = 1.3") } else { other };
    // A long history takes a few moments to live through again.
    let relive = |w: &mut Table, text: &str| { let _ = w.revise(text); for _ in 0..100_000 { if w.goal.is_none() { break } w.live(0.0) } };
    relive(&mut w, &other);
    let (new, there) = (w.now().hash(), w.tick());
    relive(&mut w, &text);
    let back = w.now().hash();
    n.h.u64(was).u64(new);
    n.must(new != was && back == was && there == tick).fact("同样的手指，新的律", if new != was { "活出了另一段历史" } else { "没有变化" }).fact("改回来", if back == was { "逐位回到原来" } else { "回不去了" }).fact("重活了", format!("{:.0} 秒，{count} 个天体", tick as f64 * DT));
    n.done()
}
fn bots() -> Report {
    let mut n = Notes::new();
    let mut lines = vec![];
    for id in ["fold", "key", "echo", "loan"] {
        let s = stage(id).expect("a stage");
        let mut b = Bot::new(build(s));
        let r = (s.solve)(&mut b);
        let done = r.is_ok() && b.s.now().done && b.s.tl.verify();
        n.h.u64(<Chamber as World>::hash(b.s.now()));
        n.must(done).fact(s.name, if done { format!("解开了，{:.0} 秒", b.s.tl.tick as f64 * DT) } else { format!("没解开：{}", r.err().unwrap_or_default()) });
        let mut path = vec![];
        let end = b.s.tl.tick;
        for k in (0..end).step_by(6) { b.s.tl.seek(k); if let Some(a) = b.s.tl.now.me() { path.push([a.feet.x, a.feet.z]) } }
        lines.push((s.name, path, false));
    }
    n.plot("x", "z", true, lines);
    n.done()
}

// ---- worlds ---------------------------------------------------------------------------------------------

fn systems() -> Report {
    let mut n = Notes::new();
    let rules = Rules::home();
    let (mut planets, mut moons, mut gardens, mut dots, mut live) = (0, 0, 0, vec![], vec![]);
    for sd in 0..200u64 {
        let s = System::new(hash::seed(1, sd), &rules);
        n.h.bytes(s.stars[0].name.as_bytes()).f64(s.stars[0].mass);
        planets += s.planets.len();
        for p in &s.planets {
            n.h.f64s(&[p.a, p.mass, p.land.radius, p.land.temp]);
            moons += p.moons.len();
            let at = [m::log10(p.a), m::log10(p.land.radius / 6.371e6)];
            if p.land.climate == Climate::Garden { gardens += 1; live.push(at) } else { dots.push(at) }
        }
    }
    for sd in 0..12 { let g = Galaxy::new(sd, &rules); n.h.f64(g.radius).bytes(g.name.as_bytes()); }
    n.must(planets > 600 && gardens > 15).fact("行星", format!("{planets} 颗，卫星 {moons} 颗")).fact("有生命的", format!("{gardens} 颗")).fact("数据", "0 字节：全部从种子长出");
    n.plot("离恒星多远（10 的几次方，天文单位）", "多大（10 的几次方，地球）", false, vec![("行星", thin(&dots, 500), true), ("有生命的", live, true)]);
    n.done()
}
fn earth(sd: u64) -> Land { let mut r = Rng::new(sd); Land::new(sd, "地".into(), Climate::Garden, 6.4e6, 288.0, 0.6, Air::new(Climate::Garden, 1.0, 288.0, &mut r)) }
fn land() -> Report {
    let (mut n, mut r) = (Notes::new(), Rng::new(1));
    let l = earth(3);
    let mut seam = 0.0f64;
    for level in [2u8, 5, 9] {
        let x = (1u32 << level) / 2;
        let (a, b) = (l.tile(TileId { face: 2, level, x: x - 1, y: x }), l.tile(TileId { face: 2, level, x, y: x }));
        for y in 0..=GRID {
            let (p, q) = (&a.verts[y * (GRID + 1) + GRID], &b.verts[y * (GRID + 1)]);
            let w = |v: [f32; 3], c: V3| v3(v[0] as f64, v[1] as f64, v[2] as f64) + c;
            seam = seam.max((w(p.pos, a.center) - w(q.pos, b.center)).len() * (1u64 << level) as f64 / 1e7);
        }
        for v in a.verts.iter().step_by(7) { n.h.f64(v.pos[1] as f64).bytes(&v.col); }
    }
    let mut jump = 0.0f64;
    for _ in 0..40 { let d = r.unit3(); let (a, b) = (l.height(d, 10.0), l.height(d, 1.0)); jump = jump.max((a - b).abs()); n.h.f64s(&[a, b]) ; }
    n.below("地块之间的缝（地块宽度的）", seam, 1e-6).below("加上最后一层细节，地面动了（米）", jump, 4.0);
    let cut: Vec<[f64; 2]> = (0..360).map(|i| { let a = i as f64 * m::PI / 180.0; [i as f64, l.height(v3(m::cos(a), 0.2, m::sin(a)).norm(), 3e4) / 1000.0] }).collect();
    let sea = cut.iter().filter(|p| p[1] < 0.0).count();
    n.fact("沿一圈纬线，海占", format!("{:.0}%", sea as f64 / 3.6));
    n.plot("经度", "海拔（公里）", false, vec![("地面", cut, false)]);
    n.done()
}
fn bodies() -> Report {
    let mut n = Notes::new();
    let pulls = [0.3, 0.6, 1.0, 1.7, 3.0];
    let mut legs = vec![];
    for g in pulls {
        let w = fauna::World { g, temp: 292.0, air: 1.0, wet: 0.6, grass: 1.0, leaves: 1.0, shrub: 1.5, crown: (4.0 / g, 12.0 / g) };
        let mut sum = 0.0;
        for sd in 100..108u64 {
            let (gene, line) = &fauna::evolve(sd, &w, &Genome::random(&mut Rng::new(sd)), 2, fauna::AGES)[Role::Herd as usize];
            let f = gene.form(Role::Herd, 2);
            sum += 100.0 * f.shank / f.leg;
            n.h.f64s(&gene.0).f64s(&line.fit);
        }
        legs.push([g, sum / 8.0]);
    }
    let slope = legs.windows(2).filter(|w| w[1][1] > w[0][1]).count();
    n.must(slope >= 3 && legs[4][1] > 1.4 * legs[0][1]);
    n.fact("演化了", format!("40 段历史，每段 {} 代", fauna::AGES)).fact("重力 0.3 g：小腿粗细是腿长的", format!("{:.1}%", legs[0][1])).fact("重力 3 g", format!("{:.1}%", legs[4][1]));
    n.plot("重力（g）", "腿的粗细（腿长的 %）", false, vec![("吃草的动物", legs, true)]);
    n.done()
}
pub(super) fn township() -> (Land, Gifts) {
    let mut r = Rng::new(91);
    let l = Land::new(7919, "归来".into(), Climate::Garden, 6e6, 289.0, 0.64, Air::new(Climate::Garden, 1.0, 288.0, &mut r));
    (l, Gifts { herds: 0.75, danger: 0.2, moons: 1, escape: 9.0, air: 1.0 })
}

mod axiom;
mod braid;
mod ripple;
mod reef;
mod rain;
mod sling;
mod bezel;
mod photon;
mod chime;
mod courier;
mod relay;
mod ferry;
mod postlight;
mod aural;
mod sonar;
mod undertow;
mod armillary;
mod spin;
mod detour;
mod twins;
mod narrows;
mod returning;
mod caustic;
mod parallax;
mod library;
mod fix;
mod windpost;
mod airmail;
mod inkwalk;
mod inkshadow;
mod duet;
mod foldway;
mod seal;
mod flutter;
mod righting;
mod lesson;
mod dark_star;
mod meridian;
mod ruler;
mod tide;
mod umbra;
mod dayfall;
mod kin;
mod prism;
mod infall;
mod horizon;
mod facets;

fn streets() -> Report {
    use inf_life::town::Town;
    let mut n = Notes::new();
    let (l,g) = township();
    let p = folk::places(&l,None);
    let a = History::of(&l,p.clone(),&g,&[]);
    let i = a.cradle as usize;
    let year = 1200.0;
    let b = History::of(&l,p,&g,&[Sign { year, place: a.cradle, kind: 4 }]);
    let at = |h: &History, y| Town::at(h,i,y).unwrap();
    let (old, hit) = (at(&a,year),at(&b,year));
    let same = at(&a,year-STEP) == at(&b,year-STEP);
    n.must(same && hit.homes < old.homes && hit.ruins > 0);
    n.fact("征兆前的地块", if same { "完全相同" } else { "不同" });
    n.fact("落星当年，有人住的房屋", format!("{} → {}",old.homes,hit.homes));
    n.fact("落星当年，留下的旧址", hit.ruins.to_string());
    for v in [&old,&hit] {
        for p in &v.plots { n.h.u64(p.house as u64).f64s(&p.at.arr()).f64s(&p.scale.arr()).bytes(&p.tint); }
    }
    let frame = |s: i32| old.walkers(s as f64/24.0,false);
    let path: Vec<_> = (0..=96).map(frame).collect();
    let mut err = 0.0f64;
    for (s, past) in path.iter().enumerate().rev() {
        let now = frame(s as i32);
        n.must(now.len() == past.len() && !now.is_empty());
        for (w,b) in now.iter().zip(past) {
            let pos = w.at + V3::Y;
            n.must(old.clear(pos,0.24) == pos);
            err = err.max((w.at - b.at).len());
            n.h.f64s(&w.at.arr()).f64(w.phase);
        }
    }
    n.below("回程脚步误差（米）",err,0.0);
    let line = |h: &History| (60..=180).map(|j| { let y = j as f64 * STEP; [y, at(h,y).homes as f64] }).collect();
    n.plot("年","有人住的房屋",false,vec![("原来",line(&a),false),("落星后",line(&b),false)]);
    n.done()
}

fn annals() -> Report {
    let mut n = Notes::new();
    let l = earth(7);
    let p = folk::places(&l, None);
    let g = Gifts { herds: 0.7, danger: 0.3, moons: 1, escape: 11.2, air: 1.0 };
    let a = History::of(&l, p.clone(), &g, &[]);
    let year = 2600.0;
    let b = History::of(&l, p, &g, &[Sign { year, place: a.cradle, kind: 2 }]);
    let k = a.places.len();
    let differ = |from: usize, to: usize| { let mut c = 0; for t in from..to { for i in 0..k { let y = t as f64 * STEP; c += (a.folk(i, y) != b.folk(i, y) || a.ruler(i, y) != b.ruler(i, y)) as usize } } c as f64 / ((to - from) * k) as f64 };
    let s = History::step(year);
    n.h.bytes(&a.to_bytes()).bytes(&b.to_bytes());
    let end = |h: &History| match h.fate { Fate::Open => "还在大地上", Fate::Stars => "去了星星", Fate::Machine => "走进了自己造的宇宙", Fate::Ash => "烧掉了自己", Fate::Dust => "没有人了" };
    let after = differ(s, STEPS);
    n.must(after > 0.05).fact("地方与大事", format!("{k} 处，{} 件", a.events.len())).below("征兆之前，两段历史不同的", differ(0, s), 0.0).fact("征兆之后，不同的", format!("{:.0}%", after * 100.0)).fact("原来的结局", end(&a)).fact("有了征兆的结局", end(&b));
    let line = |h: &History| thin(&h.all.iter().enumerate().map(|(i, v)| [i as f64 * STEP, *v as f64 / 10.0]).collect::<Vec<_>>(), 300);
    n.plot("年", "人口（万）", false, vec![("原来", line(&a), false), ("有了征兆", line(&b), false)]);
    n.done()
}
fn web() -> Report {
    let mut n = Notes::new();
    let w = grow(7, 32, 9000);
    let spread = |d: f32| {
        let mut c = vec![0.0f64; 1000];
        for p in &w.parcels { let i: [usize; 3] = core::array::from_fn(|k| (((p.q[k] + d * p.psi[k]) * 0.5 + 0.5) * 10.0).clamp(0.0, 9.0) as usize); c[i[0] + 10 * (i[1] + 10 * i[2])] += 1.0 }
        let inner: Vec<f64> = (0..1000).filter(|i| [i % 10, i / 10 % 10, i / 100].iter().map(|v| (*v as f64 - 4.5) * (*v as f64 - 4.5)).sum::<f64>() < 14.0).map(|i| c[i]).collect();
        let mid = inner.iter().sum::<f64>() / inner.len() as f64;
        inner.iter().map(|v| (v / mid - 1.0) * (v / mid - 1.0)).sum::<f64>() / inner.len() as f64
    };
    let (early, late) = (spread(0.05), spread(w.now));
    for p in w.parcels.iter().step_by(5) { n.h.f64s(&[p.psi[0] as f64, p.psi[1] as f64, p.rho as f64]); }
    n.must(late > 4.0 * early && w.knots.len() >= 6).fact("疏密的差别", format!("长大了 {:.0} 倍", late / early)).fact("丝线交汇处", format!("{} 个结，每个是一座星系", w.knots.len()));
    let dots = w.parcels.iter().filter(|p| (p.q[2] + w.now * p.psi[2]).abs() < 0.12).map(|p| [(p.q[0] + w.now * p.psi[0]) as f64, (p.q[1] + w.now * p.psi[1]) as f64]).collect();
    n.plot("x", "y", true, vec![("一层宇宙", dots, true)]);
    n.done()
}
fn atom() -> Report {
    let mut n = Notes::new();
    // The share of an electron inside a sphere, by adding up shells over directions.
    let dirs: Vec<V3> = { let mut r = Rng::new(3); (0..60).map(|_| r.unit3()).flat_map(|d| [d, d * -1.0]).collect() };
    let mut lines = vec![];
    for (name, tell, q) in [("1s", "1s 总概率与 1 相差", Orbital::new(1, 0, 0)), ("2s", "2s 相差", Orbital::new(2, 0, 0)), ("3s", "3s 相差", Orbital::new(3, 0, 0))] {
        let (mut sum, mut l) = (0.0, vec![]);
        let dr = 0.05;
        for i in 0..600 {
            let r = (i as f64 + 0.5) * dr;
            let p = dirs.iter().map(|d| { let v = q.psi(1.0, *d * r); v * v }).sum::<f64>() / dirs.len() as f64 * 4.0 * m::PI * r * r;
            sum += p * dr;
            if i % 4 == 0 { l.push([r, p]) }
        }
        n.below(tell, sum - 1.0, 0.01);
        lines.push((name, l, false));
    }
    // −½∇²ψ − ψ/r = Eψ, at a few places.
    let mut worst = 0.0f64;
    for q in [Orbital::new(2, 1, 1), Orbital::new(3, 0, 0), Orbital::new(4, 2, -2)] {
        for p in [v3(1.7, 2.1, -1.2), v3(-0.8, 0.9, 1.4)] {
            let (f, h) = (|p: V3| q.psi(1.0, p), 1e-3);
            let bend = ([V3::X, V3::Y, V3::Z].iter().map(|a| f(p + *a * h) + f(p - *a * h)).sum::<f64>() - 6.0 * f(p)) / (h * h);
            worst = worst.max(((-0.5 * bend - f(p) / p.len()) / f(p) * (-2.0 * (q.n as f64) * (q.n as f64)) - 1.0).abs());
        }
    }
    n.below("薛定谔方程两边相差", worst, 1e-3);
    n.fact("氢发出的红光", format!("{:.1} 纳米（实验室：656.3）", line(1.0, 3, 2))).below("相差（纳米）", line(1.0, 3, 2) - 656.28, 0.6);
    n.plot("离原子核（玻尔半径）", "在那里找到电子的机会", false, lines);
    n.done()
}
fn swarm() -> Report {
    let mut n = Notes::new();
    let mut s = Swarm::new(Bonds::atoms(1.0, 1.0), [10.0; 3], 600, 0.9, 3);
    let (e0, k0) = (s.energy(), s.kinetic());
    let mut l = vec![];
    for i in 0..300 { s.step(0.004); if i % 6 == 0 { l.push([i as f64 * 0.004, (s.energy() - e0) / k0]) } }
    n.h.bytes(&s.to_bytes());
    let p = s.momentum();
    n.below("能量漂移（动能的）", (s.energy() - e0) / k0, 0.02).below("动量", p.iter().map(|v| v.abs()).fold(0.0, f64::max), 0.05);
    n.plot("时间", "能量误差", false, vec![("误差", l, false)]);
    n.done()
}

// ---- words ------------------------------------------------------------------------------------------------

fn script() -> Report {
    let mut n = Notes::new();
    let mut w = ruled("life");
    let mut live = vec![];
    for k in 0..720 {
        w.live(DT);
        if k % 12 == 0 && let Some(m) = w.mind() { live.push([k as f64 / 60.0, m.machine.screen.iter().filter(|c| **c != 0).count() as f64 / 64.0]) }
    }
    let m = w.mind().expect("a program");
    let used = inf_script::RATION - m.machine.gas;
    n.h.u64(w.now().hash()).bytes(&m.machine.screen);
    n.must(m.machine.broken.is_none() && live.last().is_some_and(|p| p[1] > 3.0)).fact("跑了", format!("{} 刻", m.ticks)).fact("一刻用掉", format!("{used} 步，限额 {}", inf_script::RATION));
    n.plot("秒", "亮着的格子（约）", false, vec![("活着的", live, false)]);
    n.done()
}
fn save() -> Report {
    let (mut n, mut r) = (Notes::new(), Rng::new(12));
    let mut w = ruled("guard");
    for k in 0..240 { if k % 50 == 9 { let _ = w.touch(Finger { what: 0, at: v4(r.range(-6.0, 6.0), 0.0, r.range(-6.0, 6.0), 0.0), from: V4::ZERO, on: 0 }); } w.live(DT) }
    let mut s = Save::new(Saved::World);
    s.put(b"LAB ", &bytes(w.now()));
    let bytes = s.encode();
    let whole = Save::decode(&bytes, &[]).is_ok_and(|b| b == s);
    let code = s.to_code();
    let told = Save::from_code(&code, &[]).is_ok_and(|b| b == s);
    let mut missed = 0;
    for _ in 0..400 { let mut b = bytes.clone(); let i = r.below(b.len() as u32) as usize; b[i] ^= 1 << r.below(8); missed += Save::decode(&b, &[]).is_ok_and(|b| b != s) as u32 }
    n.h.bytes(&bytes);
    n.must(whole && told && missed == 0).fact("一个宇宙", format!("{} 字节，写成文字 {} 个字符", bytes.len(), code.len())).fact("读回来", if whole && told { "一位不差" } else { "不一样" }).fact("弄坏 400 次", if missed == 0 { "每次都认出来了".into() } else { format!("漏过 {missed} 次") });
    n.done()
}
