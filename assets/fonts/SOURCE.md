# Fonts

`text.ttf` and `title.ttf` are the two faces of the game and its web page, made by `tools/ui/font.py`:
Latin letters and figures from Alegreya Sans and Alegreya, Chinese from Noto Sans SC and Noto Serif SC,
cut down to the characters of the player-facing sources listed in `localization.rs`
(`PLAYER_FACING_SOURCES`). After changing what the player reads, make them again; a library test names
every character that is missing.

All four are under the SIL Open Font License 1.1 (`OFL.txt`) and come from `google/fonts`, commit
`2796410152d4f9524b68ed46e69c1b60f8e0f7c3`, folder `ofl`:

| File | SHA-256 |
| --- | --- |
| `alegreyasans/AlegreyaSans-Medium.ttf` | `4b89fe7804fd1485ec2757795a53ffdb66e1206dd56f844c2d72b3c944815b43` |
| `alegreya/Alegreya[wght].ttf` | `ba5564634b93a8f8ba57b48cd4f1ae7417d2b4656fbac779028679b00de3cf12` |
| `notosanssc/NotoSansSC[wght].ttf` | `a3041811a78c361b1de50f953c805e0244951c21c5bd412f7232ef0d899af0da` |
| `notoserifsc/NotoSerifSC[wght].ttf` | `050080d9255a86808f2945bffac582b31ef32bc36411ce29563b4961670c66f9` |

```sh
uv run --no-project --with fonttools==4.63.0 tools/ui/font.py <folder with these four files>
```
