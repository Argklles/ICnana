// ICnana 测试点生成器（固定模板）
//
// 上面这份结构表是「输入结构 + 逐点参数规则」，由 ICnana 生成；
// 下面的逻辑是固定的，两处都可以改——改完照样能编译运行。
//
// 约定：argv[1] = 种子（registerGen 已经接管），argv[2] = 测试点编号。

#include "testlib.h"

#include <cstdlib>
#include <cstring>
#include <map>
#include <string>
#include <vector>

// ───────────── 结构表（由 ICnana 生成）─────────────

enum FieldKind { KIND_INT = 0, KIND_INTS = 1, KIND_PERM = 2, KIND_TREE = 3, KIND_STRING = 4 };
enum OverrideKind {
    OV_RANGE = 0,    // a..b = 取值范围
    OV_LAYOUT = 1,   // text = line / each
    OV_SHAPE = 2,    // text = random / chain / star
    OV_BASE = 3,     // a = 编号起点
    OV_CHARSET = 4,  // text = lower / upper / digit / lowernum / alnum
    OV_COUNT = 5,    // text = 数量表达式
    OV_CUSTOM = 6,   // 把整数从「上界写式子」切成自定义范围
};

struct FieldSpec {
    int kind;
    const char *name;
    const char *count_from;  // 数量/上界表达式，空串表示没有
    long long min_value;
    long long max_value;
    const char *layout;
    const char *shape;
    long long base;
    const char *charset;
    int ref_bound;  // 1 = 上界来自 count_from 表达式
};

struct OverrideSpec {
    int field;
    int kind;
    long long a;
    long long b;
    const char *text;
};

struct RuleSpec {
    int from;
    int to;
    int first_override;
    int override_count;
};

// __FIELDS__
// __RULES__
// __OVERRIDES__

// ───────────── 以下是固定逻辑 ─────────────

static const int FIELD_COUNT = (int)(sizeof(FIELDS) / sizeof(FIELDS[0]));
static const int OVERRIDE_COUNT = (int)(sizeof(OVERRIDES) / sizeof(OVERRIDES[0]));
static const int RULE_COUNT = (int)(sizeof(RULES) / sizeof(RULES[0]));

// 表达式求值：数字、变量、+ - * / ( )、min(a,b)、max(a,b)
struct ExprEval {
    const char *s;
    size_t pos;
    const std::map<std::string, long long> &vars;

    ExprEval(const char *text, const std::map<std::string, long long> &v) : s(text), pos(0), vars(v) {}

    void skip() {
        while (s[pos] == ' ' || s[pos] == '\t') pos++;
    }

    bool eat(char want) {
        skip();
        if (s[pos] == want) {
            pos++;
            return true;
        }
        return false;
    }

    long long parse_sum() {
        long long value = parse_product();
        for (;;) {
            skip();
            if (s[pos] == '+') {
                pos++;
                value += parse_product();
            } else if (s[pos] == '-') {
                pos++;
                value -= parse_product();
            } else {
                return value;
            }
        }
    }

    long long parse_product() {
        long long value = parse_atom();
        for (;;) {
            skip();
            if (s[pos] == '*') {
                pos++;
                value *= parse_atom();
            } else if (s[pos] == '/') {
                pos++;
                long long divisor = parse_atom();
                if (divisor == 0) __testlib_fail("表达式里除以 0");
                value /= divisor;
            } else {
                return value;
            }
        }
    }

    long long parse_atom() {
        skip();
        if (s[pos] == '(') {
            pos++;
            long long value = parse_sum();
            if (!eat(')')) __testlib_fail("表达式括号没配上");
            return value;
        }
        if (s[pos] >= '0' && s[pos] <= '9') {
            long long value = 0;
            while (s[pos] >= '0' && s[pos] <= '9') {
                value = value * 10 + (s[pos] - '0');
                pos++;
            }
            return value;
        }
        if ((s[pos] >= 'a' && s[pos] <= 'z') || (s[pos] >= 'A' && s[pos] <= 'Z') || s[pos] == '_') {
            std::string name;
            while ((s[pos] >= 'a' && s[pos] <= 'z') || (s[pos] >= 'A' && s[pos] <= 'Z') ||
                   (s[pos] >= '0' && s[pos] <= '9') || s[pos] == '_') {
                name += s[pos++];
            }
            if ((name == "min" || name == "max") && eat('(')) {
                long long left = parse_sum();
                if (!eat(',')) __testlib_fail("min/max 少了逗号");
                long long right = parse_sum();
                if (!eat(')')) __testlib_fail("min/max 少了右括号");
                return name == "min" ? (left < right ? left : right) : (left > right ? left : right);
            }
            std::map<std::string, long long>::const_iterator it = vars.find(name);
            if (it == vars.end())
                __testlib_fail(("表达式里的变量未定义: " + name).c_str());
            return it->second;
        }
        __testlib_fail("表达式里有不认识的字符");
        return 0;
    }
};

static long long eval_expr(const char *what, const char *text, const std::map<std::string, long long> &vars) {
    if (text == NULL || *text == '\0')
        __testlib_fail((std::string(what) + "：表达式是空的").c_str());
    ExprEval evaluator(text, vars);
    long long value = evaluator.parse_sum();
    evaluator.skip();
    if (evaluator.s[evaluator.pos] != '\0')
        __testlib_fail((std::string(what) + "：表达式没写完或多写了东西").c_str());
    if (value < 0)
        __testlib_fail((std::string(what) + "：表达式算出来是负数").c_str());
    return value;
}

/// 数量/长度：在 eval_expr 基础上再卡一个上限，免得试图开几十亿大小的容器
static const long long MAX_COUNT = 2000000;

static long long eval_count(const char *what, const char *text, const std::map<std::string, long long> &vars) {
    long long value = eval_expr(what, text, vars);
    if (value > MAX_COUNT)
        __testlib_fail((std::string(what) + "：数量 " + toString(value) + " 太大（上限 2000000）").c_str());
    return value;
}
static long long require_count(const char *what, const char *text, const std::map<std::string, long long> &vars) {
    if (text == NULL || *text == '\0')
        __testlib_fail((std::string("字段 ") + what + " 的数量没填").c_str());
    return eval_count(what, text, vars);
}


struct FieldState {
    long long min_value;
    long long max_value;
    std::string layout;
    std::string shape;
    long long base;
    std::string charset;
    std::string count_from;
    int custom;  // 1 = 按 min/max 取值，不走上界表达式
};

static const char *charset_alphabet(const std::string &charset) {
    if (charset == "upper") return "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    if (charset == "digit") return "0123456789";
    if (charset == "lowernum") return "abcdefghijklmnopqrstuvwxyz0123456789";
    if (charset == "alnum") return "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    return "abcdefghijklmnopqrstuvwxyz";
}

int main(int argc, char *argv[]) {
    registerGen(argc, argv, 1);

    int idx = (argc > 2) ? atoi(argv[2]) : 1;

    // 1. 默认参数
    std::vector<FieldState> states(FIELD_COUNT);
    for (int i = 0; i < FIELD_COUNT; i++) {
        states[i].min_value = FIELDS[i].min_value;
        states[i].max_value = FIELDS[i].max_value;
        states[i].layout = FIELDS[i].layout != NULL ? FIELDS[i].layout : "line";
        states[i].shape = FIELDS[i].shape != NULL ? FIELDS[i].shape : "random";
        states[i].base = FIELDS[i].base;
        states[i].charset = FIELDS[i].charset != NULL ? FIELDS[i].charset : "lower";
        states[i].count_from = FIELDS[i].count_from != NULL ? FIELDS[i].count_from : "";
        states[i].custom = FIELDS[i].ref_bound ? 0 : 1;
    }

    // 2. 命中第一条规则（先命中先用，跟 ICnana 里一致）
    for (int r = 0; r < RULE_COUNT; r++) {
        if (idx < RULES[r].from || idx > RULES[r].to) continue;
        for (int k = 0; k < RULES[r].override_count; k++) {
            const OverrideSpec &ov = OVERRIDES[RULES[r].first_override + k];
            if (ov.field < 0 || ov.field >= FIELD_COUNT) continue;
            FieldState &state = states[ov.field];
            if (ov.kind == OV_RANGE) {
                state.min_value = ov.a;
                state.max_value = ov.b;
            } else if (ov.kind == OV_LAYOUT) {
                state.layout = ov.text;
            } else if (ov.kind == OV_SHAPE) {
                state.shape = ov.text;
            } else if (ov.kind == OV_BASE) {
                state.base = ov.a;
            } else if (ov.kind == OV_CHARSET) {
                state.charset = ov.text;
            } else if (ov.kind == OV_COUNT) {
                state.count_from = ov.text;
            } else if (ov.kind == OV_CUSTOM) {
                state.custom = 1;
            }
        }
        break;
    }

    // 3. 按字段顺序生成数据
    std::map<std::string, long long> vars;
    for (int i = 0; i < FIELD_COUNT; i++) {
        const FieldSpec &spec = FIELDS[i];
        FieldState &state = states[i];
        std::string name = spec.name != NULL ? spec.name : "";

        if (spec.kind == KIND_INT) {
            long long upper = state.max_value;
            if (!state.custom) {
                if (state.count_from.empty())
                    __testlib_fail(("字段 " + name + " 选了上界写式子，但式子是空的").c_str());
                upper = eval_expr(("字段 " + name + " 的上界").c_str(), state.count_from.c_str(), vars);
                if (upper < state.min_value) upper = state.min_value;
            }
            if (state.min_value > upper)
                __testlib_fail("整数的取值范围写反了（下界大于上界）");
            long long value = rnd.next(state.min_value, upper);
            println(value);
            vars[name] = value;
        } else if (spec.kind == KIND_INTS) {
            long long count = require_count(name.c_str(), state.count_from.c_str(), vars);
            if (state.min_value > state.max_value)
                __testlib_fail("数组的值域写反了");
            for (long long k = 0; k < count; k++) {
                printf("%lld", (long long)rnd.next(state.min_value, state.max_value));
                if (state.layout == "each" || k + 1 == count)
                    printf("\n");
                else
                    printf(" ");
            }
            vars[name] = count;
        } else if (spec.kind == KIND_PERM) {
            long long count = require_count(name.c_str(), state.count_from.c_str(), vars);
            std::vector<int> perm((size_t)count);
            for (long long k = 0; k < count; k++) perm[(size_t)k] = (int)(k + 1);
            shuffle(perm.begin(), perm.end());
            for (long long k = 0; k < count; k++) {
                printf("%d", perm[(size_t)k]);
                if (state.layout == "each" || k + 1 == count)
                    printf("\n");
                else
                    printf(" ");
            }
            vars[name] = count;
        } else if (spec.kind == KIND_TREE) {
            long long count = require_count(name.c_str(), state.count_from.c_str(), vars);
            println(count);
            for (long long k = 2; k <= count; k++) {
                long long parent;
                if (state.shape == "chain")
                    parent = k - 1;
                else if (state.shape == "star")
                    parent = 1;
                else
                    parent = rnd.next(1LL, k - 1);
                printf("%lld %lld\n", parent - 1 + state.base, k - 1 + state.base);
            }
            vars[name] = count;
        } else if (spec.kind == KIND_STRING) {
            long long count = require_count(name.c_str(), state.count_from.c_str(), vars);
            const char *alphabet = charset_alphabet(state.charset);
            int alphabet_len = (int)strlen(alphabet);
            std::string text;
            text.reserve((size_t)count);
            for (long long k = 0; k < count; k++) {
                int pick = (int)rnd.next(0, alphabet_len - 1);
                text += alphabet[pick];
            }
            println(text);
            vars[name] = count;
        }
    }

    return 0;
}
