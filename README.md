# Rogue Commander

守住一座关门二十五分钟。用 Bevy 0.19 写的守门肉鸽：玩家走位、闪避、选牌、决定冒哪些险，普攻、技能、召唤物、终结技和城墙自己作战。桌面、浏览器和 Android 同一套代码，英文与简体中文。

一条长路上有六座关门，每座是一幅手绘的地方；十二位指挥官，三十二种技能，五位首领，三处路旁的巢穴。规则见[玩法设计](docs/game-design.md)，还没有做到的事见[验收](docs/release-readiness.md)。

## 运行

```sh
nix develop
cargo run
```

`ROGUE_COMMANDER_LANG=zh-CN` 和 `ROGUE_COMMANDER_SEED=0xA11CE` 固定语言和随机种子。

## 操作

WASD 或方向键走动，空格或 Shift 闪避，G 技能牌，F 羁绊牌，数字键选牌，T 倍速，Esc 暂停，F11 全屏。触屏和手柄也能完成一局，完整表格见[输入](docs/controller-input.md)。每一波开始时自动记录，关掉以后可以从那里继续。

## 构建与检查

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --lib
python3 -m unittest discover -s tools -p 'test_*.py'
```

看一眼真正的游戏，不需要窗口：

```sh
cargo run --bin capture -- out/ 'size 1280x720; auto; wait 60; shot one; film fight 30'
```

量一量难度：`tools/balance.py`，方法和结果见[平衡](docs/combat-balance.md)。

- 浏览器：`scripts/build-wasm.sh`，写到 `dist/`，需要 `wasm-bindgen-cli` 0.2.126。菜单、战斗和每座关门是各自的下载包，内容不变就不重新下载。`main` 分支由 GitHub Actions 发布。
- Linux 桌面包：[桌面发行](docs/desktop-release.md)。
- Android：`tools/build_android.sh`。

## 文档

- [玩法设计](docs/game-design.md)、[平衡](docs/combat-balance.md)、[地图交互原则](docs/map-interaction-principles.md)、[输入](docs/controller-input.md)
- [画面怎样做](docs/art.md)、[声音怎样做](docs/audio.md)
- 玩法参考的核实记录：[刀塔指挥家](docs/dota-commander-reference.md)、[研究笔记](docs/research-notes.md)

## 素材来源

画面由本项目生成：图片用 FLUX.2 klein 4B 和 Z-Image Turbo（Apache-2.0），模型用 TRELLIS.2（MIT）和 Blender，人形动作改自 Mesh2Motion（CC0）。声音由 `tools/audio` 合成，混入注明来源的录音。逐项记录：[界面图](assets/ui/SOURCES.md)、[声音](assets/audio/SOURCES.md)、[字体](assets/fonts/SOURCE.md)、[Rust 依赖许可](licenses/rust/)。
