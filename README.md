# ICnana 

> 面向竞赛编程（OI / ACM）的一体化桌面刷题工具

## 现在能做什么
- 内部 cpp IDE，语法检查实时标波浪线，样例绑定文件、切换不丢
- 接 Competitive Companion，浏览器上点一下就把题目和样例拉进来
- 题面渲染完整：表格、公式、原始 HTML、等宽样例块，还能**导入本地 Markdown** 当题面
- 题面可**一键 AI 翻译**（默认预填 DeepSeek），译文缓存到本地，第二次看不再花钱
- 按 url 自动归档到 OJ 分组，另有「收藏」与自建集合
- 交互题自测：testlib / 普通交互器 / 手敲输入扮演交互器
- **通讯题自测**：两份选手程序互相对跑，能识别死锁
- 本地评测：时间限制读题目元数据，Windows 强制内存限制，每例显示耗时与峰值内存
- 界面可换肤：壁纸、玻璃面板、圆角、代码配色、自绘标题栏

### 接下来打算实现的有
- **1.2.0 剩余**：从 URL 直接拉题（CC 不认的站也能进）、样例数据生成器、对拍
- OJ 适配做成插件（丢一个 json 就能加新 OJ）
- 多角色通讯（N>2）：现在只支持两份程序对跑
- 有历史题目的查询；把代码提交到 OJ 并取回结果
- 若是可以，将 Competitive Companion 内置到 ICnana 中

## 安装与数据
- **Windows**：安装包内置 GCC（MinGW 15），装完即用；首次启动解压工具链到程序目录，约 500MB、20–40 秒
- **Linux / macOS**：依赖系统 `g++`（deb / rpm 会声明依赖，装包时自动带上）

题目、样例、收藏夹的位置取决于安装目录能不能写：

- 装到可写目录（安装时自己选的、或解压版）→ 数据在程序旁边，`workspace/` 和 `toolchain/`，整个文件夹可拷走
- 装到只读目录（`Program Files`、`/usr/lib`）→ 回落到系统数据目录：Windows `%APPDATA%\com.icnana\workspace`，Linux `~/.local/share/com.icnana/workspace`

设置页的「存储」一栏会显示当前实际路径。老版本留在启动目录旁边的 `../workspace` 会在第一次启动时自动迁移。

## 搭配 Competitive Companion 使用（这个插件是必要的）
[Competitive Companion](https://github.com/jmerle/competitive-companion) 是一个浏览器插件，可以直接从 OJ 题目页发送样例数据。

配置方式：
1. 安装插件（[Chrome](https://chromewebstore.google.com/detail/competitive-companion/cjnmckjndlpiamhfimnnjmnckgghkjbl) / [Firefox](https://addons.mozilla.org/en-US/firefox/addon/competitive-companion/)）
2. 插件设置 → Custom port → 填写 `10043`
3. 在题目页点击插件图标(一个➕)，ICnana 将自动填入题目与样例

支持：Codeforces / 洛谷 / AtCoder / 牛客（只有样例）/ 其他主流 OJ（开了 AI 解析后任意 OJ 都能拉题面）

## AI 设置（可选）

设置 → AI 里填三项：Base URL、模型、API Key。默认预填 DeepSeek（`https://api.deepseek.com/v1` + `deepseek-chat`），换别家只改这两项：

| 服务 | Base URL |
|---|---|
| 通义千问 | `https://dashscope.aliyuncs.com/compatible-mode/v1` |
| OpenAI | `https://api.openai.com/v1` |
| 本地 Ollama | `http://127.0.0.1:11434/v1` |

两个用途：

- **翻译题面**：题目描述页点「翻译成中文 / English」，译文存成 `question.zh.md` / `question.en.md`，同一道题再打开不再调 API
- **解析题面**：打开「拉题时用 AI 解析题面」后，抓到的原始页面交给模型转 Markdown——页面改版、没写过的 OJ 都能出题面。关闭则走内置解析器（免费、离线可用）

API Key 只存在本机设置里，调用时随请求传给后端，不写进仓库或题目文件。**开启 AI 解析意味着题面 HTML 会发给所选服务商**，介意就别开。

---

## 工作区文件格式：
```
  workspace
    |--collections.json     （收藏夹索引，只存题目文件夹名）
    |--.code_template.cpp   （新建文件用的代码模板）
    |--.wsindex.json        （扫描缓存，可删，会自动重建）
    |--题目文件夹/
        |--cases.json       （样例：输入 / 输出 / 实际输出 / 状态 / 耗时）
        |--main.cpp         （源码）
        |--main.bin         （编译产物）
        |--question.json    （题目信息：oj / problemType / 时间内存限制）
        |--question.md      （题面）
        |--question.raw.html（抓下来的原始页面，重新解析用，可删）
        |--question.zh.md   （AI 译文缓存，按语言分文件）
        |--interactor.cpp / interactor.bin / interactive.in （交互题三件套）
        |--peer.cpp / peer.bin / peer.in                    （通讯题的第二份程序）
```


# 项目功能介绍：
## 1.样例拉取：
  配合使用了Competitive Companion(下面统称cc)插件，将oj题目上的：标题（name）,赛次（group），题目连接（url），时间限制（timelimit），空间限制（memorylimit）打包发送给端口：127.0.0.1:10043
  然后进入后端开始解析,将内容保存本地;
## 2.题目拉取 :
  检测cc插件拉取行为,如果拉取成功,将url解析后判断是哪一种oj;静默打开对应题目的链接,把**原始页面**保存下来,再解析成 markdown;
  抓取和解析是分开的：原始页面存成 `question.raw.html`，所以换解析器、改提示词都不用重新抓题;
  解析有两条路：开了 AI 解析就交给模型（与 OJ 无关，任意网页都能出题面），否则走内置解析器（按 OJ 认页面结构）;
  题面页上的「重新解析」按钮会用存下来的原始页面重跑一次，不联网;
## 3.收藏夹与 OJ 归类：
  拉取题目时按 url 判断来源，自动归进对应的 OJ 分组；也可以手动把题目加入自建集合。
  收藏夹只保存题目文件夹名的引用，删题、改名时会自动同步，不会留下打不开的条目;
## 4.本地评测：
  时间限制读 `question.json`，在标签行里点一下 `3000 ms` 就能改，改完立刻生效;
  内存限制在 Windows 上强制（超出判 MLE 并杀进程），Linux / macOS 暂不强制，避免误伤;
  程序崩溃不会显示成「输出为空」，非零退出码判 RE 并给出信号说明;
  多个用例并行跑，并发数在「编译环境」里可选（1/2/4/6/8，自动夹到 CPU 核数），每例显示耗时与峰值内存;
  单个用例输出超过 1MB 会截断并判 WA，避免界面被海量输出拖死;
  刚编译出的 exe 被杀软短暂锁住时会自动重试，不会偶发「程序启动失败」;
## 5.交互题自测：
  在「交互器」标签页里粘贴题目给的交互器源码就能自测，支持 testlib 写法（`registerInteraction`）和普通 cin/cout 写法，testlib.h 已经内置，不用自己准备;
  没有交互器的题（Codeforces 一类）用「手动对答」：程序输出实时显示，自己敲输入扮演交互器;
  判定看交互器退出码（0 通过），双向交互流水会完整显示出来，方便查是哪一轮说岔了;
## 6.通讯题自测：
  「交互器」标签页切到「双程序对跑」：左边是你正在写的 A（main.cpp），下面写 B（peer.cpp），两边各自输入;
  运行时 A 的输出转进 B 的输入、B 的输出转进 A 的输入，双向流水带 `[A→B]` / `[B→A]` 标记;
  判定只看**两边是否正常结束**：都正常退出算 OK；一方非零退出判 RE；超时判 TLE;
  **不校验答案**——通讯题的正确答案通常要两边一起看，交给你自己判断流水；
  **死锁单独判定**：两边都还活着但一段时间没有任何数据往来，直接判死锁并结束，不会傻等到超时;
## 7.测试点生成：
  「测试点生成」标签页：造测试数据、用标程出答案、打包成 `data.zip`（顶层就是 `1.in`/`1.out`，OJ 直接导入）;
  两种模式：**表单**（点选输入结构，不写代码、不编译）和**代码**（自己写 testlib 生成器）;
  表单支持的字段：单个整数（可写 `n/2` 这类式子）、一串整数、排列、树（随机/链/菊花）、字符串（五种字符集）;
  逐点差异用「参数规则」：`第 1~5 个 → n=1..10 t.shape=chain`，规则会翻译成生成代码里的分支;
  可选**校验器**（testlib validator）逐点校验数据合法性，可选**标程**生成 `.out`;
  导出的代码是「固定模板 + 结构数据表」，逻辑只写一份，编译得通过（有单测真编译真运行）;
  生成详情写在 `data.zip` 旁边的 `gen-info.txt`（个数、种子、每点参数、指纹），散落的测试点文件打包后删掉;

## 8.题面渲染与导入：
  渲染支持表格、行内代码、原始 HTML（`<sup>`、`<br>` 这类）、KaTeX 公式，代码块等宽显示、悬停可复制;
  外部 HTML 会先过一遍 sanitize，题面里夹带的脚本和事件属性会被清掉;
  工具栏「导入 Markdown」可以选一个本地 `.md` 当题面;
  「导入样例（N 对）」会从题面里抓成对的代码块，一键写进 `cases.json`（覆盖前会确认）;
  公式和 KaTeX 样式都走本地资源，断网也能看题面;
## 9.编译环境：
  设置里可以选 C++14/17/20/23、优化等级、是否静态链接；默认 `-std=c++17 -O2 -static`;
  本地不定义 `ONLINE_JUDGE`，避免选手代码里的 `#ifdef` 分支走反;
  Windows 优先用内置 GCC；安装路径或题目名带中文时会转成短路径再交给编译器，避免 MinGW 读不了非 ASCII;
  没有编译器时首启会有提示横幅，点进去直接看安装方法;
## 10.界面与主题：
  背景可以放本地图片或 http 链接，面板是半透明玻璃，圆角、玻璃颜色、模糊、整体压暗都能调;
  左右两栏四个角可以单独切成直角或圆角，标题栏有自己的颜色 / 透明度 / 雾化;
  代码区不铺底色，语法配色有三套预设，每一类元素（注释、关键字、字符串…）还能单独改色;
  壁纸太花时可以调「文字描边」，代码和终端都有描边，终端里输入 / 输出 / 系统提示的颜色也能单独设;
  按钮、开关、滑块统一跟随主题强调色，按下只是压暗，不会闪白或变色;
  标题栏是自绘的，支持拖动、双击最大化、边缘拉伸;
## 11.示范题：
  安装包自带三道交互题样板（手动对答 / testlib 单值猜数 / 矩阵猜排列），首次启动工作区为空时会自动铺好并建「示例」集合。

---

# 开发相关
- 前端：React 19 + TypeScript + Vite，编辑器 Monaco（走本地资源，断网可用）
- 后端：Tauri v2 + Rust；`src/` 前端，`src-tauri/src/` 分 command / compiler / oj / utils，`scripts/` 构建辅助
- 命令：`npm run tauri dev`（开发）、`npm run build`（前端产物，含 Monaco 拷贝与字体剪枝）、`npm run build:linux`（deb/rpm）
- 测试：`cd src-tauri && cargo test --lib`；`npx tsc --noEmit`
- 版本：`npm run version:bump <x.y.z>` 同步五处，`npm run version:check` 检查一致性
- 发版：`git tag v<x.y.z> && git push origin v<x.y.z>` 触发 GitHub Actions
- 在 Linux 上交叉编译 Windows 开发版（给虚拟机热测用）：`./scripts/build-windows-dev.sh`
