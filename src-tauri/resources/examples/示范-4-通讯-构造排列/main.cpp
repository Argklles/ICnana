// A 程序：选出一半的数发过去
#include <bits/stdc++.h>
using namespace std;

int main() {
    ios::sync_with_stdio(false);
    cin.tie(nullptr);

    int n;
    if (!(cin >> n)) return 0;

    int take = (n + 1) / 2;          // 我要发几个
    for (int i = 1; i <= n && take > 0; i += 2, --take) {
        cout << i << ' ';
    }
    cout << endl;                     // 必须 flush，否则 B 收不到

    return 0;
}
