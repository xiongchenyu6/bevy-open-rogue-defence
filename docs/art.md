# 画面怎样做

一个方向贯穿所有画面：**一条长路上的六座关门，每座都是一幅暖色主光下的手绘，里面的立体人物带着同样的颜料、墨线和当地的光。** 敌人是暗色的身体加炽热的橙光，我方明亮、每个职业一种颜色，召唤物带青色，战利品是金色，地上的危险是红橙色。界面是墨色底板、青铜细线和手绘图块。

## 场景（`assets/places/<关门>/`）

一个场景是铺在一个四边形上的画，从固定的平行镜头看（偏航 30°，俯角 42°），33 × 20.6 米，4096 × 2560 像素。它写出真实深度，所以人物会走到护墙和塔的后面，影子也落在画上。

| 文件 | 内容 |
| --- | --- |
| `plate.mips.webp` | 画 |
| `gate.mips.webp` | 开裂、破损和倒塌的城门，叠在画上 |
| `height.webp` | 每个像素的高度 |
| `aux.webp` | 哪里是水、什么会摇动、画里的太阳照到哪里 |
| `place.json` | 镜头、光、灯、巢穴、路上的光、空中飘的东西 |

各处布局相同，因为规则相同：路半宽 4.9 米，门在 x −5.2，巢穴在护墙外 x 2.2 / 7.3 / 12.4，外塔在 x 17。`tools/world/fort.py` 造共同的部分，`kit.py` 是石、木、植物和水，`places/<关门>.py` 是地方本身，`<关门>.json` 是它的描述和光。

```sh
blender -b -P tools/world/place.py -- <关门> <raw> --draft          # 先看一眼
blender -b -P tools/world/place.py -- <关门> <raw> --samples 64     # 四种城门状态、颜色和数据
python tools/world/paint.py <关门> <raw> <work> --out <out>         # 在渲染上作画，写出上面的文件
```

`paint.py` 通过 `$PAINTER` 调用图像模型，通过 `$ENLARGER` 放大（用的是 FLUX.2 klein 4B 和 Real-ESRGAN）。它一块一块地画在渲染图上，每条边都留在规则要它在的地方。Blender 里的名字有含义：`water…` 流动，`water_fall…` 落下，`tree`、`grass`、`reed`、`banner`、`tent` 摇动。

## 人物（`assets/figures/`）

`<名字>.fig` 是网格、骨架和动作，`<名字>.mips.webp` 是皮肤，其中的透明度表示哪里自己发光。所有人形共用 `human.clips` 的动作（来自 Mesh2Motion，CC0）。谁长什么样、怎样动，都在 `src/game/figures/cast.rs` 的表里；换一身颜色的亲族用 `.kin(身体, 颜色)`。

1. 画一张人物图（FLUX.2 klein 4B），做成模型（TRELLIS.2）。
2. `tools/cast/thin.py` 焊接并减面，不撕裂表皮。人形套上共同骨架；`tools/cast/beast.py` 按 `beasts.json` 里的关节给兽造骨架、权重和动作。
3. `tools/cast/weapons.py` 用代码造出手里的武器，`props.py` 造弩炮和战旗。
4. `tools/cast/fig.py figure` 打包。每个人物的选项写在 `tools/cast/pack.txt`：`--weapon 武器 手`、`--glow 颜色:范围` 标出发光处、`--grade 暗,中,亮` 给灰暗的皮肤换一套颜色、`--eyes` 点亮眼睛、`--clips` 带自己的动作，`@秒` 是命中的时刻。

路上的敌人约 5 000 面、512 像素皮肤，指挥官和首领 10 000 到 13 000 面、768 像素。`src/game/figures` 在处理器上算骨骼，用一张纹理交给着色器，几百个人物共用很少的绘制调用。

## 效果

`src/game/fx` 把短暂的东西画成一个网格里的四边形（`Mote`）和另一个网格里的小实体（`Chip`）。爆发、水花、烟和火是影片图集（`assets/fx/books.webp`，由 `tools/fx/books.py` 生成）。命中、爆炸、冲击环和地面警示的配方在 `fx/recipes.rs`；警示的形状永远等于攻击的形状。

## 界面

- `assets/ui/kit.webp` + `kit.json`：底板、按钮、条和卡框，由 `tools/ui/kit.py` 画出。
- 每种框的边有多厚、角切去多少，也写在 `kit.json` 里；框里的留白一律用 `Frame::room`。测试台 `src/game/kit/bench.rs` 在七种窗口、两种语言里量每一页的字离画出来的边有多远，并把鼠标放到每个图标上，看说明有没有盖住别的选择。
- `assets/ui/tiles.mips.webp` + `tiles.json`：卡牌和按钮上的每幅图，一格一幅。内容写在 `tools/ui/tiles.json`；`tools/ui/tiles.py list` 写出提示词，`pack` 把图放进图集。
- `assets/ui/portraits/<指挥官>.webp`：指挥官。
- `assets/ui/places/<关门>.mips.webp`：每道关门前，一位指挥官迎战来犯者；由 `tools/world/stills.sh` 用 `viewer` 拍下。
- `assets/fonts/text.ttf`、`title.ttf`：只含游戏用到的字。改了玩家看到的文字后运行 `tools/ui/font.py`，有测试会指出缺的字。

## 看一看

```sh
cargo run --bin viewer  -- out/ cast:stone_warden,rift_sapper 120 10            # 人物、效果（fx、warn）、gate:2
cargo run --bin capture -- out/ 'size 844x390; touch; auto; wait 60; shot one'  # 真正的游戏，自己玩
```

两者都不需要窗口。`capture` 不带参数时打印它懂的词。
