# Linux 桌面包

`tools/build_desktop_linux.sh` 在固定的 Steam Runtime 3（sniper）镜像里编译，`tools/package_desktop.py` 把程序、`assets`、玩家说明和 Rust 依赖许可收成一个目录和一个压缩包，并写出每个文件的 SHA-256。缺少许可时打包失败；开发包可以加 `--allow-missing-licenses`。

```sh
tools/build_desktop_linux.sh
python3 tools/package_desktop.py --help
python3 -m unittest tools/test_package_desktop.py
```

玩家说明是 [DESKTOP_PLAYER_README.md](DESKTOP_PLAYER_README.md)。换画面和规则之后还没有重新打过包，见[验收](release-readiness.md)。
