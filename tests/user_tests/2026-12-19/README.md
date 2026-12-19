本次测试的仓库commit id是`aeefdaf`

# 对2026-11-19的内容检查

## 异常全黑`<rect>`没修好
我对`AB-width-2000.svg`手动删了那些多余的`<rect>`, 在`AB-width-2000-del-rect.svg`，但是我不仅删了那些藏在图层最底的全黑`<rect>`，实际上还有个白的`<rect>`，它藏在最后面，大小刚好就是整个大图的大小，也就是说它在充当画布，然而svg本身就有一个全白画布。

# svg_grid输出的组图svg格式混乱

我在上面手动删`<rect>`的时候是直接打开纯文本编辑的，但是我发现里面的结构和很混乱，混乱体现在里面的缩进很乱不直观，我建议至少我们svg_grid加上去的的内容是缩进整洁的，比如`<g>`，有些在一行的最末尾有些在一行的开始，我建议直接全部都在一行的开始，其他的比如我们自己加的labels，对应`<text>`也是很混乱。同时我怀疑嵌套也是混乱的但是软件显示的关系却没问题，可能是兼容也可能是我看错了。

总之我用vscode当作xml打开，点击收起并展开那个结构根本是不对的，比如我点击line1的`<svg>`左侧的收起，预期应该是全部收起来，但实际上只收到了line721，也就是说在vscode的眼里(vscode可能是看缩进关系)，line1-721（722line无缩进直接是`</g><text data-svg-grid-label="0" data-scale="position"...`，这可能就是vscode认错的原因）算一个小部分，但实际上`<svg>`应该和最末尾的`</svg>`配对才对。其他的地方也同理，感觉特别混乱。因此我上面说inkscape或者是浏览器应该是留了兼容。

总之我建议，svg_grid自己增添的东西，处理的嵌套，起码应该做到单靠缩进就能清晰知道嵌套关系，不然会特别混乱，那些svg散图本身就随意，但是起码我们给这个散图svg外层的`<g>`包装是清晰缩进的。

# svg_grid对svg的文字处理有待提升

有些svg因为本身的问题，不给`--width`会出现问题，例如
`svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --output 2026-12-19/AB-width-default.svg --label-fontfamily Arial --labels AUTO`
`svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --output 2026-12-19/AB-width-2000.svg --label-fontfamily Arial --labels AUTO --width 2000`
可以发现不给`--width`的那个，图例里面的字都直接超出方框了，同时对比两个svg，会发标题的占比会随着`--width`变化，但是其他纯图形就没有，注意那个蛋白质那些残基不是文字而是文字转曲，本质是图形。
所以说svg_grid可能本身没有动文字也就是`<text>`的缩放。预期行为应该是svg_grid怎么放缩svg在视觉上是差不多的，就像是一张图片那种放缩一样。

# --plot-margin可优化为输入画布长宽的百分比

目前这个版本的plot-margin是默认24，但是很多画布的尺寸很大或者很小，如果很大还是默认的plot-margin，组出来的图的labels会很贴边，例如以下的例子：
`svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --output 2026-12-19/AB-margin24.svg --label-fontfamily Arial --labels AUTO --plot-margin 24 --width 2000`
`svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --output 2026-12-19/AB-margin50.svg --label-fontfamily Arial --labels AUTO --plot-margin 50 --width 2000`
所以我直接一步到位，将它改为百分比而不是硬值。比如默认是4边都1.2%，意思就是假设最后组出来的大图的width是4000，height是2000，那么就左右两边的白边留`4000*0.012=48`, 上下两边`2000*0.012=24`。当指定左右上下时那就同理计算即可。

# --plot-margin不跟多少值和直接不给这个参数可以默认值

现在只给一个`--plot-margin`不跟数字会报错，直接不给`--plot-margin`的话倒是正常默认
nihao@LAPTOP-1UO5O1SF:~/bioagentforge/tools/svg_grid/tests/user_tests$ svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --output 2026-12-19/AB.svg --label-fontfamily Arial --labels AUTO --plot-margin --width 2000
svg_grid: missing value for --plot-margin (run `svg_grid --help` for usage)
