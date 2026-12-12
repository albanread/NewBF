// expect: 50
// N25: pointer arithmetic steps by elements wherever the pointer comes from:
// a property (`list.Ptr + i`), a call (`h.Get() + 3`), a field, `var` copies,
// and `p++` / `--p` / `h.mP += n` (they used to move bytes).
using System;
using System.Collections;

class Holder {
	public int32* mP;
	public int32* P { get { return mP; } }
	public int32* Get() { return mP; }
}

class Program {
	public static int32 Main() {
		List<int32> l = scope .();
		for (int32 i = 0; i < 5; i++) l.Add(i * 10);
		int32 a = *(l.Ptr + 2);             // 20
		int32[] arr = scope int32[6];
		for (int32 i = 0; i < 6; i++) arr[i] = i;
		Holder h = scope .();
		h.mP = &arr[0];
		int32 b = *(h.P + 3);               // 3
		int32 c = h.Get()[4];               // 4
		int32 d = *(1 + h.Get());           // 1
		var p = h.P;
		p++;
		++p;
		int32 e = *p;                       // 2
		p--;
		int32 f = p[4];                     // 5
		int64 n = (h.P + 5) - h.P;          // 5
		h.mP += 2;
		h.mP++;
		int32 g = *h.mP;                    // 3
		h.mP--;
		int32 k = *h.mP;                    // 2
		int32* q = h.Get() + 3;               // mP is at arr[2]
		int32 m = *q;                       // 5
		return a + b + c + d + e + f + (int32)n + g + k + m;
	}
}
