# 界面图的来源

没有使用别处的图片。所有图都由本项目的工具做出，提示词在 `tools/ui/tiles.json` 里。

| 文件 | 怎样得来 |
| --- | --- |
| `kit.webp` | 底板、按钮、条、卡框和职业徽记，`tools/ui/kit.py` 用代码画出 |
| `tiles.mips.webp` | 技能、羁绊、装备、奇遇、永久训练和按钮的图，FLUX.2 klein 4B（Apache-2.0）绘制，`tools/ui/tiles.py` 去底、统一光线并拼成一张 |
| `portraits/` | 十二位指挥官，FLUX.2 klein 4B 以各自的人物图为参考绘制 |
| `places/` | 六座关门，取自各场景的画（`assets/places`） |

场景和人物的做法见 `docs/art.md`。人形动作改自 [Mesh2Motion](https://github.com/Mesh2Motion/mesh2motion-app)（CC0）。
