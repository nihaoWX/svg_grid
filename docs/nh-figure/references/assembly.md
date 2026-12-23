# WORKFLOW

- 1. 组图
- 2. 模型视觉确认

# 组图

使用本skill依赖的`svg_grid`组图。`svg_grid`围绕svg格式，在不同编程语言（R/python等）的经典绘图库下（如ggplot/matplotlib）具有通用性，因为只需要将图作为svg格式输出即可实现不同绘图库的图混合组图，并可实现所有图的元素自由调整。

## svg_grid的核心参数和用法

`svg_grid`遵循网格组图，部分参数很类似于R语言里的cowplot的plot_grid函数。以下只讲核心的subcommand和option，如有必要再`svg_grid --help`。
subcommands: `plot-grid`和`convert`是核心。其中`plot-grid`是组图核心，`convert`能将不同绘图库输出的svg转化为一种标准形式，在`plot-grid`时会自动转换，因此无需手动进行`convert`。
options: 以下只讲`plot-grid`的。
- `--input <path>`: 输入一个svg或png，允许输入多个例如`svg_grid plot-grid --input fig1.svg --input fig2.svg`，允许输入空对象`--input none`/`--input null`，这些空对象会占一个panel，视觉上是完全空白.
- `--output <path>`: 输出svg格式组图成品
- `--width <pt>`: output的宽度，默认1200
- `--height <pt>|auto`: output的高度，如果不给这个参数就为`auto`，意思是自动根据panel计算。
- `--nrow <n>`: 输入多个panel时指定网格组图的行数
- `--ncol <n>`: 同理，指定列数。同时缺`--nrow`和`--ncol`时会自动采取接近正方形的布局`cols = ceil(sqrt(inputs)), rows = ceil(inputs/cols)`。
- `--rel-widths <list>`: 指定每行每个panel的占比，`<list>`的数字顺序与`--input`的一致，如果输入`--rel-width 1,2,3`，和按顺序`--input`了fig1，fig2，fig3，那么这三张图的宽度比值会是1:2:3。如果缺此参数，默认都是1
- `--rel-height <list>`: 同理，这个是高度。默认都是1
- `--plot-margin <all>|<top,right,bottom,left>`: output图的外围白边留多少，不算`--label`的，并且margin可以累积，不给此参数和直接输入`--plot-margin`不跟值都是默认。`--plot-margin`的值是百分比而不是硬值。比如默认是4边都1.2%，意思就是假设最后组出来的大图的width是4000，height是2000，那么就左右两边的白边留`4000*0.012=48`, 上下两边`2000*0.012=24`。当指定左右上下时那就同理计算即可。
- `--labels A,B,... | auto | AUTO`: 如果输入`A,B,...`的话，按照左到右，上到下的顺序给每个panel的左上角加上ABCD。如果给`--label auto`就会自动给小写的abcd，如果给`--labels AUTO`就会给大写的ABCD。如果只给一个`--labels`后面不跟值，那么就自动按顺序加大写的ABCD。`--labels none`或者直接不给`--labels`就是不加ABCD或abcd。
- `--labels-sizes <auto>|<pt>`: 就是label的大小，不给此参数默认或`--labels-sizes auto`，字体大小为2.7%的width。
- `--label-fontfamily <list>`: CSS family list, 缺此参数默认Arial, 当输入带空格的字体名称需要加引号例如`--label-fontfamily 'Times New Roman'`。这里输入list的原因就是这代表回退链，第一个可用者生效。
- `--label-fontface <face>`: 默认加粗即`bold`
- `--list-fonts`: 列出本地`svg_grid`数据根的`--labels`的字体，数据根里面会装一些字体，win在`%USERPROFILE%/svg_grid/fontlib`，linux在`<home>/svg_grid/fontlib`。
- `--verbose`: `svg_grid`默认省略一些无关紧要的返回，正常情况下不需要加这个参数，加上这个参数会全量返回。

## svg_grid组图核心概念和组图逻辑

以下简单讲解`svg_grid`的设计理念帮助模型理解，不是让模型手动遵循这些原则，因为`svg_grid`已经做好并符合以下理念。

### 网格组图，尽量填满式组图，组合图

以下展示经典组图现实场景例子，方便我后续解释东西，后续我将只说`5个散图经典例子`，散图=上面说的panel。
- 5个散图经典例子1：A, B, C, D, E。A和B和C横向组合为AB组合图，然后D，E横向组合为DE组合图，然后ABC和DE上下组合形成ABCDE(共5格无NULL)最终5散图的组图结果。 
- 5个散图经典例子2：A, B, C, D, E。A和B和C横向组合为ABC组合图，然后D，E，NULL横向组合为DE组合图，然后ABC和DE上下组合形成ABCDE(共6格有NULL)最终5散图的组图结果。

- 网格组图：单次`svg_grid plot-grid`是在一个二维网格里放图。
- 尽量填满例子1：比如这边有一个2*3的网格，横向画布，单次`plot-grid`不允许A占左边4格B只占右边其中一格空出一格等类似情况（空也就是的意思是没有东西，不是指`--input null`。
- 尽量填满重在声明：这个`--input null`重在声明这里是空填充（尽管代码层面上这里确实就是没东西），我们的尽量填满指的是`svg_grid plot-grid`不应该在没有声明用`null`的情况下空出一格，如果声明了，那就没问题。
- 尽量填满例子2：比如说`5个散图经典例子1`，你可以上面3格下面2格，视觉上是上面3个图与下方2个图等宽，实际上它本质上还是符合网格组图的（先上3格下2格，两个组合图上下组合即可）。也可以`5个散图经典例子2`，其中一个是`null`。
- `svg_grid plot-grid`允许组已经被组过的图（组合图）：例如散图A和B已经组成了一个整体AB，那么它将被视为一个整体，整体的意思就是它被视为单个图，允许与其他图组合。

### 组图逻辑

- 介绍：假设这里有一个竖放的A4比例的画布，分割为长4格宽3格的网格，然后将最下方一行变成2格。再从上到下，左到右编号1-11。
- 版面：现在想要组一个A占左上角4格（编号1，2，4，5），B右上角一格（编号3），C右上角一格但在B的正下方（编号6），DEF在中间一行横向（编号789），GH在最下方一行（编号10，11）。
- 网格允许非常规：这里例子我特意举了一个复杂的，可以看到这个网格并不是完全规则的，上半部分是规则的9宫格，但是最下方一行只有2格。
- 最小步骤组图顺序：B，C先纵向组形成BC组合图；D，E，F横向组形成DEF组合图；G，H横向组形成GH组合图；A，BC组合图横向组合形成ABC组合图；ABC组合图，DEF组合图，GH组合图3者纵向组合最终成品图。
- 上面这个组图顺序的核心就是理解我的顺序分配，A虽然是第一个顺序，但是因为它横跨了2行2列，因此没办法做到A先和B或者C先组到一起然后留空一个角落然后让另一方进来，比如你想A和B先组为一个整体（此时占了编号12345，6是空的），然后让C在下一个填到6，很明显这个不符合填满式组图，是不合法的。

## 组图风格

`svg_grid`允许用户自己自定义组图风格同时官方也提供了默认的组图风格，可以通过`svg_grid style --list-assembly-style`查看每个风格的简介，然后运行`svg_grid style --view-assembly-style <name>`查看具体组图风格的规则是什么，用户没说那就默认用`default`

## 流程

要组的图多，要整理的多就派子agent
- 1. 准备svg/png格式的图：每个 panel 单独svg/png，最好是svg，实在不行就png，`svg_grid`可以混合svg，png组图，但是用png就丧失了可调整性。
- 2. 确认组图风格：运行`svg_grid style --list-assembly-style`后按需运行`svg_grid style --view-assembly-style <name>`查看具体组图风格。
- 3. 组图: 参考上述

# 模型视觉确认

- 是否符合用户要求
- 是否有某些地方太空或留白太宽
- 应该占多个网格的图太小，比如某些图的字特别多又很小，那么这种考虑占的网格多一些。最终视觉上的大图这个panel会大
