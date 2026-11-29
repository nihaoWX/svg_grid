
本次测试对应的仓库commit id是`3eae74e`

本次测试的pandamap的图跟2026-11-20的是一样的

# 验证上次2026-11-20的东西修好了没

## 自动convert已修，然后就是convert后的特殊文字（实际上是文字转曲）视觉上正常
我直接运行`svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --input raw/pandamap_ALB_C.svg --input raw/pandamap_ALB_D.svg --input raw/pandamap_BACE1_A.svg --output 2026-11-29/pandamap_ABCDE.svg --width 4000`
没啥问题，看起来自动convert了并且文字转曲正常了
我是怎么发现是文字转曲的，我直接打开inkscape发现里面这个看似是文字的东西实际上代码是类似
```svg
   </g>
   <g id="text_2">
    <path d="M 664.937579 311.123405 
L 661.70461 311.123405 
L 661.194141 312.584342 
L 659.114454 312.584342 
以下不复制了很长
```

## ncol排版正常了
我直接运行`svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --input raw/pandamap_ALB_C.svg --input raw/pandamap_ALB_D.svg --input raw/pandamap_BACE1_A.svg --output 2026-11-29/pandamap_ABCDE_ncol_tests.svg --width 4000 --ncol 2`
排版没啥问题

# 本次测试内容

## 异常全黑<rect>和我的一次误判

我运行了
`svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --output 2026-11-29/pandamap_AB.svg --width 2000 --ncol 2`
`svg_grid plot-grid --input raw/pandamap_ALB_C.svg --input raw/pandamap_ALB_D.svg --input raw/pandamap_BACE1_A.svg --output 2026-11-29/pandamap_CDE.svg --width 2000 --ncol 3`
`svg_grid plot-grid --input /home/nihao/bioagentforge/tools/svg_grid/tests/user_tests/2026-11-29/pandamap_AB.svg --input /home/nihao/bioagentforge/tools/svg_grid/tests/user_tests/2026-11-29/pandamap_CDE.svg --output 2026-11-29/pandamap_AB-CDE.svg --width 2000 --ncol 1`
最终的结果我发现下面的CDE的‘非标题图例‘文字被拉伸了，也就是说很奇怪，有些文字还是保持不拉伸，有些会被拉伸，我在inkscape内查看了这些配体的文字，发现它确实就是text对象，很奇怪。然后我突然想起来这些文字就是我上面提到的文字转曲，所以说它们本质上是图形，所以说：svg_grid的行为还是正确的
然后我用inkscape打开了pandamap_AB-CDE.svg，我发现了一些藏在后方的异常rect，虽然它们不影响视觉效果，但是有必要告知一下多余生成了一些东西，这些异常rect是rect765，rect1424，rect763，rect1150，这4个全黑rect藏在了CDE的下方，而AB下方是干净的，不过它们不影响视觉效果，是刚好藏完了在图层下方。

然后我又跑了
`svg_grid plot-grid --input /home/nihao/bioagentforge/tools/svg_grid/tests/user_tests/2026-11-29/pandamap_AB.svg --input /home/nihao/bioagentforge/tools/svg_grid/tests/user_tests/2026-11-29/pandamap_CDE.svg --output 2026-11-29/pandamap_AB-CDE_relheights.svg --width 2000 --ncol 1 --rel-heights 4,1`
问题跟上面是一样的

这次这个文字转曲我感觉可以做成一个特殊警告，因为这个东西视觉上和文字完全一致，但是呢对我们组图的时候图片会拉伸害处比较大，因为一般来说agent可能会先入为主以为这个看似是文字的东西怎么被拉伸了，会以为是svg_grid的bug，但实际上不是
我推荐两种解决思路，不过我推荐第一种，因为走第二种相当于限定死只要遇到文字转曲就无能为力了
1. svg_grid的convert尝试增加文字转曲的识别加自动转为正常的<text>，不过这个看起来有点难(需要OCR，成本暴增)。
2. svg_grid的convert不做文字转曲识别和转化，纯增加警告（但是仍需做识别本svg有文字转曲），告诉agent这批input的图里哪些图是含文字转曲的
3. 完全不做任何东西，纯在skill里说本svg_grid无法处理文字转曲，让模型遇到文字异常拉伸可以考虑文字转曲。
