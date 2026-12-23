本次测试的仓库commit id是`a952a16`

# 对2026-12-23的内容检查

我先运行了
`svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --output 2026-12-23/AB-width-default.svg --label-fontfamily Arial --labels AUTO`
`svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --output 2026-12-23/AB-width-2000.svg --label-fontfamily Arial --labels AUTO --width 2000`
`svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --output 2026-12-23/AB-width-8000.svg --label-fontfamily Arial --labels AUTO --width 8000`
`svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --output 2026-12-23/AB-margin-10.svg --label-fontfamily Arial --labels AUTO --plot-margin 10`
`svg_grid plot-grid --input raw/pandamap_ALB_A.svg --input raw/pandamap_ALB_B.svg --output 2026-12-23/AB-margin-no-value.svg --label-fontfamily Arial --labels AUTO --plot-margin`
## 异常全黑`<rect>`修好了
我直接inkscape打开，确认了确实没了，只剩下一个白底，但是这个是我故意留下的。所以就是修好了

## svg_grid输出的组图svg格式混乱解决了

我vscode以xml打开，完全符合我上次的规划。修好了

## svg_grid对svg的文字处理修好了

我比较了默认，2000，8000三种width，视觉上字体的相对大小没啥变化，应该是符合上次的规划的，修好了。

## --plot-margin可优化为输入画布长宽的百分比确实做了

我试了margin给10，确实没问题

## --plot-margin不跟多少值和直接不给这个参数可以默认值确实做了

我试了确实没问题
