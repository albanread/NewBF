// expect: 0
// N35: a delegate type as a type argument keeps its signature: an element of
// a List or a Dictionary is called in place, by the loop variable or through a
// local, and a lambda or `=> M` given to `Add` takes its parameter types.
using System;
using System.Collections;

delegate int Scale(int v);

class Slot<T> {
	public T mValue;
	public this(T v) { mValue = v; }
	public T Value { get { return mValue; } }
}

class Program {
	static int sCalls;
	static int Ten(int v) { return v * 10; }
	static int Sum(List<Scale> fs, int v) {
		int t = 0;
		for (let f in fs) { t += f(v); }
		return t;
	}

	public static int32 Main() {
		List<Action> acts = scope .();
		int n = 1;
		acts.Add(scope [&] () => { n += 2; });
		acts.Add(scope () => { sCalls++; });
		acts[0]();
		acts[1]();
		if (n != 3 || sCalls != 1) { return 1; }
		for (let a in acts) { a(); }
		if (n != 5 || sCalls != 2) { return 2; }
		let first = acts[0];
		first();
		Action second = acts[1];
		second();
		if (n != 7 || sCalls != 3) { return 3; }

		acts.Last()();
		if (sCalls != 4) { return 4; }

		// Another signature in another list.
		List<Scale> fs = scope .();
		int k = 3;
		fs.Add(scope (v) => v + k);
		fs.Add(=> Ten);
		Scale twice = scope (v) => v * 2;
		fs.Add(twice);
		if (fs[0](4) != 7 || fs[1](4) != 40 || fs[2](4) != 8) { return 5; }
		if (Sum(fs, 1) != 4 + 10 + 2) { return 6; }
		fs[0] = scope (v) => v - 1;
		if (fs[0](4) != 3) { return 7; }

		// Generic and inline delegate types.
		let byName = scope Dictionary<String, Func<int, bool>>();
		byName.Add("big", scope (x) => x > 100);
		byName["small"] = scope (x) => x < 10;
		if (!byName["big"](101) || byName["big"](3) || !byName["small"](3)) { return 8; }
		int hits = 0;
		for (let kv in byName) { if (kv.value(5)) { hits++; } }
		if (hits != 1) { return 9; }
		if (byName.TryGetValue("big", let found)) { if (!found(500)) { return 10; } }

		let inl = scope List<delegate float(float a, int b)>();
		inl.Add(scope (a, b) => a * b);
		if (inl[0](1.5f, 4) != 6.0f) { return 11; }

		// A generic type's field and property.
		let slot = scope Slot<Scale>(scope (v) => v * v);
		if (slot.mValue(5) != 25 || slot.Value(6) != 36) { return 12; }
		Scale back = slot.mValue;
		if (back(7) != 49) { return 13; }

		// The list may own its delegates.
		List<Action> owned = scope .();
		int total = 0;
		int* pt = &total;
		for (int i < 3) { owned.Add(new () => { *pt += i; }); }
		for (let a in owned) { a(); }
		ClearAndDeleteItems!(owned);
		if (total != 3 || owned.Count != 0) { return 14; }

		// An array of delegates.
		Action[] arr = scope Action[2];
		arr[0] = acts[1];
		arr[1] = scope () => { sCalls += 10; };
		arr[0]();
		arr[1]();
		if (sCalls != 15) { return 15; }
		return 0;
	}
}
