// expect: 15
// N47: `t as TypeInstance`, and `b ? .A : .None` given to an overloaded method.
using System;
using System.Reflection;
using System.Collections;
namespace G
{
	public enum RTFlags { None = 0, Alpha = 1, Z = 2 }
	enum Oth { None, Alpha }
	class Img
	{
		public int n;
		public static Img Make(int32 w, int32 h, RTFlags f, int32 c = 1) { Img i = new Img(); i.n = w * h + (.)f * 100 + c; return i; }
		public static Img Make(int32 w, int32 h, bool a = false) => Make(w, h, a ? .Alpha : .None);
	}
	struct Vtx { public int32 mA; public float mB; }
	struct ES { public int a, b; public this(int x, int y) { a = x; b = y; } public void Fwd(out int x, out int y) { x = Math.Min(a, b); y = Math.Max(a, b); } }
	class Cur { public ES? mSel; }
	class EC { public Cur mCur = new .() ~ delete _; public ref ES? Sel => ref mCur.mSel; public bool HasSel() => mCur.mSel != null; }
	class DEC : EC
	{
		public int Draw()
		{
			int got = 0;
			if (HasSel())
			{
				void DS(int l, int a, int b) { got += l * 100 + a * 10 + b; }
				void DS()
				{
					if (!HasSel()) return;
					Sel.Value.Fwd(var s, var e);
					if (s < e) { DS(1, s, e); return; }
				}
				DS();
			}
			return got;
		}
	}
}
namespace App
{
	using G;
	class Program
	{
		static void Find(Type type, List<Type> l)
		{
			if (type.IsPrimitive) { l.Add(type); return; }
			var ti = type as TypeInstance;
			if (ti == null) return;
			for (var f in ti.GetFields(BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance))
				Find(f.FieldType, l);
		}
		public static int32 Main()
		{
			int r = 0;
			Img a = Img.Make(2, 3, true); if (a.n == 107) r |= 1; delete a;
			a = Img.Make(2, 3); if (a.n == 7) r |= 2; delete a;
			let d = scope DEC(); d.Sel = ES(7, 2);
			if (d.Draw() == 127) r |= 4;
			let l = scope List<Type>(); Find(typeof(Vtx), l);
			if (l.Count == 2 && l[0] == typeof(int32) && l[1] == typeof(float)) r |= 8;
			return (int32)r;
		}
	}
}
