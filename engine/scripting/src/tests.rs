use crate::*;
use inf_core::{Reader, Writer, math::*, rng::Rng};

fn run(src: &str) -> (Program, Machine) {
    let p = compile(src, &[]).unwrap_or_else(|f| panic!("第 {} 行：{}\n{src}", f.line, f.text));
    let mut m = Machine::new(&p, 7);
    m.begin(&p, &mut Quiet);
    (p, m)
}
/// The value a name has after the program has run, the way it is read.
fn is(src: &str, name: &str, want: &str) {
    let (p, m) = run(src);
    assert_eq!(m.broken, None, "{src}");
    let g = p.globals.iter().position(|g| g == name).expect("the name");
    assert_eq!(m.show(&m.globals[g]), want, "{src}");
}
fn wrong(src: &str, line: u32, says: &str) {
    match compile(src, &[]) { Ok(_) => panic!("{src} should not be right"), Err(f) => assert!(f.line == line && f.text.contains(says), "{src}\n第 {} 行：{}", f.line, f.text) }
}
fn breaks(src: &str, line: u32, says: &str) {
    let f = run(src).1.broken.unwrap_or_else(|| panic!("{src} should break"));
    assert!(f.line == line && f.text.contains(says), "{src}\n第 {} 行：{}", f.line, f.text);
}

#[test] fn arithmetic_binds_as_in_school() {
    is("令 a = 1 + 2 * 3 ^ 2 ^ 1 - 8 / 4", "a", "17");
    is("令 a = -2 ^ 2", "a", "-4");
    is("令 a = (1 + 2) * -3", "a", "-9");
    is("令 a = -7 % 5", "a", "3");
    is("令 a = 2 ^ 3 ^ 2", "a", "512");
    is("令 a = 1 < 2 且 非 (3 <= 2) 或 假", "a", "真");
    is("令 a = 3万 + 1亿", "a", "100030000");
    is("令 a = 1.5e3 + .25", "a", "1500.25");
    is("令 a = 0.1 + 0.2", "a", "0.3");
}
#[test] fn chinese_english_and_full_width_say_the_same() {
    let a = "律 阶乘（n）｛\n若 n≤1 ｛ 返回 1 ｝\n返回 n×阶乘（n−1）\n｝\n令 甲 = 阶乘（10）";
    let b = "fn 阶乘(n) {\nif n <= 1 { return 1 }\nreturn n * 阶乘(n - 1)\n}\nlet 甲 = 阶乘(10)";
    is(a, "甲", "3628800");
    assert_eq!(compile(a, &[]).unwrap().code, compile(b, &[]).unwrap().code);
}
#[test] fn loops() {
    is("令 和 = 0\n从 i = 1 到 100 { 和 += i }", "和", "5050");
    is("令 和 = 0\n从 i = 10 到 1 步 -3 { 和 = 和 * 100 + i }", "和", "10070401");
    is("令 和 = 0\n从 i = 1 到 10 { 若 i % 2 == 0 { 继续 } 若 i > 7 { 跳出 } 和 += i }", "和", "16");
    is("令 n = 27 令 步数 = 0\n当 n != 1 { 若 n % 2 == 0 { n /= 2 } 否则 { n = 3 * n + 1 } 步数 += 1 }", "步数", "111");
    is("令 s = \"\"\n遍历 字符 于 \"时间\" { s = 字符 + s }", "s", "间时");
    is("令 n = 0\n重复 4 { 重复 5 { n += 1 若 n % 7 == 0 { 跳出 } } }", "n", "14");
    is("令 a = []\n从 i = 0 到 3 { 令 b = i * i 若 b == 4 { 继续 } 加入(a, b) }", "a", "[0, 1, 9]");
    is("令 a = 0\n若 假 { a = 1 }\n否则 若 真 { a = 2 }\n否则 { a = 3 }", "a", "2");
}
#[test] fn laws_call_laws() {
    is("令 a = 斐(15)\n律 斐(n) { 若 n < 2 { 返回 n } 返回 斐(n - 1) + 斐(n - 2) }", "a", "610");
    is("令 a = 0\n律 加(x) { 若 x > 3 { 返回 } a += x }\n加(2) 加(5) 加(1)", "a", "3");
}
#[test] fn lists_and_records() {
    is("令 a = [3, 1, 2]\n加入(a, 0.5)\n排序(a)\na[1] = 7\na[4] = 9", "a", "[0.5, 7, 2, 3, 9]");
    is("令 a = [1, 2, 3]\n令 b = a\nb[0] = 9", "a", "[9, 2, 3]");
    is("令 a = [1, 2] + [3]\n令 b = 取走(a, 0) + 取走(a)", "b", "4");
    is("令 球 = []\n球.名 = \"地球\"\n球.处 = 向量(1, 2)\n球.处.y += 5\n令 a = 球.处.y + \" \" + 球.名 + \" \" + (球.无 == 空)", "a", "7 地球 真");
    is("令 a = [[1, 2], [3, 4]]\na[1][0] += 10\n令 b = a[-1][0]", "b", "13");
    is("令 a = [向量(1, 2, 3)]\na[0].z *= 2\n令 b = a[0].z + 长(a) + 找([5, 6, 7], 6)", "b", "8");
    is("令 a = [5]\na.加入(6)\n令 b = a.长()", "b", "2");
}
#[test] fn vectors() {
    is("令 v = 向量(3, 4)\nv.z = 12\n令 a = 长(v)", "a", "13");
    is("令 v = 旋转(向量(1, 0, 0), 向量(0, 0, 1), 90) * 2\n令 a = 四舍(v.y * 1000) / 1000 + v.横", "a", "2");
    is("令 a = 叉积(向量(1, 0), 向量(0, 1)) + 向量(0, 0, 0, 5)", "a", "(0, 0, 1, 5)");
    is("令 a = 正弦(30) + 余弦(90) + 方位(0, 1)", "a", "90.5");
}
#[test] fn mistakes_are_named_with_their_line() {
    wrong("令 分数 = 1\n分数 = 份数 + 1", 2, "是不是「分数」");
    wrong("令 a = 随鸡()", 1, "是不是「随机」");
    wrong("令 a = (1 + 2", 1, "应该是「)」");
    wrong("律 f(a) { 返回 a }\n\nf(1, 2)", 3, "要 1 个值，这里给了 2 个");
    wrong("若 1 { 令 a = 1", 1, "少了一个「}」");
    wrong("令 a = \"开始", 1, "引号");
    wrong("跳出", 1, "循环");
    wrong("1 + 1", 1, "没有做任何事");
    wrong("令 a = 1 @ 2", 1, "看不懂「@」");
    breaks("令 a = 1\n令 b = a / 0", 2, "除以零");
    breaks("令 a = [1]\n\na[5] = 1", 3, "没有第 5");
    breaks("令 a = 空 + 1", 1, "空和数相加");
    breaks("令 a = 向量(1, 2) < 3", 1, "比不出大小");
    breaks("令 a = 根(-1)", 1, "平方根");
    breaks("令 a = 10\n当 真 { a *= 10 }", 2, "太大");
}
#[test] fn nothing_runs_away() {
    breaks("令 a = 0\n当 真 {\n a = 1 - a }", 3, "太久");
    breaks("律 f(n) { 返回 f(n + 1) }\n令 a = f(0)", 1, "没有尽头");
    breaks("令 a = []\n当 真 { 加入(a, [1, 2, 3]) }", 2, "");
    breaks("令 a = \"啊\"\n当 真 { a = a + a }", 2, "太长");
    breaks("令 a = []\n当 真 { 加入(a, 一列(20000, 0)) }", 2, "");
    // What is thrown away does not count.
    is("令 a = 空\n重复 1500 { a = 一列(300, 0) }\n令 b = 长(a)", "b", "300");
    // A broken program stays broken and quiet.
    let (p, mut m) = run("令 a = 1\n律 每刻() { a = a / 0 }");
    assert!(m.call(&p, &["每刻"], &[], &mut Quiet).is_none() && m.call(&p, &["每刻"], &[], &mut Quiet).is_none() && m.broken.as_ref().unwrap().line == 2);
}
#[test] fn a_running_program_can_be_put_back() {
    let src = "令 t = 0\n令 点们 = []\n令 自己 = []\n自己.它 = 自己\n清屏(夜)\n律 每刻() {\n t += 1\n 加入(点们, 向量(随机(128), 随机(128)))\n 若 长(点们) > 20 { 取走(点们, 0) }\n 遍历 p 于 点们 { 点(p.x, p.y, 1 + 随机(15)) }\n 说(\"第 \" + t + \" 刻\")\n}";
    let (p, mut m) = run(src);
    let step = |m: &mut Machine, n: usize| for _ in 0..n { m.refresh(); assert!(m.call(&p, &["每刻", "tick"], &[], &mut Quiet).is_some(), "{:?}", m.broken) };
    step(&mut m, 50);
    let mut w = Writer::new();
    m.save(&mut w);
    let kept = m.clone();
    let mut back = Machine::load(&mut Reader::new(&w.buf)).unwrap();
    assert_eq!((back.hash(), &back.screen, &back.said), (m.hash(), &m.screen, &m.said));
    step(&mut m, 70); step(&mut back, 70);
    assert_eq!(m.hash(), back.hash());
    assert_ne!(m.hash(), kept.hash());
    let mut again = kept.clone();
    step(&mut again, 70);
    assert_eq!(again.hash(), m.hash());
    for n in 0..w.buf.len() { let _ = Machine::load(&mut Reader::new(&w.buf[..n])); }
}
#[test] fn a_world_can_be_asked_and_changed() {
    struct Sky { mass: f64 }
    static API: [Api; 2] = [Api { name: "时", word: "time", takes: (0, 0), help: "" }, Api { name: "星", word: "star", takes: (1, 1), help: "" }];
    impl Host for Sky {
        fn api(&self) -> &'static [Api] { &API }
        fn call(&mut self, f: u16, a: &[Value], _: &mut Heap) -> Result<Value, String> { Ok(if f == 0 { Value::Num(12.0) } else { Value::Thing(vm::num(a, 0)? as u32) }) }
        fn get(&mut self, t: u32, n: &str) -> Result<Value, String> { if n == "质量" { Ok(Value::Num(self.mass * t as f64)) } else { Err("没有".into()) } }
        fn set(&mut self, _: u32, n: &str, v: &Value) -> Result<(), String> { if let ("质量", Value::Num(v)) = (n, v) { self.mass = *v } Ok(()) }
    }
    let p = compile("令 s = 星(3)\ns.质量 += 时\n令 a = star(2).质量", &API).unwrap();
    let (mut m, mut h) = (Machine::new(&p, 1), Sky { mass: 1.0 });
    m.begin(&p, &mut h);
    assert_eq!((&m.broken, h.mass, m.show(&m.globals[1])), (&None, 15.0, "30".into()));
}
#[test] fn the_little_screen() {
    let (_, m) = run("清屏(1)\n块(10, 20, 5, 3, 7)\n框(0, 0, 128, 128, 2)\n线(-1000, 64, 1000, 64, 8)\n圆(64, 100, 10, 10)\n圈(30, 90, 12, 4)\n图([\"8.8\", \".8.\"], 100, 10, 2)\n字(\"掌中 A\", 20, 40, 白)");
    let at = |x: usize, y: usize| m.screen[y * SCREEN + x];
    assert_eq!(m.broken, None);
    for (x, y, c) in [(5, 5, 1), (10, 20, 7), (14, 22, 7), (15, 22, 1), (0, 50, 2), (127, 127, 2), (77, 64, 8), (64, 100, 10), (30, 90, 1), (18, 90, 4), (100, 10, 8), (102, 10, 1), (103, 13, 8)] { assert_eq!(at(x, y), c, "{x} {y}") }
    assert!(m.screen[40 * SCREEN..56 * SCREEN].iter().filter(|c| **c == 7).count() > 60);
    // Drawing far outside is harmless.
    let (_, m) = run("线(-1e30, 5, 1e30, 6, 1)\n圆(1e30, 0, 1e30, 2)\n块(-1e30, -1e30, 1e30, 1e30, 3)\n字(\"很远\", 1e9, -1e9, 7)\n图([\"1\"], 1e18, 0, 4)");
    assert_eq!(m.broken, None);
}
#[test] fn nonsense_never_breaks_the_reader() {
    let words = ["令", "律", "若", "否则", "当", "从", "到", "步", "遍历", "于", "重复", "返回", "跳出", "继续", "甲", "乙", "丙", "每刻", "x", "(", ")", "[", "]", "{", "}", ",", ".", "=", "+=", "+", "-", "*", "/", "%", "^", "==", "<", "且", "或", "非", "1", "2", "0", "3.5", "\"字\"", "空", "真", "\n", "\n", "随机", "加入", "长", "向量", "取走", "字", "线", "一列", "文"];
    // Real programs with a few words lost, doubled or exchanged reach further than chance alone.
    let real = [
        "律 阶乘 ( n ) { 若 n <= 1 { 返回 1 } 返回 n * 阶乘 ( n - 1 ) } \n 令 甲 = 阶乘 ( 10 )",
        "令 甲 = [ 3 , 1 , 2 ] \n 加入 ( 甲 , 0.5 ) \n 甲 [ 1 ] = 7 \n 甲 . 名 = 向量 ( 1 , 2 ) \n 甲 . 名 . y += 5 \n 令 乙 = 甲 . 名 . y + 甲 [ - 1 ]",
        "令 乙 = 0 \n 从 甲 = 1 到 10 步 2 { 若 甲 % 3 == 0 且 非 假 { 继续 } 乙 += 甲 } \n 遍历 丙 于 [ 1 , [ 2 ] , \"字\" ] { 乙 = 乙 + \" \" + 丙 若 长 ( 乙 ) > 20 { 跳出 } }",
        "律 每刻 ( x ) { 当 x > 0 { x -= 1 重复 3 { 线 ( x , 2 , 3 , x , 5 ) } } 字 ( \"字\" , x , 0 , 7 ) } \n 每刻 ( 4 ) \n 令 甲 = 取走 ( 一列 ( 3 , 2 ) )",
    ].map(|s| s.split(' ').collect::<Vec<_>>());
    for s in &real { run(&s.join(" ")); }
    let mut r = Rng::new(3);
    let (mut good, mut ran) = (0, 0);
    for k in 0..60_000 {
        let s: Vec<&str> = if k % 4 == 0 { let n = 1 + r.below(12) as usize; (0..n).map(|_| *r.pick(&words)).collect() } else {
            let mut s = r.pick(&real).clone();
            for _ in 0..1 + r.below(3) { let i = r.below(s.len() as u32) as usize; match r.below(4) { 0 => { s.remove(i); } 1 => { let w = s[i]; s.insert(i, w) } 2 => s[i] = *r.pick(&words), _ => { let j = r.below(s.len() as u32) as usize; s.swap(i, j) } } }
            s
        };
        if let Ok(p) = compile(&s.join(" "), &[]) {
            good += 1;
            let mut m = Machine::new(&p, k);
            m.gas = 3000;
            m.begin(&p, &mut Quiet);
            if m.broken.is_none() { ran += 1 }
            let mut w = Writer::new();
            m.save(&mut w);
            assert_eq!(Machine::load(&mut Reader::new(&w.buf)).unwrap().hash(), m.hash());
        }
    }
    assert!(good > 1000 && ran > 500, "{good} {ran}");
}
#[test] fn speed_is_enough_for_a_moment() {
    // Not a promise about any telephone: it only catches a machine that has become many times slower.
    let (p, mut m) = run("令 n = 0\n律 每刻() { 从 i = 1 到 8000 { n = (n * 7 + i) % 1000003 } }");
    let t = std::time::Instant::now();
    for _ in 0..10 { m.refresh(); m.call(&p, &["每刻"], &[], &mut Quiet).unwrap(); }
    let used = 10.0 * (RATION - m.gas) as f64;
    let ns = t.elapsed().as_nanos() as f64 / used;
    println!("{ns:.1} ns a step");
    assert!(ns < 400.0, "{ns} ns a step");
}
#[test] fn a_vector_takes_its_place_among_names() {
    let (p, m) = run("令 a = 向量(1, 2, 3, 4)\n令 b = a * 2 - a\n令 c = b == a\n令 d = a[3]");
    assert_eq!((&m.globals[0], m.show(&m.globals[2]), m.show(&m.globals[3]), p.globals.len()), (&Value::Vec(v4(1.0, 2.0, 3.0, 4.0)), "真".into(), "4".into(), 4));
}
