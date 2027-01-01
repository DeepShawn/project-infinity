# 画中寄影 · 独立读信

## 从实物文件到每一处分支

[Rust 示例](../../../game/examples/inkwalk/duet.rs)走进每一张双笔画，出题前故意让白点错走一步，只寄红环。另一位玩家打开题面，在另一层接光，发回完整解法。把同一封回信在每个尚未结束的时刻拆开，分别尝试 32 种落点，记录哪几种还能完成两次会面。

[Python 检查器](../../../benchmarks/duet.py)解开真正的压缩信封，按画纸独立重建路网和两次约定。它检查接手后的每一位可行掩码，也检查收到的白点是否曾漏接。实验可从仓库根目录重跑。

```sh
cargo run --locked --quiet -p inf-game --example inkwalk -- --duet \
  | python3 -B benchmarks/duet.py \
  | diff -u docs/benchmark/duet-0.54.0/forks.json -
python3 -B -m unittest discover -s tests -p 'test_duet.py'
```

| [测量项](forks.json) | 数量 |
| --- | ---: |
| 386 张图，各试 0、1、41 次入口折返 | 1,158 局 |
| 题和解法 | 2,316 封 |
| 可接手位置 | 22,673 拍 |
| 枚举落点 | 725,536 次 |
| 仍能通关的选择 | 55,804 次 |
| 有不止一种选择的位置 | 13,385 拍 |
| 实验中最长的压缩文件 | 577 字节 |

这批样本覆盖特定画纸和折返次数。577 字节是实测最大值，其他画纸可能压成更长的文件。

## 一条可以亲手重走的分支

[Wiki](../../../platforms/web/wiki.html#duet)中双星回信的第一次接光在第 4 拍。把终点前的两次等待挪到这里。第 5、6 拍会和朋友隔纸相望，第 6 至 9 拍的平面格距依次为 1、2、2、1。第 10 拍两条路都抵达 31 号格，接住青光。实验室「画中寄影」从两条实路算出这些距离，Rust 与 Wasm 在该样本上同为 `e19ba3ec33f5fc3b`。

独立检查两封实际导出的信时，将文件路径放在命令后面。只寄题的文件不会包含白点路程。

```sh
python3 -B benchmarks/duet.py shadow.infinity reply.infinity
```
