// expect: 0
// N40: ordinary programs: lambdas, containers, strings, nested types, Results, pointers; one a namespace.
using System.Collections;
using System;

namespace P1
{
	// lambdas, delegates, events, local functions
	delegate int Op(int a, int b);
	class Btn { public Event<delegate void(int n)> mOn ~ _.Dispose(); public void Click(int n) { mOn(n); } }
	class Program
	{
		static int Apply(Op f, int a, int b) => f(a, b);
		static int Do(delegate int(int) f, int n) => f(n);
		static int Fun(function int(int) f, int n) => f(n);
		static int Twice(int n) => n * 2;
		static Op Pick(bool add) { if (add) return new (a, b) => a + b; return new (a, b) => { return a - b; }; }
		int mBase = 10;
		int Add(int n) => mBase + n;
		public static int Run()
		{
			if (Apply(scope (a, b) => a * b, 3, 4) != 12) return 1;
			int k = 5;
			if (Do(scope (n) => n + k, 1) != 6) return 2;
			if (Fun(=> Twice, 4) != 8 || Do(scope => Twice, 4) != 8) return 3;
			let p = Pick(true); defer delete p;
			let q = Pick(false); defer delete q;
			if (p(5, 3) != 8 || q(5, 3) != 2) return 4;
			let me = scope Program();
			if (Do(scope => me.Add, 1) != 11) return 5;
			int total = 0;
			let b = scope Btn();
			b.mOn.Add(new [&] (n) => { total += n; });
			b.mOn.Add(new [&] (n) => { total += n * 10; });
			b.Click(2);
			if (total != 22) return 6;
			int Fact(int n) { if (n < 2) return 1; return n * Fact(n - 1); }
			if (Fact(5) != 120) return 7;
			delegate void() act = scope [&] () => { total = 0; };
			act();
			if (total != 0) return 8;
			let list = scope List<int>() { 3, 1, 2 };
			list.Sort(scope (a, b) => b <=> a);
			if (list[0] != 3 || list[2] != 1) return 9;
			Op none = null;
			if (none != null || (none?.Invoke(1, 2) ?? 7) != 7) return 10;
			function int(int) fp = => Twice;
			if (fp(3) != 6 || fp == null) return 11;
			return 0;
		}
	}
}

namespace P2
{
	// containers: lists, dictionaries, sets, spans, walked in every way
	class Item { public int mId; public String mName = new .() ~ delete _; public this(int id, StringView n) { mId = id; mName.Set(n); } }
	class Program
	{
		public static int Run()
		{
			let items = scope List<Item>();
			defer ClearAndDeleteItems!(items);
			items.Add(new Item(1, "one")); items.Add(new .(2, "two")); items.Add(new .(3, "three"));
			int len = 0;
			for (let it in items) len += it.mName.Length;
			for (int i = items.Count - 1; i >= 0; i--) if (items[i].mId == 2) { delete items[i]; items.RemoveAt(i); }
			if (len != 11 || items.Count != 2 || items.Back.mId != 3) return 1;
			let d = scope Dictionary<String, int>();
			d["a"] = 1; d.Add("b", 2); d["a"]++; d["b"] += 5;
			if (d["a"] != 2 || !d.ContainsKey("b") || d.GetValueOrDefault("z") != 0) return 2;
			int sum = 0;
			for (let (key, value) in d) sum += value + key.Length;
			for (let kv in d) sum += kv.value;
			for (let v in d.Values) sum += v;
			for (let k in d.Keys) sum += k.Length;
			if (sum != 9 * 3 + 4) return 3;
			if (d.TryGetValue("b", let got) && got == 7) {} else return 4;
			if (d.TryAdd("b", let keyPtr, let valPtr)) return 5; else *valPtr = 9;
			if (d["b"] != 9) return 6;
			d.Remove("a"); if (d.Count != 1) return 7;
			int[] arr = scope int[](5, 3, 9, 1);
			Array.Sort(arr, scope (a, b) => a <=> b);
			if (arr[0] != 1 || arr[3] != 9) return 8;
			Span<int> sp = arr; let mid = sp.Slice(1, 2);
			if (mid.Length != 2 || mid[0] != 3) return 9;
			sp[0] = 7; if (arr[0] != 7) return 10;
			for (var r in ref arr) r *= 2;
			if (arr[1] != 6) return 11;
			for (let v in arr) if (@v.Index == 2 && v != 10) return 12;
			int[2][3] grid = .((1, 2, 3), (4, 5, 6));
			if (grid[1][2] != 6) return 13;
			int[,] m = scope int[2, 3]; m[1, 2] = 8;
			if (m[1, 2] != 8 || m.Count != 6 || m.GetLength(1) != 3) return 14;
			let q = scope Queue<int>(); q.Add(1); q.Add(2);
			if (q[1] != 2 || q.PopFront() != 1 || q.Count != 1) return 15;
			let set = scope HashSet<int>(); set.Add(3); set.Add(3);
			if (set.Count != 1 || !set.Contains(3)) return 16;
			let copy = scope List<int>(arr);
			if (copy.Count != 4 || copy.IndexOf(18) != 3 || copy.Contains(99)) return 17;
			return 0;
		}
	}
}

namespace P3
{
	// strings, interpolation, views, parsing
	class Program
	{
		static void Join(String outStr, params StringView[] parts)
		{
			for (let p in parts) { if (@p.Index > 0) outStr.Append(", "); outStr.Append(p); }
		}
		static Result<int, String> Read(StringView s)
		{
			if (int.Parse(s) case .Ok(let v)) return v;
			return .Err("bad");
		}
		public static int Run()
		{
			String s = scope .();
			Join(s, "a", "bc", scope String("d"));
			if (s != "a, bc, d") return 1;
			int n = 4; float f = 1.5f;
			let t = scope $"{n}+{f}={n + f}";
			if (t != "4+1.5=5.5") { Console.WriteLine(t); return 2; }
			let u = scope String()..AppendF("{0}-{1}-{0}", n, "x")..ToUpper();
			if (u != "4-X-4") return 3;
			StringView v = u;
			if (v.StartsWith("4-") && v.EndsWith('4') && v.Contains("X") && v.IndexOf('-') == 1) {} else return 4;
			if (v[2] != 'X' || v[^1] != '4' || v[1...3] != "-X-") return 5;
			int parts = 0;
			for (let p in v.Split('-')) parts += p.Length;
			if (parts != 3) return 6;
			if (Read("42") case .Ok(let a) && a == 42) {} else return 7;
			if (Read("q") case .Err(let e)) { if (e != "bad") return 8; } else return 9;
			if (float.Parse("2.5").Get() != 2.5f) return 10;
			let w = scope String("  pad "); w.Trim();
			if (w.Length != 3 || w.IsEmpty) return 11;
			char8 c = w[0]; w[0] = 'P';
			if (c != 'p' || w != "Pad") return 12;
			const String cName = "konst"; if (cName.Length != 5) return 13;
			String multi = """
				line
				two
				"""; if (multi != "line\ntwo") return 14;
			String raw = @"C:\dir"; if (raw.Length != 6) return 15;
			if (n.ToString(.. scope .()) != "4") return 16;
			char8* z = "cz"; if (StringView(z).Length != 2) return 17;
			if (String.Compare("a", "b", false) >= 0 || "a" + "b" != "ab") return 18;
			return 0;
		}
	}
}

namespace P4
{
	// nested types, statics, constants, namespaces, partial order of initialisation
	namespace Game.Core
	{
		class World
		{
			public enum State { Idle, Run }
			public struct Cell { public int x, y; public static Cell Origin => .() { x = 0, y = 0 }; public State st; }
			public const int cW = 4, cH = cW * 2;
			public static readonly int sArea = cW * cH;
			public static int sMade = Count();
			static int Count() => 3;
			Cell[cW] mCells;
			public State mState = .Run;
			private class Hidden { public int mV = 5; }
			Hidden mHid = new .() ~ delete _;
			public ref Cell At(int i) => ref mCells[i];
			public int Peek() => mHid.mV + (int)mState;
			public static World Make() { let w = new World(); w.mState = .Idle; return w; }
		}
	}
	namespace Game
	{
		using P4.Game.Core;
		class Runner
		{
			static World.State sLast;
			static World.Cell[2] sCells = .(.Origin, .() { x = 1, y = 2, st = .Run });
			public static int Go()
			{
				World w = World.Make(); defer delete w;
				if (w.mState != .Idle || w.Peek() != 5) return 1;
				w.At(2).x = 7; w.At(2).y++;
				if (w.At(2).x != 7 || w.At(2).y != 1) return 2;
				World.Cell c = .Origin; c.st = .Run; sLast = c.st;
				if (sLast != World.State.Run || sCells[1].y != 2) return 3;
				if (World.cH != 8 || World.sArea != 32 || World.sMade != 3 || Core.World.cW != 4) return 4;
				let cells = scope World.Cell[3]; cells[0] = c;
				if (cells[0].st != .Run || cells.Count != 3) return 5;
				return 0;
			}
		}
	}
	class Program { public static int Run() { return Game.Runner.Go(); } }
}

namespace P5
{
	// Results and Try!, scope: and ownership transfer, using, object lifetimes
	enum Error { case None; case Bad(int code); case Text(String s); }
	class Res : IDisposable { public static int sLive; public this() { sLive++; } public ~this() { sLive--; } public void Dispose() { sLive -= 10; } }
	class Holder { Res mA = new .() ~ delete _; public Res mB ~ delete _; public void Take(Res r) { mB = r; } public Res Give() { let r = mB; mB = null; return r; } }
	class Program
	{
		static Result<int, Error> Step(int n)
		{
			if (n < 0) return .Err(.Bad(n));
			if (n == 0) return .Err(.None);
			return .Ok(n * 2);
		}
		static Result<int, Error> Chain(int n)
		{
			int a = Try!(Step(n));
			let b = Try!(Step(a - 4));
			return a + b;
		}
		static Result<void> Nothing(bool ok) { if (!ok) return .Err; return .Ok; }
		static Result<StringView> View(String s) => s.IsEmpty ? .Err : StringView(s);
		public static int Run()
		{
			if (Chain(3) case .Ok(let v) && v == 10) {} else return 1;
			switch (Chain(1)) { case .Ok: return 2; case .Err(.Bad(let c)): if (c != -2) return 3; case .Err: return 4; }
			if (Chain(2) case .Err(.None)) {} else return 5;
			if (Nothing(false) case .Ok || Nothing(true) case .Err) return 6;
			int g = Step(5); if (g != 10) return 7;
			if (Step(-1).GetValueOrDefault() != 0) return 8;
			if (View("") case .Ok) return 9;
			{
				let h = scope Holder(); h.Take(new Res());
				if (Res.sLive != 2) return 10;
				delete h.Give();
				if (Res.sLive != 1) return 11;
			}
			if (Res.sLive != 0) return 12;
			for (int i < 3) { let r = scope Res(); if (Res.sLive != 1) return 13; }
			Res far = null;
			for (int i < 2) { let r = scope:: Res(); far = r; }
			if (Res.sLive != 2 || far == null) return 14;
			return 0;
		}
	}
}

namespace P6
{
	// pointers, addresses, sized arrays, casts, bit work
	struct Hdr { public uint32 mMagic; public uint16 mLen; public uint8[2] mPad; }
	[CRepr] struct Node { public Node* mNext; public int32 mV; }
	[Union] struct Bits { public float f; public uint32 u; }
	class Program
	{
		static void Fill(uint8* p, int n) { for (int i < n) p[i] = (uint8)i; }
		static int Sum(int32* p, int n) { int s = 0; for (int i < n) s += *(p + i); return s; }
		static void Inc(int32* p) => (*p)++;
		static uint32 Rot(uint32 v, int n) => (v << n) | (v >> (32 - n));
		public static int Run()
		{
			uint8[8] buf = .();
			Fill(&buf, 8);
			if (buf[7] != 7) return 1;
			let h = (Hdr*)&buf[0];
			if (h.mMagic != 0x03020100 || h.mLen != 0x0504 || h.mPad[1] != 7) return 2;
			h.mLen = 1; if (buf[4] != 1) return 3;
			int32[4] v = .(1, 2, 3, 4);
			if (Sum(&v, 4) != 10 || Sum(&v[2], 2) != 7) return 4;
			Inc(&v[0]); int32* p = &v; p++; *p += 5; p[1] = 0;
			if (v[0] != 2 || v[1] != 7 || v[2] != 0) return 5;
			if (p - &v[0] != 1) return 6;
			Node a = .() { mV = 1 }, b = .() { mV = 2, mNext = &a };
			int s = 0; for (Node* n = &b; n != null; n = n.mNext) s += n.mV;
			if (s != 3) return 7;
			Bits bt = .(); bt.f = 1; if (bt.u != 0x3F800000) return 8;
			if (Rot(0x80000001, 1) != 3) return 9;
			uint8 lo = 0xF0; lo = (uint8)~lo; if (lo != 0x0F) return 10;
			lo |= 0x10; lo &= 0x1C; lo ^= 1; lo <<= 1; if (lo != 0x3A) return 11;
			void* raw = p; let back = (int32*)raw; if (*back != 7) return 12;
			int adr = (int)raw; if (adr == 0 || (void*)adr != raw) return 13;
			if (sizeof(Hdr) != 8 || strideof(Node) != 16 || offsetof(Hdr, mLen) != 4) return 14;
			int64 big = -1; uint32 cut = (.)big; if (cut != 0xFFFFFFFF) return 15;
			float ff = 3.99f; int32 fi = (int32)ff; if (fi != 3 || (int)-ff != -3) return 16;
			bool bb = true; if ((bb ? 1 : 0) != 1 || !bb) return 17;
			int x = 7; x /= 2; x %= 2; x = -x; if (x != -1 || -7 / 2 != -3 || -7 % 2 != -1) return 18;
			return 0;
		}
	}
}

namespace P7
{
	class Outer { class ClassB { public static int mA = 123; public int mB; }
	class ClassC
	{
		[OnCompile(.TypeInit), Comptime]
		static void Init()
		{
			typeof(ClassB).GetField("mA").Value.GetValue<int>(null, var value);
			Compiler.EmitTypeBody(typeof(Self), scope $"public static int sA = {1000 + value};");
		}
	}
	public static int Go() => ClassC.sA; }
	class Program { public static int Run() { return Outer.Go() == 1123 ? 0 : 1; } }
}

namespace P8
{
	namespace Gama.Core { class World { public enum State { Idle, Run } public enum Shape { case Dot; case Circle(int r); public int Size() { switch (this) { case .Dot: return 1; case .Circle(let r): return r; } } } } }
	namespace Gama { using P8.Gama.Core; class R { public static int D() { World.Shape s = World.Shape.Circle(4); let d = World.Shape.Dot; if (d case World.Shape.Dot) {} else return 90; if (s.Size() + World.Shape.Dot.Size() != 5) return 91; World.State t = World.State.Run; switch (t) { case World.State.Idle: return 92; case World.State.Run: return s.Size(); } } } }
	class Program { public static int Run() { Gama.Core.World.State z = Gama.Core.World.State.Run; Console.WriteLine("{} {}", z, Gama.Core.World.State.Idle); let q = Gama.Core.World.Shape.Circle(3);  if (q case .Circle(let n) && n == 3) return Gama.R.D(); return 1; } }
}

namespace P9
{
	class P { public delegate int(int) mF; }
	class Program { public static int Run() { delegate void(int) a = null; P p = scope P(); int n = 0;
	  a?.Invoke(1); a?.Invoke(2); a = scope [&] (x) => { n += x; }; a?.Invoke(5); if (n != 5) return 1;
	  int q = p.mF?.Invoke(3) ?? 7; if (q != 7) return 2; p.mF = scope (x) => x * 2; if ((p.mF?.Invoke(3) ?? 7) != 6) return 3; if (p.mF.Invoke(4) != 8) return 4; return 0; } }
}

namespace P10
{
	struct Cell { public int x, y; public void Bump() mut { x++; } }
	class World {
		Cell[4] mCells; int[3] mN;
		public ref Cell At(int i) => ref mCells[i];
		public ref int Nth(int i) { if (i == 9) return ref mN[0]; return ref mN[i]; }
		public void Set() { At(1).y = 5; Nth(1) = 6; Nth(1)++; }
	}
	class Other { public int At(int i) => i; public int Nth(int i) => i; }
	class Program { static void Inc(ref int r) { r += 10; }
	 public static int Run() { let w = scope World(); w.At(2).x = 7; w.At(2).Bump(); w.Set(); w.Nth(2) = 4; w.Nth(2) += 1; Inc(ref w.Nth(2)); Inc(ref w.At(0).x);
		Cell c = w.At(2); c.x = 0; ref int q = ref w.Nth(9); q = 3;
		if (w.At(2).x != 8 || w.At(1).y != 5 || w.Nth(1) != 7 || w.Nth(2) != 15 || w.At(0).x != 10 || w.Nth(0) != 3) return 1;
		let o = scope Other(); return o.At(3) - o.Nth(3); } }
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
		if (P8.Program.Run() != 4) { Console.WriteLine("P8: {}", P8.Program.Run()); return 8; }
		if (P9.Program.Run() != 0) { Console.WriteLine("P9: {}", P9.Program.Run()); return 9; }
		if (P10.Program.Run() != 0) { Console.WriteLine("P10: {}", P10.Program.Run()); return 10; }
		return 0;
	}
}
