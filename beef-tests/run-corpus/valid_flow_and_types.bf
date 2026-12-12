// expect: 0
// N40: ordinary programs the checks must take: flow, generics, properties, enums, operators.
using System.Collections;
using System;

namespace P1
{
	class Program
	{
		enum Kind { Small, Medium, Large }

		static Kind Classify(int n)
		{
			Kind k;
			if (n < 10)
				k = .Small;
			else if (n < 100)
				k = .Medium;
			else
				k = .Large;
			return k;
		}

		static int Score(Kind k, bool strict)
		{
			int score;
			switch (k)
			{
			case .Small: score = strict ? 1 : 2;
			case .Medium:
				if (strict) { score = 10; break; }
				score = 20;
			case .Large: score = 100;
			}
			return score;
		}

		static int FirstOver(int[] a, int limit)
		{
			int found;
			while (true)
			{
				for (int i = 0; i < a.Count; i++)
				{
					if (a[i] > limit)
					{
						found = a[i];
						return found;
					}
				}
				return -1;
			}
		}

		static bool TryHalf(int n, out int half)
		{
			if (n % 2 != 0)
			{
				half = 0;
				return false;
			}
			half = n / 2;
			return true;
		}

		static int Deep(int n)
		{
			int steps = 0;
			int cur = n;
			repeat
			{
				int h;
				if (TryHalf(cur, out h))
					cur = h;
				else
					cur = cur * 3 + 1;
				steps++;
			}
			while (cur != 1);
			return steps;
		}

		public static int Run()
		{
			if (Score(Classify(5), true) != 1) return 1;
			if (Score(Classify(50), true) != 10) return 2;
			if (Score(Classify(50), false) != 20) return 3;
			if (Score(Classify(500), false) != 100) return 4;
			int[] a = scope int[](3, 9, 27);
			if (FirstOver(a, 5) != 9) return 5;
			if (FirstOver(a, 50) != -1) return 6;
			if (Deep(6) != 8) return 7;
			return 0;
		}
	}
}

namespace P2
{
	class Account
	{
		private int mBalance;
		protected int mFee = 1;
		public int Balance { get { return mBalance; } protected set { mBalance = value; } }
		public bool IsEmpty => mBalance == 0;
		public this(int start) { mBalance = start; }
		public virtual Result<int> Withdraw(int amount)
		{
			if (amount > mBalance)
				return .Err;
			Balance -= amount;
			return amount;
		}
		protected virtual void Charge() { Balance -= mFee; }
	}
	class Checked : Account
	{
		int mCount;
		public int Count => mCount;
		public this(int start) : base(start) { mFee = 3; }
		public override Result<int> Withdraw(int amount)
		{
			mCount++;
			let got = Try!(base.Withdraw(amount));
			Charge();
			return .Ok(got);
		}
		protected override void Charge()
		{
			if (Balance >= mFee)
				base.Charge();
		}
		public void Merge(Checked other)
		{
			Balance += other.Balance;
			other.Balance = 0;
			mCount += other.mCount;
			other.Charge();
		}
	}
	class Program
	{
		public static int Run()
		{
			Checked a = scope .(100);
			Checked b = scope .(50);
			if (a.Withdraw(20) case .Ok(let n)) { if (n != 20) return 1; } else return 2;
			if (a.Balance != 77) return 3;
			switch (b.Withdraw(60))
			{
			case .Ok: return 4;
			case .Err:
			}
			a.Merge(b);
			if (a.Balance != 127 || !b.IsEmpty || a.Count != 2) return 5;
			Account acc = a;
			int got = acc.Withdraw(7).GetValueOrDefault();
			if (got != 7 || acc.Balance != 117) return 6;
			if (acc.Withdraw(1000) not case .Err) return 7;
			return 0;
		}
	}
}

namespace P3
{
	struct Vec
	{
		public float x, y;
		public this() { this = default; }
		public this(float x, float y) { this.x = x; this.y = y; }
		public static Vec operator+(Vec a, Vec b) => .(a.x + b.x, a.y + b.y);
		public static Vec operator-(Vec a, Vec b) => .(a.x - b.x, a.y - b.y);
		public static Vec operator-(Vec a) => .(-a.x, -a.y);
		[Commutable]
		public static Vec operator*(Vec a, float s) => .(a.x * s, a.y * s);
		public static bool operator==(Vec a, Vec b) => a.x == b.x && a.y == b.y;
		public static float operator*(Vec a, Vec b) => a.x * b.x + a.y * b.y;
		public static explicit operator float(Vec v) => v.x;
		public static implicit operator Vec(float f) => .(f, f);
		public void operator+=(Vec o) mut { x += o.x; y += o.y; }
		public float this[int i] { get { return i == 0 ? x : y; } set mut { if (i == 0) x = value; else y = value; } }
		public static int operator<=>(Vec a, Vec b) => (a * a) <=> (b * b);
	}
	class Program
	{
		public static int Run()
		{
			Vec a = .(1, 2);
			Vec b = .(3, 4);
			Vec c = a + b * 2;
			if (c != Vec(7, 10)) return 1;
			c -= a;
			if (c.x != 6) return 2;
			c += .(1, 1);
			if (c.y != 9) return 3;
			if (2 * a != .(2, 4)) return 4;
			if (a * b != 11) return 5;
			if ((float)b != 3) return 6;
			Vec d = 5;
			if (d != .(5, 5)) return 7;
			d[0] = 8; d[1] += 2;
			if (d[0] + d[1] != 15) return 8;
			if (-a != .(-1, -2)) return 9;
			if (!(a < b) || a >= b) return 10;
			Vec z = .();
			if (z.x != 0) return 11;
			return 0;
		}
	}
}

namespace P4
{
	class Node<T>
	{
		public T mValue;
		public Node<T> mNext;
		public this(T v) { mValue = v; }
	}
	class Chain<T> : IEnumerable<T> where T : IHashable
	{
		Node<T> mHead, mTail;
		int mCount;
		public int Count => mCount;
		public ~this()
		{
			var n = mHead;
			while (n != null)
			{
				let next = n.mNext;
				delete n;
				n = next;
			}
		}
		public void Add(T v)
		{
			let n = new Node<T>(v);
			if (mTail == null)
				mHead = n;
			else
				mTail.mNext = n;
			mTail = n;
			mCount++;
		}
		public ref T this[int i]
		{
			get
			{
				var n = mHead;
				for (int k = 0; k < i; k++)
					n = n.mNext;
				return ref n.mValue;
			}
		}
		public int Hash()
		{
			int h = 17;
			for (let v in this)
				h = h * 31 + v.GetHashCode();
			return h;
		}
		public Enumerator GetEnumerator() => .(this);
		public struct Enumerator : IEnumerator<T>
		{
			Node<T> mAt;
			public this(Chain<T> c) { mAt = c.[Friend]mHead; }
			public Result<T> GetNext() mut
			{
				if (mAt == null) return .Err;
				let v = mAt.mValue;
				mAt = mAt.mNext;
				return v;
			}
		}
	}
	class Program
	{
		public static int Run()
		{
			let c = scope Chain<int>();
			for (int i in 0..<5) c.Add(i * i);
			if (c.Count != 5 || c[3] != 9) return 1;
			c[3] = 10;
			c[2]++;
			int sum = 0;
			for (let v in c) sum += v;
			if (sum != 0 + 1 + 5 + 10 + 16) return 2;
			let s = scope Chain<String>();
			s.Add("a"); s.Add("bc");
			int len = 0;
			for (String v in s) len += v.Length;
			if (len != 3) return 3;
			if (c.Hash() == 17) return 4;
			return 0;
		}
	}
}

namespace P5
{
	class Log { public static String sText = new .() ~ delete _; public static void Put(StringView s) { sText.Append(s); } }
	class Res : IDisposable
	{
		String mName ~ delete _;
		public this(StringView n) { mName = new String(n); Log.Put("+"); Log.Put(mName); }
		public void Dispose() { Log.Put("-"); Log.Put(mName); }
	}
	class Program
	{
		static int Work(int n)
		{
			defer Log.Put("w");
			for (int i < 3)
			{
				defer { Log.Put("i"); }
				if (i == n) continue;
				if (i == 2) break;
				Log.Put("b");
			}
			do
			{
				defer Log.Put("d");
				if (n == 0) break;
				Log.Put("n");
			}
			return n;
		}
		static void Both()
		{
			using (let r = scope Res("x"))
			{
				defer Log.Put("u");
				Log.Put(".");
			}
			let y = scope Res("y");
			defer y.Dispose();
			defer:: Log.Put("z");
		}
		public static int Run()
		{
			if (Work(0) != 0) return 1;
			if (Log.sText != "ibiidw") return 2;
			Log.sText.Clear();
			if (Work(1) != 1) return 3;
			if (Log.sText != "biiindw") return 4;
			Log.sText.Clear();
			Both();
			if (Log.sText != "+x.u-x+yz-y") return 5;
			return 0;
		}
	}
}

namespace P6
{
	enum Token
	{
		case Number(double v);
		case Op(char8 c);
		case Word(StringView text, int line);
		case End;

		public int Weight
		{
			get
			{
				switch (this)
				{
				case .Number(let v): return (int)v;
				case .Op: return 1;
				case .Word(let t, _): return t.Length;
				case .End: return 0;
				}
			}
		}
		public bool IsOp(char8 c)
		{
			if (this case .Op(let mine))
				return mine == c;
			return false;
		}
	}
	enum Flags : uint8 { None = 0, A = 1, B = 2, C = 4, All = A | B | C }
	class Program
	{
		static int Eval(Token a, Token op, Token b)
		{
			double x, y;
			if (a case .Number(out x) && b case .Number(out y))
			{
				switch (op)
				{
				case .Op('+'): return (int)(x + y);
				case .Op('-'): return (int)(x - y);
				case .Op(let c) when c == '*' || c == 'x': return (int)(x * y);
				default: return -1;
				}
			}
			return -2;
		}
		public static int Run()
		{
			Token t = .Word("hello", 3);
			if (t.Weight != 5) return 1;
			t = .Number(7.5);
			if (t.Weight != 7) return 2;
			if (!Token.Op('+').IsOp('+')) return 3;
			if (t.IsOp('+')) return 4;
			if (Eval(.Number(2), .Op('x'), .Number(4)) != 8) return 5;
			if (Eval(.Number(2), .Op('-'), .Number(4)) != -2) return 6;
			if (Eval(.Number(2), .Op('/'), .Number(4)) != -1) return 7;
			if (Eval(.End, .Op('/'), .Number(4)) != -2) return 8;
			Flags f = .A | .C;
			if (f.HasFlag(.B) || !f.HasFlag(.C)) return 9;
			f &= ~.A;
			if (f != .C) return 10;
			f |= .B;
			if ((uint8)f != 6 || f.Underlying != 6) return 11;
			if ((f & .C) == 0) return 12;
			if (Flags.All != (Flags)7) return 13;
			Flags g = f ^ .All;
			if (g != .A) return 14;
			if (t case .Number) { } else return 15;
			if (t case .End) return 16;
			return 0;
		}
	}
}

namespace P7
{
	class Program
	{
		delegate int Op(int a, int b);
		function int FnOp(int a, int b);
		static int Add(int a, int b) => a + b;
		int mBase = 10;
		int Plus(int a, int b) { return mBase + a + b; }
		static int Apply(Op op, int a, int b) => op(a, b);
		static int ApplyF(function int(int, int) f, int a) => f(a, a);
		static void Each<T>(Span<T> s, delegate void(T) d) { for (let v in s) d(v); }
		static T Fold<T>(List<T> l, T start, delegate T(T, T) d)
		{
			T acc = start;
			for (let v in l) acc = d(acc, v);
			return acc;
		}
		public static int Run()
		{
			Op op = scope => Add;
			if (op(1, 2) != 3) return 1;
			Op l = scope (a, b) => a * b;
			if (Apply(l, 3, 4) != 12) return 2;
			let p = scope Program();
			Op m = scope => p.Plus;
			p.mBase = 20;
			if (m(1, 1) != 22) return 3;
			FnOp f = => Add;
			if (f(5, 6) != 11 || ApplyF(=> Add, 4) != 8) return 4;
			int total = 0;
			int[] a = scope .(1, 2, 3);
			Each<int>(a, scope [&] (v) => { total += v; });
			if (total != 6) return 5;
			let list = scope List<int>() { 2, 3, 4 };
			if (Fold<int>(list, 1, scope (x, y) => x * y) != 24) return 6;
			Func<int, int> sq = scope (x) => x * x;
			Action act = scope [&] () => { total = sq(total); };
			act();
			if (total != 36) return 7;
			Event<delegate void(int)> ev = .();
			defer ev.Dispose();
			ev.Add(new [&] (n) => { total -= n; });
			ev.Add(new [&total] (n) => { total += 2 * n; });
			ev(5);
			if (total != 41) return 8;
			Predicate<int> even = scope (n) => n % 2 == 0;
			if (!even(4) || even(5)) return 9;
			return 0;
		}
	}
}

namespace P8
{
	namespace Lib
	{
		struct Money { public int32 mCents; public this(int32 c) { mCents = c; } }
		class Store { protected int mN = 4; public int N => mN; }
	}
	namespace System
	{
		extension String
		{
			public int CountOf(char8 c)
			{
				int n = 0;
				for (let x in RawChars) if (x == c) n++;
				return n;
			}
		}
		extension Int { public int Doubled => (int)this * 2; }
	}
	namespace Lib
	{
		extension Money
		{
			public int32 Euros => mCents / 100;
			public static Money operator+(Money a, Money b) => .(a.mCents + b.mCents);
			public override void ToString(String s) { s.AppendF("{}.{:00}", mCents / 100, mCents % 100); }
		}
		extension Store { int mM = 5; public int Sum() => mN + mM; public void Bump() { mM++; } }
	}
	static class Ext
	{
		public static int Third(this List<int> l) => l[2];
		public static void AddTwice<T>(this List<T> l, T v) { l.Add(v); l.Add(v); }
		public static StringView Head(this StringView s, int n) => s.Substring(0, n);
	}
	class Program
	{
		public static int Run()
		{
			if (scope String("banana").CountOf('a') != 3) return 1;
			Lib.Money m = Lib.Money(250) + .(130);
			if (m.Euros != 3) return 2;
			let s = scope String();
			m.ToString(s);
			if (s != "3.80") return 3;
			let st = scope Lib.Store();
			st.Bump();
			if (st.Sum() != 10 || st.N != 4) return 4;
			let l = scope List<int>();
			l.Add(1); l.AddTwice(7);
			if (l.Third() != 7 || l.Count != 3) return 5;
			StringView v = "wonder";
			if (v.Head(3) != "won") return 6;
			return 0;
		}
	}
}

namespace P9
{
	abstract class Animal
	{
		public enum Diet { Plants, Meat }
		protected String mName;
		protected static int sCount;
		public static int Count => sCount;
		public abstract Diet Eats { get; }
		public abstract void Speak(String into);
		protected this(String name) { mName = name; sCount++; }
		public bool SameAs(Animal o) => o.mName == mName;
	}
	class Cat : Animal
	{
		public this() : base("cat") {}
		protected this(String n) : base(n) {}
		public override Diet Eats => .Meat;
		public override void Speak(String into) { into.Append(mName, " meow"); }
		public int Compare(Cat other) { return mName.Length - other.mName.Length; }
	}
	class Lion : Cat
	{
		public this() : base("lion") {}
		public override void Speak(String into) { base.Speak(into); into.Append("!"); }
		public new int Compare(Cat other) { return other is Lion ? 0 : 1; }
	}
	sealed class Cow : Animal
	{
		public this() : base("cow") { }
		public override Diet Eats { get { return Diet.Plants; } }
		public override void Speak(String into) => into.Append("moo");
	}
	class Program
	{
		public static int Run()
		{
			Animal[] zoo = scope .(scope Cat(), scope Lion(), scope Cow());
			let s = scope String();
			int meat = 0;
			for (let a in zoo)
			{
				a.Speak(s);
				if (a.Eats == .Meat) meat++;
				if (a is Cat) s.Append(';');
			}
			if (s != "cat meow;lion meow!;moo") return 1;
			if (meat != 2 || Animal.Count != 3) return 2;
			let lion = zoo[1] as Lion;
			if (lion == null || lion.Compare((Cat)zoo[0]) != 1) return 3;
			if (((Cat)lion).Compare((Cat)zoo[0]) != 1) return 4;
			if (zoo[2] as Cat != null) return 5;
			if (!zoo[0].SameAs(scope Cat())) return 6;
			switch (zoo[2].Eats) { case .Plants: case .Meat: return 7; }
			return 0;
		}
	}
}

namespace P10
{
	class Program
	{
		static int Nested(int a, int b)
		{
			int r;
			if (a > 0)
			{
				if (b > 0) r = 1;
				else if (b == 0) return 9;
				else r = 2;
			}
			else
			{
				switch (b)
				{
				case 0: r = 3;
				case 1, 2, 3: r = 4;
				default:
					if (a == 0) r = 5; else Runtime.FatalError("no");
				}
			}
			return r;
		}
		static int Loop(int n)
		{
			int last;
			int i = 0;
			do
			{
				last = i;
				if (n > 3) break;
				i++;
			}
			return last + i;
		}
		static int Labels(int n)
		{
			int hits = 0;
			outer: for (int i < n)
			{
				for (int j < n)
				{
					if (j > i) continue outer;
					if (i * j == 6) break outer;
					hits++;
				}
			}
			return hits;
		}
		static int Fall(int n)
		{
			int r = 0;
			switch (n)
			{
			case 1: r += 1; fallthrough;
			case 2: r += 2;
			case 3 when r == 0: r = 30;
			default: r = -1;
			}
			return r;
		}
		static bool Pre(int* p, out int v)
		{
			v = default;
			if (p == null) return false;
			v = *p;
			return true;
		}
		static int Chain(int n)
		{
			int a, b;
			if (Pre(&n, out a) && Pre(&a, out b))
				return a + b;
			return 0;
		}
		public static int Run()
		{
			if (Nested(1, 1) != 1 || Nested(1, 0) != 9 || Nested(1, -1) != 2) return 1;
			if (Nested(0, 0) != 3 || Nested(0, 2) != 4 || Nested(0, 8) != 5) return 2;
			if (Loop(1) != 1 || Loop(5) != 0) return 3;
			if (Labels(3) != 6) return 4;
			if (Fall(1) != 3 || Fall(2) != 2 || Fall(3) != 30 || Fall(4) != -1) return 5;
			if (Chain(4) != 8) return 6;
			return 0;
		}
	}
}

class Program
{
	public static int Main()
	{
		if (P1.Program.Run() != 0) { Console.WriteLine("P1: {}", P1.Program.Run()); return 1; }
		if (P2.Program.Run() != 0) { Console.WriteLine("P2: {}", P2.Program.Run()); return 2; }
		if (P3.Program.Run() != 0) { Console.WriteLine("P3: {}", P3.Program.Run()); return 3; }
		if (P4.Program.Run() != 0) { Console.WriteLine("P4: {}", P4.Program.Run()); return 4; }
		if (P5.Program.Run() != 0) { Console.WriteLine("P5: {}", P5.Program.Run()); return 5; }
		if (P6.Program.Run() != 0) { Console.WriteLine("P6: {}", P6.Program.Run()); return 6; }
		if (P7.Program.Run() != 0) { Console.WriteLine("P7: {}", P7.Program.Run()); return 7; }
		if (P8.Program.Run() != 0) { Console.WriteLine("P8: {}", P8.Program.Run()); return 8; }
		if (P9.Program.Run() != 0) { Console.WriteLine("P9: {}", P9.Program.Run()); return 9; }
		if (P10.Program.Run() != 0) { Console.WriteLine("P10: {}", P10.Program.Run()); return 10; }
		return 0;
	}
}
