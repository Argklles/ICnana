// B 程序：收到 A 的选择，补齐剩下的数
#include <bits/stdc++.h>
using namespace std;

int main() {
    ios::sync_with_stdio(false);
    cin.tie(nullptr);

    int n;
    if (!(cin >> n)) return 0;

    vector<char> used(n + 1, 0);
    int got = 0;
    for (int i = 0; i < (n + 1) / 2; ++i) {
        int x;
        if (!(cin >> x)) break;       // A 结束（EOF）
        if (x >= 1 && x <= n) used[x] = 1;
        ++got;
    }

    // 先打印 A 选的那一半（按升序，方便肉眼核对）
    bool first = true;
    for (int i = 1; i <= n; ++i) {
        if (used[i]) {
            cout << (first ? "" : " ") << i;
            first = false;
        }
    }
    // 再补齐剩下的一半
    for (int i = 1; i <= n; ++i) {
        if (!used[i]) {
            cout << (first ? "" : " ") << i;
            first = false;
        }
    }
    cout << endl;

    return 0;
}
