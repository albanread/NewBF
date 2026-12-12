// expect: 0
// N39: strings are compared by their text: `<`, `<=>`, `List.Sort`,
// `String.Compare`; sorting with a comparison.
using System;
using System.Collections;
class Person { public String mName; public int mAge; public this(String n, int a) { mName = n; mAge = a; } }
class Program {
	static int32 sBad = 0;
	static void T(StringView n, bool ok) { if (ok) return; sBad++; Console.WriteLine("BAD {}", n); }
	static void Join(List<String> l, String to) { to.Clear(); for (let s in l) { to.Append(s); to.Append(' '); } }
	static int ByAge(Person a, Person b) => a.mAge <=> b.mAge;
	static int32 Main() {
		String j = scope String();
		List<String> l = scope .() { "pear", "fig", "apple", "figs", "" };
		l.Sort(); Join(l, j); T("sort", j == " apple fig figs pear ");
		l.Sort(scope (a, b) => b <=> a); Join(l, j); T("sort down", j == "pear figs fig apple  ");
		l.Sort(scope (a, b) => String.Compare(a, b)); Join(l, j); T("sort compare", j == " apple fig figs pear ");
		l.Sort(scope (a, b) => a.Length - b.Length); Join(l, j); T("stable", j == " fig figs pear apple ");
		String a = scope String("b"), b = scope String("a");
		T("<", !(a < b) && a > b && a >= b && !(a <= b) && (a <=> b) > 0);
		T("compare", String.Compare("abc", "abd") < 0 && String.Compare("ABC", "abc", true) == 0 && "b".CompareTo("a") > 0);
		StringView v = "abc", w = "abcd";
		T("view", v < w && (w <=> v) > 0 && v <= w && v.CompareTo(v) == 0);
		List<StringView> vs = scope .() { "z", "y", "x" };
		vs.Sort(); T("views", vs[0] == "x" && vs[2] == "z");
		List<int> n = scope .() { 3, 1, 2 };
		n.Sort(scope (x, y) => y - x); T("ints", n[0] == 3 && n[2] == 1);
		n.Sort(); T("ints up", n[0] == 1 && n[2] == 3);
		List<Person> ps = scope .() { scope Person("a", 5), scope Person("b", 2), scope Person("c", 9), scope Person("d", 2) };
		ps.Sort(scope => ByAge); T("people", ps[0].mName == "b" && ps[1].mName == "d" && ps[3].mName == "c");
		ps.Sort(scope (x, y) => y.mName <=> x.mName); T("names", ps[0].mName == "d");
		int[] arr = scope .(3, 1, 2);
		Array.Sort(arr, scope (x, y) => x <=> y); T("array", arr[0] == 1 && arr[2] == 3);
		Array.Reverse(arr); T("reverse", arr[0] == 3 && Array.IndexOf(arr, 1) == 2 && Array.IndexOf(arr, 7) == -1);
		List<int> big = scope .();
		for (int i in 0..<1000) big.Add((i * 7919) % 1009);
		big.Sort();
		bool up = true;
		for (int i in 1..<1000) if (big[i - 1] > big[i]) up = false;
		T("a thousand", up && big.Count == 1000);
		j.Set("ab"); j.Append(j); j.Append(StringView(j, 1)); T("append itself", j == "ababbab");
		return sBad;
	}
}
