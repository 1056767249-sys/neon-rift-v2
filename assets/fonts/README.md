# 中文像素字体

`ui_atlas.png` 由 **GNU Unifont 16.0.04** 生成，只包含本游戏界面实际使用的字符。

- 上游：https://unifoundry.com/unifont/
- 许可证：SIL Open Font License 1.1（见 `OFL.txt`）
- 生成方式：Pillow 以 16px 渲染，按 16×16 单元打包为 PNG 图集，并做 1-bit 阈值处理
- 运行时不加载 TTF，只加载嵌入二进制的图集 PNG

修改界面文案后，需要重新生成字符集，否则新增汉字会显示为空白。
