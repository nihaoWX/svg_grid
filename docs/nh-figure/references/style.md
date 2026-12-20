# subcommand `style`

允许用户储存和查看不同的组图/出图+调图（出图和调图实际上共用）风格。实际上这个功能只是储存不同的提示词而已。本skill会初始内置一些风格参考，当然用户可以定义和储存自己的风格。
这些提示词作为md直接储存在数据根，组图对应`assembly/`，出图/调图对应`draw/`。例如`svg_grid/style/draw/default.md`(这个是我们内置的默认风格)，`svg_grid/style/draw/style1.md`（这里随便起什么名字都行，style1只是一个示例）。同理`assembly/`就是`svg_grid/style/assembly/default.md`。

# `draw/`和`assembly/`储存的md有格式要求

md的开头必须符合
```markdown
---
name: xxx
description: xxx
---
```

# `--list-assembly-style`/`--list-draw-style`

运行后现场读取（好处就是实时刷新，想增改删style直接去数据根操作md就行）并直接列出当前在`svg_grid/style/{assembly/, draw/}`数据根的可用风格，但是只显示`name`和`description`。

# `--view-assembly-style <name>`/`--view-draw-style <name>`

直接全量返回对应名称的md的内容。

# 怎么增改删style

增加就直接把md放到数据根的`assembly/`或`draw/`，修改也是直接修改，删除也是直接删，做完上述增/改/删后再运行`--list-assembly-style`和`--list-draw-style`检查删除后的加载情况和增/改后的md格式是否符合要求。
