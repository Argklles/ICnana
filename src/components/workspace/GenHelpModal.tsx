import type { CSSProperties } from "react";
import { Modal } from "../common/Modal";

/** 「测试点生成」右上角那个说明按钮打开的帮助 */
export default function GenHelpModal({ onClose }: { onClose: () => void }) {
  const cell: CSSProperties = { padding: "4px 6px", borderBottom: "1px solid rgba(255,255,255,0.08)", verticalAlign: "top" };
  const key: CSSProperties = { ...cell, color: "#9fd0ff", fontFamily: "ui-monospace, Consolas, monospace", whiteSpace: "nowrap" };
  const section: CSSProperties = { fontSize: 12, fontWeight: 700, color: "rgba(255,255,255,0.9)", margin: "12px 0 4px" };

  return (
    <Modal title="测试点生成怎么用" onClose={onClose} width={980} scroll={false}>
      <div style={{ display: "flex", gap: 18, flex: 1, minHeight: 0 }}>
        {/* 左：说明正文 */}
        <div style={{ flex: 1, minWidth: 0, overflowY: "auto", paddingRight: 6 }}>
      <h4 style={{ margin: "0 0 6px", fontSize: 13, color: "#9fd0ff" }}>两种模式</h4>

      <p style={{ margin: "0 0 10px" }}>
        <b>表单模式</b>：在右边点选「输入长什么样」（几个整数、树、字符串…），程序负责造数据。
        不写代码、不用编译，适合绝大多数常规题。
      </p>
      <p style={{ margin: "0 0 14px" }}>
        <b>代码模式</b>（左边这几个标签页）：自己写 testlib 生成器。
        表单表达不了的约束（保证连通、含桥、最大子段和等于 X…）才需要它。
        表单做好的东西可以一键导出成代码再改。
      </p>

      <h4 style={{ margin: "0 0 6px", fontSize: 13, color: "#9fd0ff" }}>两者差在哪</h4>
      <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 12, marginBottom: 14 }}>
        <thead>
          <tr style={{ color: "rgba(255,255,255,0.55)" }}>
            <th style={{ textAlign: "left", padding: "4px 6px", borderBottom: "1px solid rgba(255,255,255,0.12)" }}></th>
            <th style={{ textAlign: "left", padding: "4px 6px", borderBottom: "1px solid rgba(255,255,255,0.12)" }}>表单模式</th>
            <th style={{ textAlign: "left", padding: "4px 6px", borderBottom: "1px solid rgba(255,255,255,0.12)" }}>代码模式</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td style={{ padding: "5px 6px", color: "rgba(255,255,255,0.6)" }}>要写代码</td>
            <td style={{ padding: "5px 6px" }}>不用</td>
            <td style={{ padding: "5px 6px" }}>写 testlib 生成器</td>
          </tr>
          <tr>
            <td style={{ padding: "5px 6px", color: "rgba(255,255,255,0.6)" }}>速度</td>
            <td style={{ padding: "5px 6px" }}>快（不编译）</td>
            <td style={{ padding: "5px 6px" }}>每次先编译</td>
          </tr>
          <tr>
            <td style={{ padding: "5px 6px", color: "rgba(255,255,255,0.6)" }}>能表达</td>
            <td style={{ padding: "5px 6px" }}>结构简单、各项独立取值</td>
            <td style={{ padding: "5px 6px" }}>任意约束</td>
          </tr>
          <tr>
            <td style={{ padding: "5px 6px", color: "rgba(255,255,255,0.6)" }}>校验器</td>
            <td style={{ padding: "5px 6px" }}>不需要（结构是程序造的）</td>
            <td style={{ padding: "5px 6px" }}>建议写一个</td>
          </tr>
        </tbody>
      </table>

      <h4 style={{ margin: "0 0 6px", fontSize: 13, color: "#9fd0ff" }}>逐点参数怎么写（表单模式）</h4>
      <p style={{ margin: "0 0 6px" }}>
        右边「参数规则」里填的是「第几个测试点长什么样」，多个参数用空格隔开：
      </p>
      <pre
        style={{
          margin: "0 0 8px",
          padding: "8px 10px",
          background: "rgba(0,0,0,0.45)",
          border: "1px solid rgba(255,255,255,0.10)",
          borderRadius: 6,
          fontSize: 12,
          lineHeight: 1.6,
          overflowX: "auto",
          fontFamily: 'ui-monospace, Consolas, monospace',
        }}
      >{`n=1..10                         // 整数范围（支持 1e5），会把它变成自定义范围
n=100000                        // 固定值
n.lo=3                          // 只改下界（保留「上界写式子」）
n.hi=1000                       // 只改上界（会切成自定义范围）
a.val=1..1e9                    // 数组值域
a.layout=each                   // 每行一个（line = 一行）
a.cnt=n/2                       // 数量：变量或式子（+ - * / 括号 min/max）
s.charset=lowernum              // 字符集
t.shape=chain                   // 树形：random / chain / star
t.base=0                        // 树的编号起点`}</pre>
      <p style={{ margin: "0 0 14px", color: "rgba(255,255,255,0.65)" }}>
        没被任何规则覆盖的测试点，全用左边字段的默认设置。写错的地方会直接报出来
        （例如「树形只能是 random / chain / star」）。
      </p>

      <div
        style={{
          margin: "0 0 16px",
          padding: "10px 12px",
          background: "rgba(240, 183, 47, 0.10)",
          border: "1px solid rgba(240, 183, 47, 0.35)",
          borderRadius: 6,
          fontSize: 12,
          lineHeight: 1.75,
        }}
      >
        <div style={{ color: "#f0b72f", fontWeight: 700, marginBottom: 4 }}>注意：两种模式的随机数不同</div>
        <div style={{ color: "rgba(255,255,255,0.82)" }}>
          <b>表单模式</b>用程序内置的随机数，<code>gen-info.txt</code> 里记的种子可以在表单模式下原样复现。
          <br />
          <b>导出成代码</b>后用的是 testlib 的随机数（生成逻辑是同一份固定模板），
          所以<b>同一个种子造出来的数据会和表单模式不一样</b>。
          <br />
          想复现某一份数据，就必须待在同一个模式里：一直用表单，或者一直用导出的代码。
          <br />
          （导出代码里那些 <code>if (idx &gt;= a &amp;&amp; idx &lt;= b)</code> 分支仍然有效，规则照旧逐点生效。）
        </div>
      </div>

      <h4 style={{ margin: "0 0 6px", fontSize: 13, color: "#9fd0ff" }}>输入结构里每一项是什么意思</h4>
      <ul style={{ margin: "0 0 14px", paddingLeft: 20 }}>
        <li><b>名字</b>：给这个变量起名，后面的字段引用它、逐点参数也用它定位（默认 n / a / p / t / s）。</li>
        <li><b>数量</b>：这个字段生成几个元素，选一个变量（比如 <code>n</code>）。</li>
        <li><b>值域</b>：每个数在 [min, max] 里随机；想要固定值就填相同的两个数。</li>
        <li><b>布局</b>：一行空格分隔，还是每行一个。</li>
        <li><b>形态 / 编号从</b>：树的形状和点编号起点（1 或 0）。</li>
        <li><b>字符集</b>：字符串从哪些字符里取。</li>
        <li><b>取值</b>：整数的来源——自己填范围，或者「上界引用变量」写成 <code>k ∈ [1, n]</code>。</li>
      </ul>

    <h4 style={{ margin: "0 0 6px", fontSize: 13, color: "#9fd0ff" }}>testlib 生成器怎么写</h4>

      <p style={{ margin: "0 0 8px" }}>
        三句话就能跑：引入头文件、<code>registerGen</code> 打开随机、用 <code>rnd</code> 造数据。
      </p>

      <pre
        style={{
          margin: "0 0 10px",
          padding: "10px 12px",
          background: "rgba(0,0,0,0.45)",
          border: "1px solid rgba(255,255,255,0.10)",
          borderRadius: 6,
          fontSize: 12,
          lineHeight: 1.6,
          overflowX: "auto",
          fontFamily: 'ui-monospace, Consolas, monospace',
        }}
      >{`#include "testlib.h"

int main(int argc, char* argv[]) {
    registerGen(argc, argv, 1);          // 种子 + 参数都由它接管

    // 规模自己定；想从「附加参数」里调就写 -nmax=1000
    int nmax = opt<int>("nmax", 100);
    int n = rnd.next(1, nmax);

    println(n);                          // 输出用 println / printf 都行
    for (int i = 0; i < n; ++i)
        println(rnd.next(1, (int)1e9));  // 其余部分自己定

    return 0;
}`}</pre>

      <h4 style={{ margin: "0 0 6px", fontSize: 13, color: "#9fd0ff" }}>几条要点</h4>
      <ul style={{ margin: "0 0 10px", paddingLeft: 20 }}>
        <li>
          <b>种子</b>：命令行第一个参数是种子（第 n 个测试点 = 基础种子 + n），
          testlib 会把它和后面的参数一起哈希成随机序列，所以同一个种子一定造出同一批数据。
        </li>
        <li>
          <b>规模</b>：我们不再注入规模参数——想造多大的数据，要么在生成器里写死，
          要么从「附加参数」里传（<code>-nmax=1000</code>，用 <code>opt&lt;int&gt;("nmax")</code> 读）。
        </li>
        <li>
          <b>附加参数</b>：范围表里填的 <code>-shape=chain</code> 这类会原样跟在后面，
          用 <code>opt&lt;string&gt;("shape", "random")</code> 读——同一规模造不同形态就靠它。
        </li>
        <li>
          <b>写错参数名</b>：testlib 会直接报「unused option」，比默默用默认值好排查。
        </li>
        <li>
          <b>树和图自己造边</b>：随机树用 <code>for (i=2..n) println(rnd.next(1,i-1), i)</code>；
          完全图那种要先把边数夹住，不然会造出几十 GB。
        </li>
      </ul>

      <h4 style={{ margin: "0 0 6px", fontSize: 13, color: "#9fd0ff" }}>校验器（可选）</h4>
      <p style={{ margin: "0 0 8px" }}>
        它的作用是「数据造错了当场发现」：退出码 0 表示合法，<code>fail()</code> 表示不合法。
        我们会在每个测试点生成后立刻跑一遍，不合法就停下并告诉你是第几个。
      </p>

      <p style={{ margin: "0 0 8px" }}>
        写法就是「照着输入格式一项项读，顺手把题目给的范围写在 read 里」：
      </p>

      <pre
        style={{
          margin: "0 0 10px",
          padding: "10px 12px",
          background: "rgba(0,0,0,0.45)",
          border: "1px solid rgba(255,255,255,0.10)",
          borderRadius: 6,
          fontSize: 12,
          lineHeight: 1.6,
          overflowX: "auto",
          fontFamily: 'ui-monospace, Consolas, monospace',
        }}
      >{`#include "testlib.h"

int main(int argc, char* argv[]) {
    registerValidation(argc, argv);        // 必须最先调用

    // 题目：n (1<=n<=1e5)，然后 n 个数 a_i (1<=a_i<=1e9)
    int n = inf.readInt(1, 100000, "n");   // 第三个参数是变量名，报错时会告诉你哪个越界
    inf.readEoln();                        // 要求这里换行

    for (int i = 0; i < n; ++i) {
        inf.readInt(1, 1000000000, "a_i");
        if (i + 1 < n) inf.readSpace();    // 数之间必须有空格
        else inf.readEoln();               // 最后要换行
    }

    inf.readEof();                         // 要求输入到这里正好结束（防止生成器多打了东西）
    return 0;
}`}</pre>

      <p style={{ margin: "0 0 6px", color: "rgba(255,255,255,0.65)" }}>几条经验：</p>
      <ul style={{ margin: "0 0 12px", paddingLeft: 20 }}>
        <li>
          每个 <code>readInt</code> 都传变量名——失败时 testlib 会说
          「variable n violates the range」，比只报行号好定位。
        </li>
        <li>
          间距和换行也要校验（<code>readSpace</code> / <code>readEoln</code>），
          否则生成器把空格打成逗号你也不会发现。
        </li>
        <li>
          结尾一定加 <code>readEof()</code>，这样「生成器多输出了几行」也能抓住。
        </li>
        <li>
          校验器只校验**格式和范围**，不判答案对不对——答案得靠标程。
        </li>
      </ul>

      <h4 style={{ margin: "0 0 6px", fontSize: 13, color: "#9fd0ff" }}>标程（可选，用来出 .out）</h4>
      <p style={{ margin: "0 0 8px" }}>
        标程就是普通程序，不需要 testlib：读输入、算答案、输出。它决定了压缩包里有没有 <code>.out</code>。
      </p>

      <pre
        style={{
          margin: "0 0 10px",
          padding: "10px 12px",
          background: "rgba(0,0,0,0.45)",
          border: "1px solid rgba(255,255,255,0.10)",
          borderRadius: 6,
          fontSize: 12,
          lineHeight: 1.6,
          overflowX: "auto",
          fontFamily: 'ui-monospace, Consolas, monospace',
        }}
      >{`#include <bits/stdc++.h>
using namespace std;

int main() {
    ios::sync_with_stdio(false);
    cin.tie(nullptr);

    int n;
    cin >> n;
    vector<long long> a(n);
    for (auto& x : a) cin >> x;

    cout << accumulate(a.begin(), a.end(), 0LL) << '\n';
    return 0;
}`}</pre>

      <p style={{ margin: 0, color: "rgba(255,255,255,0.65)" }}>
        标程编译时会加大栈（256MB），所以递归写法不会莫名其妙爆栈；
        时限给到 15 秒，O(n log n) 跑 1e6 也够。
      </p>
        </div>

        {/* 右：参数表（窄栏，自己滚） */}
        <div
          style={{
            width: 300,
            flexShrink: 0,
            borderLeft: "1px solid rgba(255,255,255,0.10)",
            paddingLeft: 14,
            overflowY: "auto",
            fontSize: 11,
            lineHeight: 1.6,
          }}
        >
          <div style={{ fontSize: 12, fontWeight: 700, color: "#9fd0ff", marginBottom: 6 }}>参数表</div>

          <div style={section}>生成器收到的命令行</div>
          <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 11 }}>
            <tbody>
              <tr>
                <td style={key}>argv[1]</td>
                <td style={cell}>种子（基础种子 + 测试点编号）</td>
              </tr>
              <tr>
                <td style={key}>其它</td>
                <td style={cell}>范围表「附加参数」原样透传，如 <code>-nmax=1000 -shape=chain</code></td>
              </tr>
            </tbody>
          </table>

          <div style={section}>常用 testlib 调用</div>
          <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 11 }}>
            <tbody>
              <tr>
                <td style={key}>opt&lt;int&gt;("n", 1)</td>
                <td style={cell}>读整数参数，第二个是默认值</td>
              </tr>
              <tr>
                <td style={key}>opt&lt;string&gt;("shape", "random")</td>
                <td style={cell}>读字符串参数</td>
              </tr>
              <tr>
                <td style={key}>rnd.next(lo, hi)</td>
                <td style={cell}>闭区间随机整数</td>
              </tr>
              <tr>
                <td style={key}>rnd.next(0.0, 1.0)</td>
                <td style={cell}>随机实数</td>
              </tr>
              <tr>
                <td style={key}>shuffle(first, last)</td>
                <td style={cell}>打乱一段（不要用 std::shuffle）</td>
              </tr>
              <tr>
                <td style={key}>println(a, b)</td>
                <td style={cell}>输出一行，自动加空格和换行</td>
              </tr>
              <tr>
                <td style={key}>printf("%d
", x)</td>
                <td style={cell}>普通 C 输出也行</td>
              </tr>
            </tbody>
          </table>

          <div style={section}>校验器（validator）</div>
          <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 11 }}>
            <tbody>
              <tr>
                <td style={key}>registerValidation(argc, argv)</td>
                <td style={cell}>必须最先调用</td>
              </tr>
              <tr>
                <td style={key}>inf.readInt(1, n, "x")</td>
                <td style={cell}>读一个整数并检查范围</td>
              </tr>
              <tr>
                <td style={key}>inf.readEoln()</td>
                <td style={cell}>要求这里换行</td>
              </tr>
              <tr>
                <td style={key}>inf.readEof()</td>
                <td style={cell}>要求输入正好结束</td>
              </tr>
            </tbody>
          </table>

          <div style={section}>逐点参数（表单模式）</div>
          <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 11 }}>
            <tbody>
              <tr>
                <td style={key}>n=1..10</td>
                <td style={cell}>整数范围（会切成自定义范围）；`n=100000` 固定值</td>
              </tr>
              <tr>
                <td style={key}>n.lo=3</td>
                <td style={cell}>只改下界，保留「上界写式子」的表达式</td>
              </tr>
              <tr>
                <td style={key}>n.hi=1000</td>
                <td style={cell}>只改上界（会切成自定义范围）</td>
              </tr>
              <tr>
                <td style={key}>a.val=…</td>
                <td style={cell}>数组值域</td>
              </tr>
              <tr>
                <td style={key}>a.cnt=n/2</td>
                <td style={cell}>数量：变量或式子（也支持 min/max）</td>
              </tr>
              <tr>
                <td style={key}>a.layout=…</td>
                <td style={cell}>line 一行 / each 每行一个</td>
              </tr>
              <tr>
                <td style={key}>t.shape=…</td>
                <td style={cell}>random / chain / star</td>
              </tr>
              <tr>
                <td style={key}>t.base=0</td>
                <td style={cell}>树的编号起点</td>
              </tr>
              <tr>
                <td style={key}>s.charset=…</td>
                <td style={cell}>lower / upper / digit / lowernum / alnum</td>
              </tr>
            </tbody>
          </table>

          <div style={section}>表单字段的参数</div>
          <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 11 }}>
            <tbody>
              <tr>
                <td style={key}>单个整数</td>
                <td style={cell}>自己填范围，或者「上界引用变量」写成 1~n；名称给后面的字段引用</td>
              </tr>
              <tr>
                <td style={key}>一串整数</td>
                <td style={cell}>数量（可引用变量）/ 值域 / 一行或每行一个</td>
              </tr>
              <tr>
                <td style={key}>排列</td>
                <td style={cell}>长度 / 输出布局</td>
              </tr>
              <tr>
                <td style={key}>树</td>
                <td style={cell}>点数 / 形态：<code>random</code> 随机树、<code>chain</code> 链、<code>star</code> 菊花</td>
              </tr>
              <tr>
                <td style={key}>字符串</td>
                <td style={cell}>长度 / 字符集：<code>lower</code> 小写、<code>upper</code> 大写、<code>digit</code> 数字、<code>lowernum</code> 小写+数字、<code>alnum</code> 大小写+数字</td>
              </tr>
            </tbody>
          </table>

          <div style={section}>产出</div>
          <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 11 }}>
            <tbody>
              <tr>
                <td style={key}>data.zip</td>
                <td style={cell}>纯数据：顶层直接是 <code>k.in</code>/<code>k.out</code>，OJ 那边解压就能导入</td>
              </tr>
              <tr>
                <td style={key}>gen-info.txt</td>
                <td style={cell}>放在包旁边（不进包）：个数 / 基础种子 / 附加参数 / 指纹，用来复现</td>
              </tr>
              <tr>
                <td style={key}>k.in / k.out</td>
                <td style={cell}>打包后删掉，不留在工作区</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    </Modal>
  );
}
