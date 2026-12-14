// expect: 0
// N41: `n + c` is a character as `c + n` is; `decltype(e)` wherever a type
// is; `IndexOf` and its like give `int`; `global::X` is the top level's X.
using System;
using System.Collections;

class X { public int mA = 5; public static int V() { return 1; } }
class G<T> { public static int V() { return 10; } }
enum Col { Red, Green }
class Y : X { }

namespace N
{
	using Other;

	class X { public static int V() { return 2; } public String mS = "n"; }
	class G<T> { public static int V() { return 20; } }
	enum Col { Blue }
	class Z : global::X { }

	class Program
	{
		static int F(global::X x) => x.mA;
		static global::Col C() => .Green;
		static int32 W(int32 x) { return 32; }
		static int32 W(int x) { return 64; }

		static int32 Check(String got, String want, int32 bit)
		{
			bool same = got == want;
			if (!same) { Console.WriteLine("{}: {}", bit, got); }
			got.Clear();
			return same ? 0 : bit;
		}

		public static int32 Main()
		{
			int32 bad = 0;
			String s = scope .();
			int n = 1;
			int8 k = 2;
			char8 c = 'a';
			s.AppendF("{} {} {} {} {}", n + c, c + n, 1 + c, k + c, c - 'a');
			bad |= Check(s, "b b b c 0", 1);
			char8 d = n + c;
			s.Append(n + c);
			s.Append(d);
			char32 wide = c;
			int gap = wide - c;
			if ((int)(n + c) != 98 || gap != 0 || n + c != 'b') { bad |= 2; }
			bad |= Check(s, "bb", 4);

			decltype(n) m = 7;
			List<decltype(c)> l = scope .();
			l.Add('q');
			s.AppendF("{} {} {} {} {}", typeof(decltype(n)), typeof(decltype(c)), typeof(decltype(l)), m, l[0]);
			bad |= Check(s, "int char8 System.Collections.List<char8> 7 q", 8);
			if (sizeof(decltype(k)) != 1) { bad |= 16; }

			String t = "hello";
			StringView v = t;
			List<int> li = scope .() { 3, 4 };
			if (W(t.IndexOf('l')) + W(t.IndexOf("l")) + W(t.LastIndexOf('l')) + W(t.Count('l')) + W(v.IndexOf('l')) + W(li.IndexOf(4)) != 64 * 6) { bad |= 32; }
			if (t.IndexOf('l') != 2 || t.LastIndexOf('l') != 3 || li.IndexOf(4) != 1 || t.IndexOf('z') != -1) { bad |= 64; }

			global::X x = scope .();
			X y = scope .();
			s.AppendF("{} {} {} {}", X.V(), global::X.V(), F(scope Z()), F(scope Y()));
			bad |= Check(s, "2 1 5 5", 128);
			s.AppendF("{} {} {} {} {}", x.GetType(), y.mS, C(), global::Col.Red, Col.Blue);
			bad |= Check(s, "X n Green Red Blue", 256);
			Object o = x;
			if (o is X || !(o is global::X) || G<int>.V() != 20 || global::G<int>.V() != 10) { bad |= 512; }
			if (Thing.V() != 3 || Other.Thing.V() != 3) { bad |= 1024; }
			return bad;
		}
	}
}
namespace Other { class Thing { public static int V() { return 3; } } }
